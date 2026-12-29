//! Looking up, downloading, the list, what is followed, and the way between the command line and the window.

mod answers;
pub mod converter;
mod download_queue;
mod error;
mod fetcher;
mod following;
mod helpers;
mod kept_file;
mod listeners;
mod open_links;
mod own_list;
mod paths;
pub mod queue_control;
mod queue_store;
mod system;
mod turn;
mod window_line;

#[cfg(test)]
mod tests;

pub use download_queue::DownloadQueue;
pub use error::FetchError;
pub use fetcher::Fetcher;
pub use following::{Followed, Following};
pub use helpers::{Helpers, Wanted};
pub use open_links::{OpenLink, OpenLinks};
pub use own_list::OwnList;
pub use queue_control::{QueueAnswer, QueueRequest, QueueRow};
pub use window_line::{OpenWindow, WindowLine};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A panic somewhere else is no reason to lose the list.
fn lock<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 12 letters nobody else has.
fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    format!("{:016x}", std::hash::RandomState::new().build_hasher().finish())[..12].to_owned()
}
