use crate::lock;
use odd_base::text;
use odd_tools::Clock;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// What yt-dlp said about the links of the last minutes, word for word, so that a download does not have to ask the site
/// the same thing again. Only in memory, never when a sign-in was used, and not for long: the addresses in it run out.
pub(crate) struct Answers {
    clock: Arc<dyn Clock>,
    all: Mutex<Vec<Answer>>,
}

struct Answer {
    link: String,
    json: Arc<str>,
    letters: usize,
    at: SystemTime,
}

pub(crate) const LONGEST: Duration = Duration::from_secs(5 * 60);
const MOST_LETTERS: usize = 8_000_000;

impl Answers {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock, all: Mutex::default() }
    }

    pub fn keep(&self, link: &str, json: &str) {
        let letters = text::length(json);
        let mut all = lock(&self.all);
        self.clean(&mut all, Some(link));
        if letters > MOST_LETTERS {
            return;
        }
        all.push(Answer { link: link.to_owned(), json: json.into(), letters, at: self.clock.now() });
        let mut sum: usize = all.iter().map(|answer| answer.letters).sum();
        while sum > MOST_LETTERS {
            sum -= all.remove(0).letters;
        }
    }

    pub fn find(&self, link: &str) -> Option<Arc<str>> {
        let mut all = lock(&self.all);
        self.clean(&mut all, None);
        all.iter().find(|answer| answer.link == link).map(|answer| answer.json.clone())
    }

    pub fn forget(&self, link: &str) {
        self.clean(&mut lock(&self.all), Some(link));
    }

    fn clean(&self, all: &mut Vec<Answer>, link: Option<&str>) {
        let now = self.clock.now();
        // One from a time that is still to come is wrong.
        let is_fresh = |at| now.duration_since(at).is_ok_and(|since| since <= LONGEST);
        all.retain(|answer| Some(&*answer.link) != link && is_fresh(answer.at));
    }
}
