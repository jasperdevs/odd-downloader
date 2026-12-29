//! The buttons of the window's list as words. The window does it with its own list when it is open. When it is not, the
//! command line does the same with the list on the disk.

use crate::DownloadQueue;
use crate::kept_file::or_default;
use odd_base::Moment;
use odd_base::failure_words;
use odd_base::job::{Job, JobState};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const SHOW: &str = "show";
pub const ADD: &str = "add";
pub const PAUSE: &str = "pause";
pub const RESUME: &str = "resume";
pub const REMOVE: &str = "remove";
pub const FIRST: &str = "first";
pub const CLEAR: &str = "clear";
pub const CLEAR_FAILED: &str = "clear-failed";
pub const FORGET: &str = "forget";

/// One download as the command line shows it. Its names are a promise: more may come, but none goes or changes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueueRow {
    pub number: usize,
    #[serde(deserialize_with = "or_default")]
    pub id: String,
    #[serde(deserialize_with = "or_default")]
    pub state: String,
    #[serde(deserialize_with = "or_default")]
    pub title: String,
    #[serde(deserialize_with = "or_default")]
    pub link: String,
    #[serde(deserialize_with = "or_default")]
    pub folder: String,
    /// Only while it waits for a time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<Moment>,
    /// From 0 to 1, while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_per_second: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds_left: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// What the command line wants done with the list of the window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueueRequest {
    #[serde(deserialize_with = "or_default")]
    pub what: String,
    #[serde(deserialize_with = "or_default")]
    pub names: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jobs: Option<Vec<Job>>,
}

impl QueueRequest {
    pub fn new(what: &str, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self { what: what.to_owned(), names: names.into_iter().map(Into::into).collect(), jobs: None }
    }

    pub fn add(jobs: Vec<Job>) -> Self {
        Self { what: ADD.to_owned(), names: Vec::new(), jobs: Some(jobs) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueueAnswer {
    /// The downloads it was about.
    #[serde(deserialize_with = "or_default")]
    pub rows: Vec<QueueRow>,
    /// Names that are not in the list.
    #[serde(deserialize_with = "or_default")]
    pub unknown: Vec<String>,
    /// Why nothing was done, or None.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// Does what was asked for with this list. Knows the words of this module.
pub fn answer(queue: &DownloadQueue, request: QueueRequest) -> QueueAnswer {
    let jobs = queue.jobs();
    let all = request.names.is_empty();
    // All names first: the numbers change as soon as one is gone.
    let (chosen, unknown) = find(&jobs, request.names);
    // Those it is about, out of all or out of the chosen ones.
    let those = |all: bool, wanted: &dyn Fn(&Job) -> bool| -> Vec<String> {
        let from = if all { &jobs } else { &chosen };
        from.iter().filter(|job| wanted(job)).map(|job| job.id.clone()).collect()
    };
    let ids = match &*request.what {
        SHOW => those(all, &|_| true),
        ADD => {
            let jobs = request.jobs.unwrap_or_default();
            let ids = jobs.iter().map(|job| job.id.clone()).collect();
            queue.add(jobs);
            ids
        }
        PAUSE => {
            let ids = those(all, &|job| matches!(job.state, JobState::Waiting | JobState::Running));
            queue.pause_these(&ids);
            ids
        }
        RESUME => {
            // As the window does: "Resume all" leaves alone what did not work.
            let can = |job: &Job| job.state == JobState::Paused || !all && job.state == JobState::Failed;
            let ids = those(all, &can);
            queue.resume_these(&ids);
            ids
        }
        FIRST => {
            let ids = those(false, &|job| job.state == JobState::Waiting);
            queue.move_these_to_front(&ids.iter().rev().collect::<Vec<_>>());
            ids
        }
        REMOVE => {
            let ids = those(false, &|_| true);
            let rows = rows(queue, &jobs, &ids);
            queue.remove_these(&ids);
            return QueueAnswer { rows, unknown, problem: None };
        }
        CLEAR | CLEAR_FAILED => {
            let failed = request.what == CLEAR_FAILED;
            let state = if failed { JobState::Failed } else { JobState::Done };
            let rows = rows(queue, &jobs, &those(true, &|job| job.state == state));
            queue.clear_ended(failed, None);
            return QueueAnswer { rows, unknown, problem: None };
        }
        FORGET => {
            queue.forget_done();
            return QueueAnswer { unknown, ..QueueAnswer::default() };
        }
        _ => {
            let problem = "This OddDownloader does not know that yet. Close its window, then try again.";
            return QueueAnswer { rows: Vec::new(), unknown, problem: Some(problem.to_owned()) };
        }
    };
    QueueAnswer { rows: rows(queue, &queue.jobs(), &ids), unknown, problem: None }
}

/// The jobs with these numbers or ids, each one once, and the names of none.
fn find(jobs: &[Arc<Job>], names: Vec<String>) -> (Vec<Arc<Job>>, Vec<String>) {
    let mut places = HashMap::new();
    if !names.is_empty() {
        for (at, job) in jobs.iter().enumerate() {
            places.entry(&*job.id).or_insert(at);
        }
    }
    let (mut chosen, mut unknown, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    for name in names {
        let is_number = !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit());
        let number = if is_number { name.parse::<i32>().ok() } else { None };
        let at = number.and_then(|number| usize::try_from(number).ok()?.checked_sub(1)).filter(|at| *at < jobs.len());
        match at.or_else(|| places.get(&*name).copied()) {
            None => unknown.push(name),
            Some(at) => {
                if seen.insert(at) {
                    chosen.push(jobs[at].clone());
                }
            }
        }
    }
    (chosen, unknown)
}

fn rows(queue: &DownloadQueue, now: &[Arc<Job>], ids: &[String]) -> Vec<QueueRow> {
    let ids: HashSet<&str> = ids.iter().map(|id| &**id).collect();
    let row = |(at, job): (usize, &Arc<Job>)| {
        let progress = queue.progress(&job.id);
        let progress = progress.as_ref();
        QueueRow {
            number: at + 1,
            id: job.id.clone(),
            state: match job.state {
                JobState::Failed => "problem".to_owned(),
                state => failure_words::name(state),
            },
            title: job.title.clone(),
            link: job.link.clone(),
            folder: job.folder.clone(),
            starts_at: job.start_at.filter(|_| queue.is_later(job)),
            progress: progress.and_then(|progress| progress.share),
            bytes_per_second: progress.and_then(|progress| progress.bytes_per_second),
            seconds_left: progress.and_then(|progress| progress.seconds_left),
            files: Some(job.files.clone()).filter(|files| !files.is_empty()),
            error: job.failure.map(failure_words::name),
            message: job.failure.map(failure_words::sentence),
        }
    };
    now.iter().enumerate().filter(|(_, job)| ids.contains(&*job.id)).map(row).collect()
}
