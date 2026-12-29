use crate::listeners::Listeners;
use crate::{Fetcher, lock};
use odd_tools::{Error, Stop, Tool, ToolProgress, ToolStore};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// An update that has said nothing for so long has ended, one way or another.
const SILENCE: Duration = Duration::from_secs(20);

/// Whether somebody has said yes to the helpers. That is in the settings, so that it goes on at the next start.
pub trait Wanted: Send + Sync {
    fn is_wanted(&self) -> bool;
    fn set_wanted(&self, wanted: bool);
    /// For the log: a helper could not be had.
    fn not_had(&self, _why: &str) {}
}

/// yt-dlp, FFmpeg, and Deno, as the windows get them: nothing is loaded before somebody has pressed Download. A link that
/// needs them waits until then.
pub struct Helpers(Arc<Shared>);

struct Shared {
    tools: Arc<ToolStore>,
    settings: Arc<dyn Wanted>,
    state: Mutex<State>,
    news: Condvar,
    changed: Listeners<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct State {
    getting: Option<Stop>,
    last: Option<(ToolProgress, Instant)>,
    waiting: usize,
    /// How often they could not be had, and why the last time. Whoever waits counts, so that even the quickest end is not
    /// missed.
    problems: (usize, String),
    did_not_work: bool,
    /// Goes up when there may be something new for whoever waits.
    news: usize,
}

impl Helpers {
    /// From now on whoever needs a helper of `tools` waits here for a yes.
    pub fn new(tools: Arc<ToolStore>, fetcher: &Fetcher, settings: Arc<dyn Wanted>) -> Self {
        let shared = Arc::new(Shared {
            tools: tools.clone(),
            settings,
            state: Mutex::default(),
            news: Condvar::new(),
            changed: Listeners::default(),
        });
        // Weak, because both of them are in here themselves.
        let weak = Arc::downgrade(&shared);
        tools.set_supply(Some(Arc::new(move |tool, stop: &Stop| match weak.upgrade() {
            Some(shared) => shared.supply(tool, stop),
            None => Err(Error::Stopped),
        })));
        // A newer one, which comes when a site has changed.
        let weak = Arc::downgrade(&shared);
        fetcher.on_tool_loading(Arc::new(move |progress| {
            if let Some(shared) = weak.upgrade() {
                shared.tell(progress);
            }
        }));
        let weak = Arc::downgrade(&shared);
        tools.on_changed(move |_| {
            if let Some(shared) = weak.upgrade() {
                shared.state().last = None;
                shared.pulse();
            }
        });
        Self(shared)
    }

    /// Calls this on any thread for another state, but not for every bit of progress.
    pub fn on_changed(&self, listener: Arc<dyn Fn() + Send + Sync>) {
        self.0.changed.add(listener);
    }

    /// Deno is only for a few sites, and comes with the others.
    pub fn are_here(&self) -> bool {
        self.0.are_here()
    }

    /// They are on their way because somebody wanted them, so it can be canceled.
    pub fn is_getting(&self) -> bool {
        self.0.state().getting.is_some()
    }

    /// What is loading right now, also when it is only a newer one.
    pub fn progress(&self) -> Option<ToolProgress> {
        let state = self.0.state();
        let (progress, at) = state.last?;
        (state.getting.is_some() || at.elapsed() < SILENCE).then_some(progress)
    }

    /// A link can't go on before somebody has pressed Download.
    pub fn is_asking(&self) -> bool {
        let state = self.0.state();
        state.waiting > 0 && state.getting.is_none()
    }

    /// They are not all here yet, so a link can't be looked at.
    pub fn hold_up_links(&self) -> bool {
        self.is_asking() || self.is_getting() && !self.are_here()
    }

    pub fn did_not_work(&self) -> bool {
        self.0.state().did_not_work
    }

    /// Somebody has said yes.
    pub fn get(&self) {
        self.0.get();
    }

