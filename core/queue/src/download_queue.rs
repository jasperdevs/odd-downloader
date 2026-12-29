//! The downloads, in order.
//!
//! Two locks keep it whole. `state` is the list in memory, held only for moments and never while something is written,
//! told or stopped. `store` is the file: whoever has it writes the newest list, and those who waited for it meanwhile
//! find that theirs is already in it. `store` is always taken before `state`, never the other way round.

use crate::listeners::Listeners;
use crate::queue_store::{Done, QueueStore};
use crate::{FetchError, Fetcher, lock, new_id, paths};
use odd_base::Moment;
use odd_base::choices::{self, DownloadChoice, SponsorParts};
use odd_base::failures::{Failure, FailureKind, Remedy};
use odd_base::file_names;
use odd_base::job::{EngineOptions, Job, JobProgress, JobState};
use odd_base::media_info::{LiveState, MediaEntry, MediaInfo};
use odd_base::text;
use odd_tools::{Clock, Stop, SystemClock};
use std::collections::{HashMap, HashSet};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

const PAUSES: [Duration; 3] = [Duration::from_secs(4), Duration::from_secs(20), Duration::from_secs(60)];
const ENOUGH_TO_GO_ON: i64 = 256 * 1024;

type OnChanged = dyn Fn() + Send + Sync;
/// Gets the id of the job.
type OnProgress = dyn Fn(&str, &JobProgress) + Send + Sync;
type OnEnded = dyn Fn(&Job) + Send + Sync;

/// The downloads, in order. Runs a few at once, remembers all of them over a restart, and goes on where it stopped.
/// What it tells comes on any thread. When it is dropped everything stops, and goes on after the next start.
pub struct DownloadQueue(Arc<Shared>);

struct Shared {
    fetcher: Arc<Fetcher>,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    /// Told when a download has ended, for [`DownloadQueue::close`].
    ended: Condvar,
    store: Mutex<Store>,
    /// Stopped when nothing waits for its hour any more.
    over: Stop,
    on_changed: Listeners<OnChanged>,
    on_progress: Listeners<OnProgress>,
    on_ended: Listeners<OnEnded>,
}

struct Store {
    file: QueueStore,
    /// The version of the list that is in the file.
    written: u64,
}

struct State {
    jobs: Vec<Arc<Job>>,
    done: Done,
    running: HashMap<String, Stop>,
    progress: HashMap<String, JobProgress>,
    pausing: HashSet<String>,
    /// The downloads that have a thread. One is still there while it tells that it has ended.
    threads: usize,
    /// Somebody looks for those that wait for their hour.
    has_alarm: bool,
    options: Arc<EngineOptions>,
    closing: bool,
    /// Goes up with every change that belongs into the file.
    version: u64,
    /// The keys of what waits, runs or is paused, and for which version.
    queued: Option<(u64, HashSet<String>)>,
}

/// What has to happen after the lock is given back.
#[derive(Default)]
struct After {
    stop: Vec<Stop>,
    start: Vec<(Arc<Job>, Stop)>,
}

impl State {
    fn find(&self, id: &str) -> Option<usize> {
        self.jobs.iter().position(|job| job.id == id)
    }

    /// Changes one job. Whoever has seen the old one keeps it.
    fn change(&mut self, at: usize, change: impl FnOnce(&mut Job)) {
        change(Arc::make_mut(&mut self.jobs[at]));
        self.touch();
    }

    fn touch(&mut self) {
        self.version += 1;
    }

    fn has_room(&self) -> bool {
        !self.closing && self.running.len() < self.options.at_once.clamp(1, 10) as usize
    }

