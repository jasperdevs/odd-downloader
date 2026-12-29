use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, PoisonError, RwLock};

/// Those who want to hear of something. Never call them while a lock is held: they may ask for something here.
pub(crate) struct Listeners<F: ?Sized>(RwLock<Vec<Arc<F>>>);

impl<F: ?Sized> Default for Listeners<F> {
    fn default() -> Self {
        Self(RwLock::default())
    }
}

impl<F: ?Sized> Listeners<F> {
    pub fn add(&self, listener: Arc<F>) {
        self.0.write().unwrap_or_else(PoisonError::into_inner).push(listener);
    }

    pub fn tell(&self, call: impl Fn(&F)) {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner).clone();
        for listener in all {
            // The mistake of a listener must not stop a download.
            _ = catch_unwind(AssertUnwindSafe(|| call(&listener)));
        }
    }
}
