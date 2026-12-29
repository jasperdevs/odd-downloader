use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Set by Ctrl+C. All clones are the same one. To pass it on to another signal, give that to [`Stop::on_stop`].
#[derive(Clone, Default)]
pub struct Stop(Arc<Inner>);

#[derive(Default)]
struct Inner {
    stopped: AtomicBool,
    then: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    changed: Condvar,
}

/// The work ended because of a [`Stop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped;

impl std::fmt::Display for Stopped {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("The operation was canceled.")
    }
}

impl std::error::Error for Stopped {}

impl Stop {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stop(&self) {
        let then = {
            let mut then = lock(&self.0.then);
            self.0.stopped.store(true, Ordering::SeqCst);
            std::mem::take(&mut *then)
        };
        self.0.changed.notify_all();
        for work in then {
            work();
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.0.stopped.load(Ordering::SeqCst)
    }

    /// For `?` between two steps of work.
    pub fn check(&self) -> Result<(), Stopped> {
        if self.is_stopped() { Err(Stopped) } else { Ok(()) }
    }

    /// Runs this once when it stops, on the thread that stops it, or right now when it has stopped already.
    pub fn on_stop(&self, work: impl FnOnce() + Send + 'static) {
        let mut then = lock(&self.0.then);
        if self.is_stopped() {
            drop(then);
            work();
        } else {
            then.push(Box::new(work));
        }
    }

    /// Sleeps, but not longer than until it stops.
    pub fn wait(&self, time: Duration) -> Result<(), Stopped> {
        let then = lock(&self.0.then);
        drop(self.0.changed.wait_timeout_while(then, time, |_| !self.is_stopped()));
        self.check()
    }
}

/// A thread that ended in a panic leaves nothing half-done in what this crate locks.
pub fn lock<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}