    /// Takes as many as there is room for. Their threads begin when the lock is given back.
    fn start(&mut self, now: Moment, after: &mut After) {
        while self.has_room() {
            // One that was paused and set going again may not have stopped yet. It starts when it has.
            let is_ready = |job: &&Arc<Job>| {
                job.state == JobState::Waiting && !is_later(job, now) && !self.running.contains_key(&job.id)
            };
            // A recording that was ended becomes its file before anything new begins.
            let place =
                |wanted: &dyn Fn(&Arc<Job>) -> bool| self.jobs.iter().position(|job| wanted(job) && is_ready(&job));
            let Some(at) = place(&|job| job.stopped).or_else(|| place(&|_| true)) else { return };
            self.change(at, |job| {
                job.state = JobState::Running;
                forget_failure(job);
            });
            let (job, stop) = (self.jobs[at].clone(), Stop::new());
            self.running.insert(job.id.clone(), stop.clone());
            self.progress.insert(job.id.clone(), JobProgress::default());
            self.threads += 1;
            after.start.push((job, stop));
        }
    }

    /// Stops one until it is resumed. What is live does not wait, so a recording ends here and is kept.
    fn pause(&mut self, at: usize, after: &mut After) {
        let id = self.jobs[at].id.clone();
        if self.jobs[at].live && self.jobs[at].state == JobState::Running {
            return self.finish(at, after);
        }
        if let Some(stop) = self.running.get(&id) {
            after.stop.push(stop.clone());
            self.pausing.insert(id.clone());
        }
        if matches!(self.jobs[at].state, JobState::Waiting | JobState::Running) {
            let came = self.progress.get(&id).and_then(|progress| progress.share);
            self.change(at, |job| {
                job.state = JobState::Paused;
                job.came = came.or(job.came);
            });
        }
    }

    fn finish(&mut self, at: usize, after: &mut After) {
        let job = &self.jobs[at];
        if job.live && job.state == JobState::Running && !job.stopped {
            after.stop.extend(self.running.get(&job.id).cloned());
            self.change(at, |job| job.stopped = true);
        }
    }

    fn resume(&mut self, at: usize) {
        if matches!(self.jobs[at].state, JobState::Paused | JobState::Failed) {
            self.change(at, |job| {
                job.state = JobState::Waiting;
                job.stopped = false;
                job.ended_at = None;
                forget_failure(job);
            });
        }
    }

    fn move_to_front(&mut self, at: usize) {
        let mut job = self.jobs.remove(at);
        if job.start_at.is_some() {
            Arc::make_mut(&mut job).start_at = None;
        }
        let first = self.jobs.iter().position(|job| job.state == JobState::Waiting);
        self.jobs.insert(first.unwrap_or(self.jobs.len()), job);
        self.touch();
    }

    /// Puts waiting jobs before this one, each before the one that was put there last.
    fn move_before<'a>(&mut self, id: &str, others: impl Iterator<Item = &'a str>) {
        let mut turns = HashMap::new();
        for other in others.filter(|other| *other != id) {
            let turn = turns.len();
            turns.entry(other).or_insert(turn);
        }
        let mut moved = Vec::with_capacity(turns.len());
        self.jobs.retain(|job| {
            let turn = if job.state == JobState::Waiting { turns.remove(&*job.id) } else { None };
            moved.extend(turn.map(|turn| (turn, job.clone())));
            turn.is_none()
        });
        moved.sort_by_key(|(turn, _)| std::cmp::Reverse(*turn));
        let first = self.find(id).unwrap_or(self.jobs.len());
        let now = moved.into_iter().map(|(_, mut job)| {
            if job.start_at.is_some() {
                Arc::make_mut(&mut job).start_at = None;
            }
            job
        });
        self.jobs.splice(first..first, now);
        self.touch();
    }

    /// How long until the next one that waits for its hour has to be looked at, or None when there is none.
    fn next_look(&self, now: Moment) -> Option<Duration> {
        let next = self.jobs.iter().filter(|job| is_later(job, now)).filter_map(|job| job.start_at).min()?;
        // One look a minute, because a computer that slept has lost count of longer waits.
        Some(next.since(now).unwrap_or_default().clamp(Duration::from_secs(1), Duration::from_secs(60)))
    }
}

fn is_later(job: &Job, now: Moment) -> bool {
    job.state == JobState::Waiting && job.start_at.is_some_and(|at| at > now)
}

