//! Playlists and channels whose new videos come by themselves.

use crate::kept_file::{KeptFile, object, or_default};
use crate::listeners::Listeners;
use crate::turn::Turn;
use crate::{DownloadQueue, FetchError, Fetcher, lock, new_id};
use odd_base::choices::DownloadChoice;
use odd_base::failures::FailureKind;
use odd_base::job::Job;
use odd_base::media_info::{LiveState, MediaEntry, MediaInfo};
use odd_base::{Moment, json};
use odd_tools::{Clock, Stop, SystemClock};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A playlist or a channel whose new videos come by themselves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Followed {
    #[serde(deserialize_with = "or_default")]
    pub id: String,
    #[serde(deserialize_with = "or_default")]
    pub link: String,
    #[serde(default, deserialize_with = "or_default")]
    pub title: String,
    #[serde(deserialize_with = "object")]
    pub choice: DownloadChoice,
    #[serde(deserialize_with = "or_default")]
    pub folder: String,
    /// What was in it already, so that only new ones come.
    #[serde(default, deserialize_with = "or_default")]
    pub seen: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looked_at: Option<Moment>,
    /// Why the last look did not work, or None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<FailureKind>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Content {
    #[serde(deserialize_with = "or_default")]
    lists: Vec<Followed>,
}

#[derive(Deserialize)]
struct Whole(#[serde(deserialize_with = "object")] Content);

/// The lists that are followed. They are read from the disk every time, because the window and the command line change
/// the same ones.
pub struct Following {
    clock: Arc<dyn Clock>,
    file: Mutex<KeptFile>,
    looking: Turn,
    changed: Listeners<dyn Fn() + Send + Sync>,
}

impl Following {
    /// Often enough for a video of today, and seldom enough for any site.
    pub const BETWEEN: Duration = Duration::from_secs(6 * 60 * 60);

    pub fn new(data_folder: &Path) -> Self {
        Self::with_clock(data_folder, Arc::new(SystemClock))
    }

    pub fn with_clock(data_folder: &Path, clock: Arc<dyn Clock>) -> Self {
        let file = Mutex::new(KeptFile::new(data_folder.join("following.json")));
        Self { clock, file, looking: Turn::default(), changed: Listeners::default() }
    }

    /// Calls this on any thread when there is another one, or something else is known about one.
    pub fn on_changed(&self, listener: Arc<dyn Fn() + Send + Sync>) {
        self.changed.add(listener);
    }

    pub fn all(&self) -> Vec<Followed> {
        load(&mut lock(&self.file)).lists
    }

    pub fn has(&self, link: &str) -> bool {
        self.all().iter().any(|one| one.link == link)
    }

    /// From now on what is new in this list comes. What is in it today is known.
    pub fn add(&self, list: &MediaInfo, choice: &DownloadChoice, folder: &str) -> Followed {
        let one = Followed {
            id: new_id(),
            link: list.link.clone(),
            title: if list.list_title.is_empty() { &list.link } else { &list.list_title }.clone(),
            choice: DownloadChoice { part: None, ..choice.clone() },
            folder: folder.to_owned(),
            seen: list.entries.iter().filter(|entry| is_there(entry)).map(|entry| name(entry).to_owned()).collect(),
            looked_at: Some(self.now()),
            problem: None,
        };
        self.change(|all| {
            all.retain(|other| other.link != one.link);
            all.push(one.clone());
        });
        one
    }

    pub fn remove(&self, id: &str) {
        self.change(|all| all.retain(|one| one.id != id));
    }

    /// Looks at those whose time has come, or at all of them, and returns the downloads for what is new.
    ///
    /// What it returns is noted as seen, and does not come again. So when it is stopped in the middle, it returns what it
    /// has found until then.
    pub fn look(
        &self,
        fetcher: &Fetcher,
        queue: &DownloadQueue,
        all: bool,
        stop: &Stop,
    ) -> Result<Vec<Job>, FetchError> {
        let mut jobs = Vec::new();
        let looked = self.look_and(fetcher, queue, all, stop, &mut |made| {
            jobs.extend(made);
            Ok(())
        });
        match looked {
            Err(e) if jobs.is_empty() => Err(e),
            _ => Ok(jobs),
        }
    }

    /// The same, but gives the downloads of each list to `take` before they are noted as seen. When the program is ended
    /// in the middle, none is lost.
    pub fn look_and(
        &self,
        fetcher: &Fetcher,
        queue: &DownloadQueue,
        all: bool,
        stop: &Stop,
        take: &mut dyn FnMut(Vec<Job>) -> Result<(), FetchError>,
    ) -> Result<(), FetchError> {
        let _turn = self.looking.take(stop)?;
        let mut asked = 0;
        for one in self.all() {
            let since = one.looked_at.map(|at| self.now().since(at).unwrap_or_default());
            if !all && since.is_some_and(|since| since < Self::BETWEEN) {
                continue;
            }
            // One after the other with a breath between them. Many at once look like an attack.
            if asked > 0 {
                self.clock.wait(Duration::from_secs(3), stop)?;
            }
            asked += 1;
            let info = match fetcher.look_up(&one.link, true, &queue.options(), stop) {
                Ok(info) => info,
                Err(FetchError::Failed(failure)) => {
                    self.replace(Followed { looked_at: Some(self.now()), problem: Some(failure.kind), ..one });
                    continue;
                }
                Err(e) => return Err(e),
            };
            let seen: HashSet<&str> = one.seen.iter().map(|name| &**name).collect();
            let is_fresh = |entry: &&MediaEntry| is_there(entry) && !seen.contains(name(entry));
            let fresh: Vec<_> = info.entries.iter().filter(is_fresh).cloned().collect();
            let mut made = queue.make_jobs(&info, &fresh, &one.choice);
            made.retain(|job| {
                let key = job.key();
                queue.already_there(&key).is_none() && !queue.is_queued(&key)
            });
            for job in &mut made {
                job.folder.clone_from(&one.folder);
                job.list_number = None;
                job.list_count = None;
            }
            if !made.is_empty() {
                take(made)?;
            }
            // Whoever removes one from the list does not get it again.
            let mut seen = one.seen;
            seen.extend(fresh.iter().map(|entry| name(entry).to_owned()));
            self.replace(Followed { seen, looked_at: Some(self.now()), problem: None, ..one });
        }
        Ok(())
    }

    fn now(&self) -> Moment {
        self.clock.now().into()
    }

    /// Unless it was removed meanwhile.
    fn replace(&self, one: Followed) {
        self.change(|all| {
            if let Some(at) = all.iter().position(|other| other.id == one.id) {
                all[at] = one;
            }
        });
    }

    fn change(&self, change: impl FnOnce(&mut Vec<Followed>)) {
        {
            let mut file = lock(&self.file);
            let mut content = load(&mut file);
            change(&mut content.lists);
            // When it can't be written, it looks again the next time.
            _ = json::to_string(&content).map(|text| file.save(&text));
        }
        self.changed.tell(|listener| listener());
    }
}

fn load(file: &mut KeptFile) -> Content {
    file.load::<Option<Whole>>().flatten().map(|whole| whole.0).unwrap_or_default()
}

fn is_there(entry: &MediaEntry) -> bool {
    !matches!(entry.live, LiveState::LiveNow | LiveState::NotStarted)
}

fn name(entry: &MediaEntry) -> &str {
    if entry.id.is_empty() { &entry.link } else { &entry.id }
}
