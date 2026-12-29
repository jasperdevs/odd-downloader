use crate::lock;
use odd_tools::{Error, Stop};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Lets one at a time do something. The others wait, or stop waiting.
#[derive(Default)]
pub(crate) struct Turn {
    taken: Mutex<bool>,
    free: Condvar,
}

pub(crate) struct Taken<'a>(&'a Turn);

impl Turn {
    pub fn take(&self, stop: &Stop) -> Result<Taken<'_>, Error> {
        let mut taken = lock(&self.taken);
        loop {
            stop.check()?;
            if !*taken {
                *taken = true;
                return Ok(Taken(self));
            }
            let waited = self.free.wait_timeout(taken, Duration::from_millis(50));
            taken = waited.unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        *lock(&self.0.taken) = false;
        self.0.free.notify_one();
    }
}