fn forget_failure(job: &mut Job) {
    job.failure = None;
    job.failure_detail.clear();
    job.remedy = Remedy::None;
}

impl DownloadQueue {
    /// The list in this data folder. Nothing starts before something is added, or before [`Self::pump`].
    pub fn new(fetcher: Arc<Fetcher>, data_folder: &Path, options: EngineOptions) -> Arc<Self> {
        Self::with(fetcher, data_folder, options, Arc::new(SystemClock), false)
    }

    /// Changes the list and downloads nothing: for the command line, when the window is closed.
    pub fn only_list(fetcher: Arc<Fetcher>, data_folder: &Path, options: EngineOptions) -> Arc<Self> {
        Self::with(fetcher, data_folder, options, Arc::new(SystemClock), true)
    }

    pub fn with(
        fetcher: Arc<Fetcher>,
        data_folder: &Path,
        options: EngineOptions,
        clock: Arc<dyn Clock>,
        only_list: bool,
    ) -> Arc<Self> {
        let mut file = QueueStore::new(data_folder);
        let (mut jobs, done) = file.load();
        // What was running when the program ended goes on.
        for job in &mut jobs {
            if job.state == JobState::Running {
                Arc::make_mut(job).state = JobState::Waiting;
            }
        }
        let state = State {
            jobs,
            done,
            running: HashMap::new(),
            progress: HashMap::new(),
            pausing: HashSet::new(),
            threads: 0,
            has_alarm: false,
            options: Arc::new(options),
            closing: only_list,
            version: 0,
            queued: None,
        };
        Arc::new(Self(Arc::new(Shared {
            fetcher,
            clock,
            state: Mutex::new(state),
            ended: Condvar::new(),
            store: Mutex::new(Store { file, written: 0 }),
            over: Stop::new(),
            on_changed: Listeners::default(),
            on_progress: Listeners::default(),
            on_ended: Listeners::default(),
        })))
    }

    /// Calls this when a job was added, changed or removed.
    pub fn on_changed(&self, listener: Arc<OnChanged>) {
        self.0.on_changed.add(listener);
    }

    /// Calls this when a running job moved on.
    pub fn on_progress(&self, listener: Arc<OnProgress>) {
        self.0.on_progress.add(listener);
    }

    /// Calls this when a job ended, well or not.
    pub fn on_ended(&self, listener: Arc<OnEnded>) {
        self.0.on_ended.add(listener);
    }

    pub fn jobs(&self) -> Vec<Arc<Job>> {
        self.0.state().jobs.clone()
    }

    pub fn progress(&self, id: &str) -> Option<JobProgress> {
        self.0.state().progress.get(id).cloned()
    }

    /// Waiting for its hour, and not for room.
    pub fn is_later(&self, job: &Job) -> bool {
        is_later(job, self.0.now())
    }

    pub fn is_busy(&self) -> bool {
        let state = self.0.state();
        !state.running.is_empty() || state.jobs.iter().any(|job| job.state == JobState::Waiting)
    }

    pub fn options(&self) -> Arc<EngineOptions> {
        self.0.state().options.clone()
    }

    pub fn set_options(&self, options: EngineOptions) {
        self.0.state().options = Arc::new(options);
        self.pump();
    }

    /// The file of an earlier download of the same thing in the same form, if it is still there.
    pub fn already_there(&self, key: &str) -> Option<String> {
        let path = self.0.state().done.find(key).map(str::to_owned);
        path.filter(|path| paths::is_file(path))
    }

    /// Forgets which files were downloaded before. The files stay.
    pub fn forget_done(&self) {
        self.0.change(|state, _| {
            state.done.clear();
            state.touch();
        });
    }

    /// The same for a list that is not open here.
    pub fn forget_done_in(data_folder: &Path) -> io::Result<()> {
        let mut file = QueueStore::new(data_folder);
        let (jobs, done) = file.load();
        if done.is_empty() { Ok(()) } else { file.save(&jobs, &Done::default().now()) }
    }

