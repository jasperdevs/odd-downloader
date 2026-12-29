//! A small text file for finding out what went wrong. No links and no titles are written to it.

use odd_base::{Moment, Wrong};
use odd_tools::app_folders;
use std::error::Error;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const MOST_BYTES: u64 = 512 * 1024;
const LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// The one of a data folder. Everybody in this program waits for each other, whichever it is.
#[derive(Debug, Clone)]
pub struct Log {
    file: PathBuf,
}

impl Log {
    pub fn new(data_folder: &Path) -> Self {
        Self { file: data_folder.join("log.txt") }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// `level` is "INFO", "WARN" or "ERROR". Never put a link, a title, or a path into `message`.
    #[track_caller]
    pub fn write(&self, level: &str, context: &str, message: &str, error: Option<&(dyn Error + 'static)>) {
        static GATE: Mutex<()> = Mutex::new(());
        let what = error.map(describe).unwrap_or_default();
        let time = Moment::now().to_string();
        let line = format!("{} {}Z {level} {context}: {message}{what}{LINE}", &time[..10], &time[11..19]);
        let _alone = GATE.lock().unwrap_or_else(PoisonError::into_inner);
        // A log that can't be written is no reason to stop.
        _ = self.append(&line);
    }

    fn append(&self, line: &str) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        if fs::metadata(&self.file).is_ok_and(|file| file.is_file() && file.len() > MOST_BYTES) {
            let mut old = self.file.as_os_str().to_owned();
            old.push(".old");
            fs::rename(&self.file, old)?;
        }
        OpenOptions::new().append(true).create(true).open(&self.file)?.write_all(line.as_bytes())
    }
}

/// Into the log of the app.
#[track_caller]
pub fn write(level: &str, context: &str, message: &str, error: Option<&(dyn Error + 'static)>) {
    Log::new(app_folders::data()).write(level, context, message, error);
}

/// What kind of problem and where in the program. Not its message, which can hold a path with a title and a name.
#[track_caller]
pub fn describe(error: &(dyn Error + 'static)) -> String {
    let mut text = String::new();
    let mut next = Some(error);
    while let Some(error) = next {
        text += LINE;
        text += &kind(error);
        next = error.source();
    }
    let place = Location::caller();
    // The folders of whoever built it say nothing.
    let file = place.file().rsplit(['/', '\\']).next().unwrap_or("");
    _ = write!(text, "{LINE}   at {file}:{}", place.line());
    text
}

fn kind(error: &(dyn Error + 'static)) -> String {
    if let Some(error) = error.downcast_ref::<io::Error>() {
        let number = error.raw_os_error().map(|number| {
            // The number that .NET shows for the same problem.
            let number = number as u32;
            format!(" 0x{:08X}", if cfg!(windows) && number < 0x1_0000 { 0x8007_0000 | number } else { number })
        });
        return format!("io::Error {:?}{}", error.kind(), number.unwrap_or_default());
    }
    if let Some(error) = error.downcast_ref::<odd_tools::Error>() {
        return format!(
            "tools::Error {}",
            match error {
                odd_tools::Error::Stopped => "Stopped",
                odd_tools::Error::Web(_) => "Web",
                odd_tools::Error::Tool { .. } => "Tool",
                odd_tools::Error::Start(_) => "Start",
                odd_tools::Error::Io(_) => "Io",
            }
        );
    }
    if let Some(error) = error.downcast_ref::<serde_json::Error>() {
        return format!("serde_json::Error {:?}", error.classify());
    }
    if error.is::<Wrong>() { "base::Wrong".to_owned() } else { "Error".to_owned() }
}
