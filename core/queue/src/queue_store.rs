use crate::kept_file::{KeptFile, or_default};
use odd_base::job::Job;
use odd_base::json;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::Arc;

const MOST_DONE: usize = 20000;

/// A file that was downloaded before, and what is in it.
#[derive(Clone, Serialize, Deserialize)]
struct DoneFile {
    #[serde(default, deserialize_with = "or_default")]
    key: String,
    #[serde(default, deserialize_with = "or_default")]
    path: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Read {
    #[serde(deserialize_with = "or_default")]
    jobs: Vec<Job>,
    #[serde(deserialize_with = "or_default")]
    done: Vec<DoneFile>,
}

#[derive(Serialize)]
struct Written<'a> {
    jobs: Vec<&'a Job>,
    done: Vec<&'a DoneFile>,
}

/// What was downloaded before, in the order it came.
#[derive(Default)]
pub(crate) struct Done {
    files: Vec<Arc<DoneFile>>,
    places: HashMap<String, usize>,
}

/// The same at one moment. Cheap to make.
#[derive(Default)]
pub(crate) struct DoneNow(Vec<Arc<DoneFile>>);

impl Done {
    fn new(all: Vec<DoneFile>) -> Self {
        let mut done = Self::default();
        for one in all {
            done.set(one.key, one.path);
        }
        done
    }

    pub fn find(&self, key: &str) -> Option<&str> {
        self.places.get(key).map(|at| &*self.files[*at].path)
    }

    /// One that is known keeps its place.
    pub fn set(&mut self, key: String, path: String) {
        match self.places.get(&key) {
            Some(at) => self.files[*at] = Arc::new(DoneFile { key, path }),
            None => {
                self.places.insert(key.clone(), self.files.len());
                self.files.push(Arc::new(DoneFile { key, path }));
            }
        }
    }

    /// Takes over what is not known here yet.
    pub fn learn(&mut self, other: &Self) {
        for one in &other.files {
            if !self.places.contains_key(&one.key) {
                self.places.insert(one.key.clone(), self.files.len());
                self.files.push(one.clone());
            }
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn now(&self) -> DoneNow {
        DoneNow(self.files[self.files.len().saturating_sub(MOST_DONE)..].to_vec())
    }
}

/// Remembers the queue over a restart, and which files are already there.
pub(crate) struct QueueStore(KeptFile);

impl QueueStore {
    pub fn new(data_folder: &Path) -> Self {
        Self(KeptFile::new(data_folder.join("queue.json")))
    }

    pub fn load(&mut self) -> (Vec<Arc<Job>>, Done) {
        // "null" is a list that is empty.
        let read: Read = self.0.load::<Option<Object>>().flatten().map(|read| read.0).unwrap_or_default();
        (read.jobs.into_iter().map(Arc::new).collect(), Done::new(read.done))
    }

    pub fn save(&mut self, jobs: &[Arc<Job>], done: &DoneNow) -> io::Result<()> {
        let all = Written { jobs: jobs.iter().map(|j| &**j).collect(), done: done.0.iter().map(|d| &**d).collect() };
        self.0.save(&json::to_string(&all)?)
    }
}

#[derive(Deserialize)]
struct Object(#[serde(deserialize_with = "crate::kept_file::object")] Read);