    /// Also knows what another list has downloaded.
    pub fn learn_from(&self, data_folder: &Path) {
        let (_, other) = QueueStore::new(data_folder).load();
        self.0.state().done.learn(&other);
    }

    /// True when the same thing is waiting or running.
    pub fn is_queued(&self, key: &str) -> bool {
        let mut state = self.0.state();
        let version = state.version;
        if let Some((_, keys)) = state.queued.as_ref().filter(|(of, _)| *of == version) {
            return keys.contains(key);
        }
        // Somebody who asks for one mostly asks for many.
        let is_open = |job: &&Arc<Job>| matches!(job.state, JobState::Waiting | JobState::Running | JobState::Paused);
        let keys: HashSet<_> = state.jobs.iter().filter(is_open).map(|job| job.key()).collect();
        let has = keys.contains(key);
        state.queued = Some((version, keys));
        has
    }

    /// A choice with what the settings add to it. Later changes of the settings are for later downloads.
    pub fn whole(&self, choice: &DownloadChoice) -> DownloadChoice {
        whole(choice, &self.options())
    }

    /// Makes the job that gives a finished file another form, beside the first one.
    pub fn make_conversion(&self, file: &str, choice: &DownloadChoice, from: Option<&Job>) -> Job {
        let none = Job::default();
        let from = from.unwrap_or(&none);
        Job {
            id: new_id(),
            source: Some(file.to_owned()),
            link: from.link.clone(),
            media_id: from.media_id.clone(),
            site: from.site.clone(),
            title: if from.title.is_empty() { paths::stem(file).to_owned() } else { from.title.clone() },
            picture: from.picture.clone(),
            seconds: from.seconds,
            choice: choice.clone(),
            folder: paths::folder_of(file),
            ..Job::default()
        }
    }

    /// Makes the job for a single video.
    pub fn make_job(&self, info: &MediaInfo, choice: &DownloadChoice, expected_bytes: Option<i64>) -> Job {
        let options = self.options();
        let offers = if choice.audio_only || choice.only_subtitles { Vec::new() } else { choices::video_offers(info) };
        let offer = choices::expected(&offers, choice);
        let name = offer.and_then(|offer| offer.name);
        let height = offer.and_then(|offer| offer.height);
        Job {
            id: new_id(),
            link: info.link.clone(),
            media_id: info.id.clone(),
            site: info.site.clone(),
            title: info.title.clone(),
            picture: info.picture.clone(),
            seconds: info.seconds,
            live: info.live == LiveState::LiveNow,
            choice: whole(choice, &options),
            height: name,
            pick: height.filter(|_| choice.max_height.is_some() && height != name),
            expected_bytes,
            folder: options.folder.clone(),
            ..Job::default()
        }
    }

    /// Makes the jobs for the chosen videos of a list.
    pub fn make_jobs(&self, list: &MediaInfo, chosen: &[MediaEntry], choice: &DownloadChoice) -> Vec<Job> {
        let options = self.options();
        let choice = whole(choice, &options);
        // Three pictures of a post do not need a folder with numbers.
        let own_folder = options.list_folders && list.entries.len() > 1 && !list.list_title.is_empty();
        let folder = if own_folder {
            let name = file_names::from_with(&list.list_title, "List", 100);
            paths::text(&Path::new(&options.folder).join(name))
        } else {
            options.folder.clone()
        };
        let count = list.entries.iter().map(|entry| entry.number).max().unwrap_or(0);
        let make = |entry: &MediaEntry| {
            let has_link = !entry.link.is_empty();
            Job {
                id: new_id(),
                link: if has_link { &entry.link } else { &list.link }.clone(),
                list_item: entry.list_item.filter(|_| !has_link),
                media_id: entry.id.clone(),
                site: if entry.site.is_empty() { &list.site } else { &entry.site }.clone(),
                title: entry.title.clone(),
                picture: entry.picture.clone(),
                seconds: entry.seconds,
                choice: choice.clone(),
                list_title: list.list_title.clone(),
                list_number: own_folder.then_some(entry.number),
                list_count: own_folder.then_some(count),
                folder: folder.clone(),
                ..Job::default()
            }
        };
        chosen.iter().map(make).collect()
    }

