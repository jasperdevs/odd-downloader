//! Looks links up and downloads them with yt-dlp.

mod download;
mod place;

use crate::answers::Answers;
use crate::listeners::Listeners;
use crate::turn::Turn;
use crate::{FetchError, lock, paths};
use odd_base::failures::{Failure, FailureKind, Remedy, read as read_failure};
use odd_base::job::EngineOptions;
use odd_base::media_info::{LiveState, MediaInfo};
use odd_base::yt_dlp_args::{self, YtDlpSetup};
use odd_base::{links, text};
use odd_tools::{Clock, Error, Runner, Stop, SystemClock, Tool, ToolProgress, ToolStore};
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

const BETWEEN_REPAIRS: Duration = Duration::from_secs(3 * 60 * 60);
const LONGEST_LOOKUP: Duration = Duration::from_secs(6 * 60);
const LONGEST_SEARCH: Duration = Duration::from_secs(60);

/// What one try gave: something, or why not. The error is for what is not about the link.
type Tried<T> = Result<Result<T, Failure>, FetchError>;

/// Looks links up and downloads them with yt-dlp. When a site has changed it gets a newer yt-dlp by itself, and when a
/// new yt-dlp is the one that fails it goes back to the one before.
pub struct Fetcher {
    tools: Arc<ToolStore>,
    runner: Arc<dyn Runner>,
    data_folder: PathBuf,
    clock: Arc<dyn Clock>,
    answers: Answers,
    repair: Turn,
    repaired_at: Mutex<Option<SystemTime>>,
    stays_ready: bool,
    tool_loading: Listeners<dyn Fn(ToolProgress) + Send + Sync>,
}