    pub fn cancel(&self) {
        if self.0.settings.is_wanted() {
            self.0.settings.set_wanted(false);
        }
        let getting = self.0.state().getting.clone();
        if let Some(stop) = getting {
            stop.stop();
        }
    }

    /// At the start of the app: what was wanted before and is not all here.
    pub fn go_on(&self) {
        if self.0.settings.is_wanted() && !self.are_here() {
            self.get();
        }
    }
}

impl Drop for Helpers {
    fn drop(&mut self) {
        let getting = self.0.state().getting.clone();
        if let Some(stop) = getting {
            stop.stop();
        }
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn are_here(&self) -> bool {
        self.tools.is_ready(Tool::YtDlp) && self.tools.is_ready(Tool::Ffmpeg)
    }

    fn get(self: &Arc<Self>) {
        let stop = Stop::new();
        {
            let mut state = self.state();
            if state.getting.is_some() {
                return;
            }
            state.did_not_work = false;
            state.getting = Some(stop.clone());
        }
        let shared = self.clone();
        std::thread::spawn(move || shared.get_all(&stop));
        // When the app is closed in the middle, it goes on at the next start.
        if !self.settings.is_wanted() {
            self.settings.set_wanted(true);
        }
        self.pulse();
    }

    fn get_all(&self, stop: &Stop) {
        let all = || {
            Tool::ALL.into_iter().try_for_each(|tool| {
                self.tools.install_if_missing(tool, &|progress| self.tell(progress), stop)?;
                self.pulse();
                Ok(())
            })
        };
        let problem = match catch_unwind(AssertUnwindSafe(all)) {
            Ok(Ok(())) => None,
            Ok(Err(Error::Stopped)) if stop.is_stopped() => None,
            Ok(Err(e)) => Some(e.to_string()),
            // Whatever it is, the window has to say that it has ended.
            Err(_) => Some("It broke off.".to_owned()),
        };
        if let Some(why) = &problem {
            self.settings.not_had(why);
        }
        {
            let mut state = self.state();
            state.getting = None;
            state.last = None;
            state.did_not_work = problem.is_some();
            if let Some(why) = problem {
                state.problems = (state.problems.0 + 1, why);
            }
        }
        self.pulse();
    }

    /// For whoever needs one now.
    fn supply(self: &Arc<Self>, tool: Tool, stop: &Stop) -> Result<(), Error> {
        struct Waits<'a>(&'a Shared);
        impl Drop for Waits<'_> {
            fn drop(&mut self) {
                self.0.state().waiting -= 1;
                self.0.changed.tell(|listener| listener());
            }
        }

        let before = {
            let mut state = self.state();
            state.waiting += 1;
            state.problems.0
        };
        let _waits = Waits(self);
        // Yes was said before, and this is one that has gone missing or did not work then.
        let is_getting = self.state().getting.is_some();
        if self.settings.is_wanted() && !is_getting {
            self.get();
        }
        self.changed.tell(|listener| listener());

        let shared = self.clone();
        let _on_stop = stop.on_stop(move || {
            // With the lock, so that it can't come between a look and the wait after it.
            let _state = shared.state();
            shared.news.notify_all();
        });
        loop {
            let news = self.state().news;
            if self.tools.is_ready(tool) {
                return Ok(());
            }
            let mut state = self.state();
            // When it was canceled there is no problem, and the next yes counts.
            if state.problems.0 != before {
                let why = state.problems.1.clone();
                return Err(Error::Tool { message: why.clone(), inner: Some(why) });
            }
            while state.news == news {
                stop.check()?;
                state = self.news.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    fn tell(&self, progress: ToolProgress) {
        let first = self.state().last.replace((progress, Instant::now())).is_none();
        if first {
            self.changed.tell(|listener| listener());
        }
    }

    fn pulse(&self) {
        self.state().news += 1;
        self.news.notify_all();
        self.changed.tell(|listener| listener());
    }
}