    pub fn add(&self, jobs: impl IntoIterator<Item = Job>) {
        // What makes them may ask for something here.
        let added_at = self.0.now();
        let ready = |job| Arc::new(Job { state: JobState::Waiting, added_at, ..job });
        let jobs: Vec<_> = jobs.into_iter().map(ready).collect();
        self.0.change_and_start(|state, _| {
            state.jobs.extend(jobs);
            state.touch();
        });
    }

    /// Starts what is waiting. Call it once after the program has started.
    pub fn pump(&self) {
        self.0.pump();
    }

    /// Stops one until it is resumed. What is live does not wait, so a recording ends here and is kept.
    pub fn pause(&self, id: &str) {
        self.pause_these(&[id]);
    }

    /// What "all" does next: true to pause, false to go on, and None when there is nothing for it to do.
    pub fn can_pause_all(&self) -> Option<bool> {
        let state = self.0.state();
        if state.jobs.iter().any(|job| can_pause(job)) {
            Some(true)
        } else {
            state.jobs.iter().any(|job| job.state == JobState::Paused).then_some(false)
        }
    }

    /// All but recordings, which would miss what goes on meanwhile.
    pub fn pause_all(&self) {
        self.0.change(|state, after| {
            for at in 0..state.jobs.len() {
                if can_pause(&state.jobs[at]) {
                    state.pause(at, after);
                }
            }
        });
    }

    /// Ends a recording, and makes its file of what is there.
    pub fn finish(&self, id: &str) {
        self.0.change(|state, after| {
            if let Some(at) = state.find(id) {
                state.finish(at, after);
            }
        });
    }

    pub fn resume_all(&self) {
        let paused = self.jobs().into_iter().filter(|job| job.state == JobState::Paused);
        self.resume_these(&paused.map(|job| job.id.clone()).collect::<Vec<_>>());
    }

    /// Goes on with a paused job, or tries a failed one again.
    pub fn resume(&self, id: &str) {
        self.resume_these(&[id]);
    }

    /// Takes a job off the list. Files that are finished stay; what was half done goes.
    pub fn remove(&self, id: &str) {
        self.remove_these(&[id]);
    }

    /// Takes those off the list that are finished, or with `failed` those that did not work. With `only` not more than
    /// these.
    pub fn clear_ended(&self, failed: bool, only: Option<&HashSet<String>>) {
        let state = if failed { JobState::Failed } else { JobState::Done };
        self.take_off(|job| job.state == state && only.is_none_or(|only| only.contains(&job.id)), failed);
    }

    /// Those that wait for a time do not wait any more. Their order stays.
    pub fn start_all_now(&self) {
        let now = self.0.now();
        self.0.change_and_start(|state, _| {
            for at in 0..state.jobs.len() {
                if is_later(&state.jobs[at], now) {
                    state.change(at, |job| job.start_at = None);
                }
            }
        });
    }

    /// Puts a waiting job at the front. One that was for later starts now.
    pub fn move_to_front(&self, id: &str) {
        self.move_these_to_front(&[id]);
    }

    /// Stops everything and waits until it has stopped. What was running goes on after the next start.
    pub fn close(&self) {
        self.0.stop_all();
        let state = self.0.state();
        let all = |state: &mut State| state.threads > 0;
        let waited = self.0.ended.wait_timeout_while(state, Duration::from_secs(8), all);
        let mut state = waited.unwrap_or_else(PoisonError::into_inner).0;
        state.touch();
        drop(state);
        self.0.save();
    }

    // The same for many at once: the file is written once, and not for each of them.

    pub(crate) fn pause_these(&self, ids: &[impl AsRef<str>]) {
        self.0.change(|state, after| {
            for at in places(state, ids) {
                state.pause(at, after);
            }
        });
    }