impl Fetcher {
    pub fn new(tools: Arc<ToolStore>, runner: Arc<dyn Runner>, data_folder: impl Into<PathBuf>) -> Self {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        Self {
            tools,
            runner,
            data_folder: data_folder.into(),
            answers: Answers::new(clock.clone()),
            clock,
            repair: Turn::default(),
            repaired_at: Mutex::default(),
            stays_ready: false,
            tool_loading: Listeners::default(),
        }
    }

    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.answers = Answers::new(clock.clone());
        self.clock = clock;
        self
    }

    /// After a link was looked up it is mostly downloaded. With this, yt-dlp is started for that meanwhile.
    pub fn staying_ready(mut self) -> Self {
        self.stays_ready = true;
        self
    }

    /// Calls this on any thread while a helper is being fetched.
    pub fn on_tool_loading(&self, listener: Arc<dyn Fn(ToolProgress) + Send + Sync>) {
        self.tool_loading.add(listener);
    }

    pub fn tools(&self) -> &Arc<ToolStore> {
        &self.tools
    }

    /// For when a link is likely to come soon: starts yt-dlp ahead, if it is there. Nobody has to wait for it.
    pub fn get_ready(&self) -> JoinHandle<()> {
        let (tools, runner) = (self.tools.clone(), self.runner.clone());
        std::thread::spawn(move || {
            if let Some(program) = tools.program(Tool::YtDlp) {
                runner.prepare(&program);
            }
        })
    }

    /// What the link leads to.
    pub fn look_up(
        &self,
        link: &str,
        whole_list: bool,
        options: &EngineOptions,
        stop: &Stop,
    ) -> Result<MediaInfo, FetchError> {
        let Some(clean) = links::try_clean(link) else {
            return Err(FetchError::failed(FailureKind::BadLink, Remedy::None, link));
        };
        let mut answer = String::new();
        let mut info = self.with_care(&clean, options, true, stop, &mut |program, setup, stop| {
            let limit = stop.within(LONGEST_LOOKUP);
            if self.stays_ready {
                self.prepare_soon(program);
            }
            let arguments = yt_dlp_args::probe(&clean, setup, whole_list)?;
            let result = match self.runner.run(program, &arguments, None, &limit, true) {
                Err(Error::Stopped) if !stop.is_stopped() => return Ok(Err(no_answer())),
                result => result?,
            };
            let Some(json) = result.output.into_iter().rfind(|line| line.starts_with('{')) else {
                return Ok(Err(read_failure(&result.errors)));
            };
            let read = MediaInfo::parse(&json).map_err(|e| site_changed(e.0));
            answer = json;
            Ok(read)
        })?;

        if info.link.is_empty() {
            info.link = clean.clone();
        }
        if info.only_protected {
            return Err(FetchError::failed(FailureKind::Protected, Remedy::None, "Every format has DRM."));
        }
        if info.is_list && (1..=12).contains(&info.entries.len()) && info.entries.iter().all(|e| e.is_list) {
            self.open_tabs(&mut info, options, stop)?;
        }
        if info.is_list && info.entries.is_empty() {
            return Err(FetchError::failed(FailureKind::NothingThere, Remedy::None, "An empty list."));
        }
        if !info.is_list && info.formats.is_empty() && info.live == LiveState::NotStarted {
            return Err(FetchError::failed(FailureKind::NotStarted, Remedy::TryLater, "Not started yet."));
        }

        // A list of one is a video: a post with a single clip.
        if info.is_list
            && let [only] = &*info.entries
            && !only.is_list
            && !only.link.is_empty()
            && only.link != clean
        {
            return self.look_up(&only.link, false, options, stop);
        }
        if !info.is_list && options.sign_in_browser.is_none() {
            self.answers.keep(&info.link, &answer);
        }
        Ok(info)
    }

    /// The run that begins now takes the one that waits. This one is for the download after it.
    fn prepare_soon(&self, program: &Path) {
        let (runner, clock, program) = (self.runner.clone(), self.clock.clone(), program.to_owned());
        std::thread::spawn(move || {
            _ = clock.wait(Duration::from_millis(60), &Stop::new());
            runner.prepare(&program);
        });
    }

    /// What a site finds for these words, as a list.
    pub fn search(
        &self,
        words: &str,
        site: &str,
        most: i32,
        options: &EngineOptions,
        stop: &Stop,
    ) -> Result<MediaInfo, FetchError> {
        self.with_care(&format!("https://{site}.com/"), options, false, stop, &mut |program, setup, stop| {
            let limit = stop.within(LONGEST_SEARCH);
            // A search shows the same to everyone, so no sign-in is sent along.
            let setup = YtDlpSetup { cookies_from_browser: None, ..setup.clone() };
            let arguments = yt_dlp_args::search(words, site, most, &setup)?;
            let result = match self.runner.run(program, &arguments, None, &limit, true) {
                Err(Error::Stopped) if !stop.is_stopped() => return Ok(Err(no_answer())),
                result => result?,
            };
            let Some(json) = result.output.iter().rfind(|line| line.starts_with('{')) else {
                return Ok(Err(read_failure(&result.errors)));
            };
            Ok(match MediaInfo::parse(json) {
                Ok(mut found) => {
                    found.entries.retain(|entry| !entry.is_list && !entry.link.is_empty());
                    Ok(found)
                }
                Err(e) => Err(site_changed(e.0)),
            })
        })
    }

    /// The front page of a channel holds its tabs (Videos, Shorts). What people want is what is on them.
    fn open_tabs(&self, info: &mut MediaInfo, options: &EngineOptions, stop: &Stop) -> Result<(), FetchError> {
        let mut all = Vec::new();
        let mut seen = HashSet::new();
        for tab in std::mem::take(&mut info.entries) {
            let inside = match self.look_up(&tab.link, true, options, stop) {
                Ok(inside) => inside,
                // A tab with nothing on it.
                Err(FetchError::Failed(_)) => continue,
                Err(e) => return Err(e),
            };
            for mut entry in inside.entries {
                if !entry.is_list && !entry.link.is_empty() && seen.insert(entry.link.clone()) {
                    entry.number = all.len() as i32 + 1;
                    all.push(entry);
                }
            }
        }
        info.entries = all;
        Ok(())
    }

    fn need(&self, tool: Tool, stop: &Stop) -> Result<PathBuf, FetchError> {
        self.tools.need(tool, &|progress| self.tell_loading(progress), stop).map_err(|e| match e {
            Error::Web(message) => FetchError::failed(FailureKind::NoNetwork, Remedy::TryAgain, message),
            Error::Io(e) if is_disk_full(&e) => disk_full(&e),
            Error::Io(e) => FetchError::failed(FailureKind::HelperMissing, Remedy::UpdateHelpers, format!("{e} ")),
            Error::Tool { message, inner } => {
                let detail = format!("{message} {}", inner.unwrap_or_default());
                FetchError::failed(FailureKind::HelperMissing, Remedy::UpdateHelpers, detail)
            }
            e => e.into(),
        })
    }

    fn tell_loading(&self, progress: ToolProgress) {
        self.tool_loading.tell(|listener| listener(progress));
    }

    /// Tries it with the yt-dlp that is here, and with another one when that is the likely cure.
    fn with_care<T>(
        &self,
        link: &str,
        options: &EngineOptions,
        needs_deno: bool,
        stop: &Stop,
        attempt: &mut dyn FnMut(&Path, &YtDlpSetup, &Stop) -> Tried<T>,
    ) -> Result<T, FetchError> {
        let program = self.need(Tool::YtDlp, stop)?;
        if needs_deno && links::needs_java_script(link) {
            self.need(Tool::Deno, stop)?;
        }

        let setup = self.setup(options);
        let mut attempt = |program: &Path| match attempt(program, &setup, stop) {
            // The program is gone or may not start: a virus scanner took it away.
            Err(FetchError::Other(Error::Start(e))) => Ok(Err(Failure {
                kind: FailureKind::HelperBroken,
                remedy: Remedy::UpdateHelpers,
                detail: e.to_string(),
            })),
            tried => tried,
        };
        // What came of it counts, also when that can't be noted.
        let prove = || _ = self.tools.prove(Tool::YtDlp);
        let mut failure = match attempt(&program)? {
            Ok(value) => {
                prove();
                return Ok(value);
            }
            Err(failure) => failure,
        };

        let may_help = failure.update_may_help();
        if may_help || matches!(failure.kind, FailureKind::Unknown | FailureKind::HelperBroken) {
            // First the version before, when this one is new and has not worked for anything yet.
            if !self.tools.state(Tool::YtDlp).proven
                && let Some(before) = self.tools.previous_program(Tool::YtDlp)
                && let Ok(value) = attempt(&before)?
            {
                _ = self.tools.go_back(Tool::YtDlp);
                return Ok(value);
            }

            if may_help
                && self.repair(options, &program, stop)?
                && let Some(newer) = self.tools.program(Tool::YtDlp)
            {
                match attempt(&newer)? {
                    Ok(value) => {
                        prove();
                        return Ok(value);
                    }
                    Err(second) => failure = second,
                }
            }
        }
        Err(FetchError::Failed(failure))
    }

    /// Looks for a newer yt-dlp because this one cannot cope. Returns true when there is another one now.
    fn repair(&self, options: &EngineOptions, used: &Path, stop: &Stop) -> Result<bool, FetchError> {
        let _turn = self.repair.take(stop)?;
        // Another download has just done it.
        if self.tools.program(Tool::YtDlp).is_some_and(|now| now != used) {
            return Ok(true);
        }
        let now = self.clock.now();
        {
            let mut last = lock(&self.repaired_at);
            if last.is_some_and(|last| now.duration_since(last).unwrap_or_default() < BETWEEN_REPAIRS) {
                return Ok(false);
            }
            *last = Some(now);
        }
        for daily in [false, true] {
            if daily && !options.daily_when_needed {
                break;
            }
            match self.tools.update(Tool::YtDlp, daily, &|progress| self.tell_loading(progress), stop) {
                Ok(true) => return Ok(true),
                Err(e @ (Error::Stopped | Error::Start(_))) => return Err(e.into()),
                Ok(false) | Err(_) => {}
            }
        }
        Ok(false)
    }

    fn setup(&self, options: &EngineOptions) -> YtDlpSetup {
        let ffmpeg = self.tools.program(Tool::Ffmpeg);
        YtDlpSetup {
            ffmpeg_folder: ffmpeg.and_then(|program| program.parent().map(paths::text)),
            deno_path: self.tools.program(Tool::Deno).map(|program| paths::text(&program)),
            cache_folder: Some(paths::text(&self.data_folder.join("cache"))),
            cookies_from_browser: options.sign_in_browser.clone(),
        }
    }
}

fn no_answer() -> Failure {
    Failure { kind: FailureKind::NoNetwork, remedy: Remedy::TryAgain, detail: "No answer in time.".to_owned() }
}

fn site_changed(detail: String) -> Failure {
    Failure { kind: FailureKind::SiteChanged, remedy: Remedy::UpdateHelpers, detail }
}

fn disk_full(e: &io::Error) -> FetchError {
    FetchError::failed(FailureKind::DiskFull, Remedy::FreeSpace, e.to_string())
}

fn is_disk_full(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::StorageFull
        || cfg!(windows) && matches!(e.raw_os_error(), Some(0x70 | 0x27))
        || text::contains(&e.to_string(), "No space left")
}
