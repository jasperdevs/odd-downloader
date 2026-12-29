//! Links, names of files, what yt-dlp says, and what a person can choose. Touches no network and starts nothing.

mod address;
pub mod choices;
pub mod failure_words;
pub mod failures;
pub mod file_names;
pub mod item_numbers;
pub mod job;
pub mod json;
pub mod languages;
pub mod links;
pub mod media_info;
pub mod moment;
pub mod name_pattern;
mod named;
pub mod output;
pub mod passed_on;
pub mod sizes;
pub mod text;
pub mod times;
pub mod yt_dlp_args;

pub use moment::Moment;
pub use named::Named;

/// What is wrong with something that came from outside, as a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrong(pub String);

impl std::fmt::Display for Wrong {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        to.write_str(&self.0)
    }
}

impl std::error::Error for Wrong {}

pub(crate) fn wrong<T>(text: impl Into<String>) -> Result<T, Wrong> {
    Err(Wrong(text.into()))
}