    pub(crate) fn resume_these(&self, ids: &[impl AsRef<str>]) {
        let now = self.0.now();
        self.0.change_and_start(|state, after| {
            for at in places(state, ids) {
                state.resume(at);
                // Whoever comes first gets the room.
                state.start(now, after);
            }
        });
    }

    pub(crate) fn move_these_to_front(&self, ids: &[impl AsRef<str>]) {
        let now = self.0.now();
        self.0.change_and_start(|state, after| {
            let mut ids = ids.iter().map(AsRef::as_ref);
            for id in ids.by_ref() {
                let is_it = |job: &Arc<Job>| job.state == JobState::Waiting && job.id == id;
                let Some(at) = state.jobs.iter().position(is_it) else { continue };
                state.move_to_front(at);
                if !state.has_room() {
                    // None of the others can start now, so all of them go before this one in one step.
                    state.move_before(id, ids);
                    return;
                }
                state.start(now, after);
            }
        });
    }

    pub(crate) fn remove_these(&self, ids: &[impl AsRef<str>]) {
        let mut ids: HashSet<&str> = ids.iter().map(AsRef::as_ref).collect();
        // Of two with the same id the first one goes.
        self.take_off(|job| ids.remove(&*job.id), true);
    }

    /// Takes jobs off the list, and with `forget` also what is half done of them.
    fn take_off(&self, mut is_one: impl FnMut(&Job) -> bool, forget: bool) {
        let mut is_other = false;
        let gone = self.0.change_quietly(|state, after| {
            let mut gone = Vec::new();
            state.jobs.retain(|job| {
                let goes = is_one(job);
                if goes {
                    gone.push(job.clone());
                }
                !goes
            });
            if gone.is_empty() {
                return gone;
            }
            is_other = true;
            state.touch();
            // One that still runs cleans up when it has stopped.
            gone.retain(|job| match state.running.get(&job.id) {
                Some(stop) => {
                    after.stop.push(stop.clone());
                    false
                }
                None => {
                    state.progress.remove(&job.id);
                    true
                }
            });
            gone
        });
        if forget {
            for job in gone {
                self.0.fetcher.forget(&job);
            }
        }
        if is_other {
            self.0.tell_changed();
        }
    }
}

impl Drop for DownloadQueue {
    fn drop(&mut self) {
        self.0.stop_all();
    }
}

fn can_pause(job: &Job) -> bool {
    job.state == JobState::Waiting || job.state == JobState::Running && !job.live
}

fn whole(choice: &DownloadChoice, options: &EngineOptions) -> DownloadChoice {
    let mut choice = choice.clone();
    if choice.sponsors == SponsorParts::Keep {
        choice.sponsors = options.sponsors;
    }
    if choice.more.is_empty() {
        choice.more.clone_from(&options.more);
    }
    if choice.sound_language.is_empty() {
        choice.sound_language.clone_from(&options.sound_language);
    }
    choice
}

