use crate::Error;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Duration;

/// Tells work that it should end. Copies are the same signal. Once stopped it stays so.
#[derive(Clone, Default)]
pub struct Stop(Arc<Inner>);

#[derive(Default)]
struct Inner {
    stopped: AtomicBool,
    waiting: Mutex<Waiting>,
    told: Condvar,
    parent: OnceLock<OnStop>,
}

#[derive(Default)]
struct Waiting {
    last: u64,
    all: Vec<(u64, Box<dyn FnOnce() + Send>)>,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Stop {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops it, and runs what waits for that before it returns. The second time nothing happens.
    pub fn stop(&self) {
        let all = {
            let mut waiting = self.0.lock();
            if self.0.stopped.swap(true, Ordering::AcqRel) {
                return;
            }
            std::mem::take(&mut waiting.all)
        };
        self.0.told.notify_all();
        for (_, run) in all {
            run();
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.0.stopped.load(Ordering::Acquire)
    }

    /// For the places between two steps: `stop.check()?`.
    pub fn check(&self) -> Result<(), Error> {
        if self.is_stopped() { Err(Error::Stopped) } else { Ok(()) }
    }

    /// Waits until it is stopped, but not longer than this. Returns whether it is stopped.
    pub fn wait(&self, longest: Duration) -> bool {
        let waiting = self.0.lock();
        drop(self.0.told.wait_timeout_while(waiting, longest, |_| !self.is_stopped()));
        self.is_stopped()
    }

    /// Runs this in the moment it is stopped, on the thread that stops it, or right now when it already is.
    /// When the answer is dropped before that, it never runs.
    #[must_use = "it only runs while the answer is kept"]
    pub fn on_stop(&self, run: impl FnOnce() + Send + 'static) -> OnStop {
        let mut waiting = self.0.lock();
        if self.is_stopped() {
            drop(waiting);
            run();
            return OnStop { of: Weak::new(), number: 0 };
        }
        waiting.last += 1;
        let number = waiting.last;
        waiting.all.push((number, Box::new(run)));
        OnStop { of: Arc::downgrade(&self.0), number }
    }

    /// One that is stopped together with this one, and can also be stopped alone.
    pub fn child(&self) -> Self {
        let child = Self::new();
        let weak = Arc::downgrade(&child.0);
        let from_parent = self.on_stop(move || {
            if let Some(inner) = weak.upgrade() {
                Self(inner).stop();
            }
        });
        _ = child.0.parent.set(from_parent);
        child
    }

    /// A child that also stops by itself after this time, as long as the answer is kept.
    pub fn within(&self, longest: Duration) -> Limited {
        let limited = Limited { stop: self.child(), over: Self::new() };
        let (stop, over) = (limited.stop.clone(), limited.over.clone());
        std::thread::spawn(move || {
            if !over.wait(longest) {
                stop.stop();
            }
        });
        limited
    }
}

impl std::fmt::Debug for Stop {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.debug_tuple("Stop").field(&self.is_stopped()).finish()
    }
}

/// What waits for a stop. Dropping it takes it back.
pub struct OnStop {
    of: Weak<Inner>,
    number: u64,
}

impl Drop for OnStop {
    fn drop(&mut self) {
        let Some(of) = self.of.upgrade() else { return };
        let mut waiting = of.lock();
        let mine = waiting.all.iter().position(|(number, _)| *number == self.number).map(|at| waiting.all.remove(at));
        // What it holds may itself have something to take back here.
        drop(waiting);
        drop(mine);
    }
}

/// A [`Stop`] with an end. See [`Stop::within`].
pub struct Limited {
    stop: Stop,
    over: Stop,
}

impl Deref for Limited {
    type Target = Stop;
    fn deref(&self) -> &Stop {
        &self.stop
    }
}

impl Drop for Limited {
    fn drop(&mut self) {
        self.over.stop();
    }
}
