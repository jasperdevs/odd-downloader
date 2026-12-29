use crate::kept_file::{KeptFile, or_default};
use crate::lock;
use odd_base::choices::DownloadChoice;
use odd_base::failures::Failure;
use odd_base::{Moment, json};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

/// A link that was given and is not in the list of downloads yet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenLink {
    #[serde(deserialize_with = "or_default")]
    pub link: String,
    /// Downloaded as soon as it is known, with these choices. None when the person decides first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<DownloadChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<Moment>,
    #[serde(default)]
    pub whole_list: bool,
    /// One of many that came together.
    #[serde(default)]
    pub together: bool,
    /// It is still in the box for many links, and nobody has pressed Download.
    #[serde(default)]
    pub draft: bool,
    /// What went wrong with it, or None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<Failure>,
}

/// Keeps the links that are still being looked at, so that none is lost when the window closes or the computer goes off.
pub struct OpenLinks(Mutex<Kept>);

struct Kept {
    file: KeptFile,
    written: Option<String>,
}

impl OpenLinks {
    pub fn new(data_folder: &Path) -> Self {
        Self(Mutex::new(Kept { file: KeptFile::new(data_folder.join("links.json")), written: None }))
    }

    pub fn load(&self) -> Vec<OpenLink> {
        let all: Option<Option<Vec<Option<OpenLink>>>> = lock(&self.0).file.load();
        all.flatten().into_iter().flatten().flatten().filter(|link| !link.link.trim().is_empty()).collect()
    }

    pub fn save(&self, links: &[OpenLink]) {
        let Ok(text) = json::to_string(links) else { return };
        let mut kept = lock(&self.0);
        let is_new = match &kept.written {
            Some(written) => *written != text,
            None => text != "[]" || kept.file.exists(),
        };
        // When it does not work, the next change writes it again.
        if is_new && kept.file.save(&text).is_ok() {
            kept.written = Some(text);
        }
    }
}