/// Where these are, in the order they were asked for.
fn places(state: &State, ids: &[impl AsRef<str>]) -> Vec<usize> {
    if let [id] = ids {
        return state.find(id.as_ref()).into_iter().collect();
    }
    let mut all = HashMap::with_capacity(state.jobs.len());
    for (at, job) in state.jobs.iter().enumerate() {
        all.entry(&*job.id).or_insert(at);
    }
    ids.iter().filter_map(|id| all.get(id.as_ref()).copied()).collect()
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn now(&self) -> Moment {
        self.clock.now().into()
    }

    fn tell_changed(&self) {
        self.on_changed.tell(|listener| listener());
    }

    /// Changes the list, writes it down, and tells it when there was something to change.
    fn change(self: &Arc<Self>, change: impl FnOnce(&mut State, &mut After)) {
        let before = self.state().version;
        self.change_quietly(change);
        if self.state().version != before {
            self.tell_changed();
        }
    }

    /// The same, and starts what there is room for.
    fn change_and_start(self: &Arc<Self>, change: impl FnOnce(&mut State, &mut After)) {
        let now = self.now();
        let mut needs_alarm = false;
        self.change(|state, after| {
            change(state, after);
            state.start(now, after);
            if !state.closing && !state.has_alarm && state.next_look(now).is_some() {
                state.has_alarm = true;
                needs_alarm = true;
            }
        });
        if needs_alarm {
            let (shared, over, clock) = (Arc::downgrade(self), self.over.clone(), self.clock.clone());
            std::thread::spawn(move || watch_the_time(&shared, &*clock, &over));
        }
    }

    fn change_quietly<T>(self: &Arc<Self>, change: impl FnOnce(&mut State, &mut After) -> T) -> T {
        let mut after = After::default();
        let mut state = self.state();
        let before = state.version;
        let answer = change(&mut state, &mut after);
        let has_changed = state.version != before;
        drop(state);

        // This runs what waits for the stop, so nothing may be locked here.
        for stop in after.stop {
            stop.stop();
        }
        for (job, stop) in after.start {
            self.begin(job, stop);
        }
        if has_changed {
            self.save();
        }
        answer
    }

    fn pump(self: &Arc<Self>) {
        self.change_and_start(|_, _| {});
    }

    /// Writes the list as it is now, unless somebody else has just done that.
    fn save(&self) {
        let mut store = lock(&self.store);
        let (version, jobs, done) = {
            let state = self.state();
            if state.version <= store.written {
                return;
            }
            (state.version, state.jobs.clone(), state.done.now())
        };
        // Otherwise the list in memory is still right, and the next change writes it.
        if store.file.save(&jobs, &done).is_ok() {
            store.written = version;
        }
    }

    fn stop_all(&self) {
        let all: Vec<Stop> = {
            let mut state = self.state();
            state.closing = true;
            state.running.values().cloned().collect()
        };
        self.over.stop();
        for stop in all {
            stop.stop();
        }
    }

    fn begin(self: &Arc<Self>, job: Arc<Job>, stop: Stop) {
        let shared = self.clone();
        let of_thread = job.clone();
        let run = move || {
            let _thread = Thread(&shared);
            let ended = shared.run(&of_thread, &stop);
            shared.end(&of_thread, ended, true);
            shared.pump();
        };
        if let Err(e) = std::thread::Builder::new().name("download".to_owned()).spawn(run) {
            // The system has no room for one more. It is over before the next one is tried.
            let _thread = Thread(self);
            self.end(&job, Some(self.fail(&job, unknown(e.to_string()))), false);
        }
    }

    /// Downloads it, and tries again when that has a chance. None when it was stopped.
    fn run(&self, job: &Job, stop: &Stop) -> Option<Job> {
        let options = self.state().options.clone();
        let furthest = AtomicI64::new(0);
        let report = |progress: JobProgress| {
            furthest.fetch_max(progress.bytes, Ordering::Relaxed);
            self.report(&job.id, progress);
        };
        let mut turn = 0;
        loop {
            let before = furthest.load(Ordering::Relaxed);
            let download = || self.fetcher.download(job, &options, &report, stop);
            let failure = match catch_unwind(AssertUnwindSafe(download)) {
                Ok(Ok(outcome)) => {
                    if let Some(first) = outcome.files.first()
                        && !job.link.is_empty()
                        && !job.live
                    {
                        self.state().done.set(job.key(), first.clone());
                    }
                    return Some(Job {
                        state: JobState::Done,
                        files: outcome.files,
                        height: outcome.height.or(job.height),
                        note: outcome.note,
                        ended_at: Some(self.now()),
                        ..job.clone()
                    });
                }
                Ok(Err(FetchError::Stopped)) => return None,
                Ok(Err(FetchError::Failed(failure))) => failure,
                Ok(Err(e)) => return Some(self.fail(job, unknown(e.to_string()))),
                Err(panic) => return Some(self.fail(job, unknown(said_by(&*panic)))),
            };
            // A connection that keeps breaking still gets there, as long as every try comes further than the last.
            let came_further = furthest.load(Ordering::Relaxed) > before + ENOUGH_TO_GO_ON;
            if !failure.worth_retrying() || turn >= PAUSES.len() && !came_further {
                return Some(self.fail(job, failure));
            }
            if came_further {
                turn = 0;
            }
            self.report(&job.id, JobProgress { note: "again".to_owned(), ..JobProgress::default() });
            if self.clock.wait(PAUSES[turn], stop).is_err() {
                return None;
            }
            turn += 1;
        }
    }

    /// Takes what came of a download into the list. With `goes_on` the next one begins, so that both are written at once.
    fn end(self: &Arc<Self>, job: &Arc<Job>, ended: Option<Job>, goes_on: bool) {
        let ended = ended.map(Arc::new);
        let now = self.now();
        let was_removed = self.change_quietly(|state, after| {
            state.running.remove(&job.id);
            let was_paused = state.pausing.remove(&job.id);
            let at = state.find(&job.id);
            // How far a paused one came is still worth knowing.
            if !was_paused || ended.is_some() || at.is_none() {
                state.progress.remove(&job.id);
            }
            if let Some(at) = at {
                match &ended {
                    Some(ended) => state.jobs[at] = ended.clone(),
                    // Paused and set going again before it had stopped: its state is already what it should be.
                    None if !was_paused && state.jobs[at].state == JobState::Running => {
                        state.change(at, |job| job.state = JobState::Waiting);
                    }
                    None => {}
                }
            }
            state.touch();
            if goes_on {
                state.start(now, after);
            }
            at.is_none()
        });

        if was_removed && ended.as_ref().is_none_or(|ended| ended.state != JobState::Done) {
            self.fetcher.forget(job);
        }
        self.tell_changed();
        if let Some(ended) = ended.filter(|_| !was_removed) {
            self.on_ended.tell(|listener| listener(&ended));
        }
    }

    fn fail(&self, job: &Job, failure: Failure) -> Job {
        Job {
            state: JobState::Failed,
            failure: Some(failure.kind),
            remedy: failure.remedy,
            failure_detail: shortened(failure.detail),
            ended_at: Some(self.now()),
            ..job.clone()
        }
    }

    fn report(&self, id: &str, progress: JobProgress) {
        {
            let mut state = self.state();
            if !state.running.contains_key(id) {
                return;
            }
            state.progress.insert(id.to_owned(), progress.clone());
        }
        self.on_progress.tell(|listener| listener(id, &progress));
    }
}

/// A download that has a thread. However it ends, nobody waits for it for ever.
struct Thread<'a>(&'a Shared);

impl Drop for Thread<'_> {
    fn drop(&mut self) {
        self.0.state().threads -= 1;
        self.0.ended.notify_all();
    }
}

/// Starts those whose hour has come. Ends when none waits for one, and does not keep a list that nobody has any more.
fn watch_the_time(shared: &Weak<Shared>, clock: &dyn Clock, over: &Stop) {
    loop {
        let wait = {
            let Some(shared) = shared.upgrade() else { return };
            let now = shared.now();
            let mut state = shared.state();
            match state.next_look(now).filter(|_| !state.closing) {
                Some(wait) => wait,
                None => {
                    state.has_alarm = false;
                    return;
                }
            }
        };
        if clock.wait(wait, over).is_err() {
            return;
        }
        if let Some(shared) = shared.upgrade() {
            shared.pump();
        }
    }
}

fn unknown(detail: String) -> Failure {
    Failure { kind: FailureKind::Unknown, remedy: Remedy::TryAgain, detail }
}

fn said_by(panic: &(dyn std::any::Any + Send)) -> String {
    let text = panic.downcast_ref::<&str>().map(|text| (*text).to_owned());
    text.or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "It broke off.".to_owned())
}

/// The first 1000 letters, as .NET counts them.
fn shortened(mut detail: String) -> String {
    const MOST: usize = 1000;
    if text::length(&detail) > MOST {
        let mut letters = 0;
        let end = detail.char_indices().find(|(_, letter)| {
            letters += letter.len_utf16();
            letters > MOST
        });
        detail.truncate(end.map_or(detail.len(), |(at, _)| at));
    }
    detail
}
