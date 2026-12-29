use crate::{Log, Preferences, Preset, file_text};
use odd_base::Wrong;
use odd_tools::safe_file;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

type Call = Arc<dyn Fn() + Send + Sync>;

/// The settings of the app, for all threads. Saved as soon as something changes.
///
/// The file is read once. A window that is open is therefore asked to change something, and does not look at the file:
/// it would write over what somebody else has put there.
pub struct Settings {
    path: PathBuf,
    log: Log,
    is_new_here: bool,
    /// Also held while the file is written, so that the last change is the one that stays.
    now: Mutex<Preferences>,
    listeners: Mutex<(u64, Vec<(u64, Call)>)>,
}

/// For [`Settings::forget`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listener(u64);

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Somebody else can have the file for a moment. Starting with the usual settings would lose those of the person.
fn read_when_free(path: &Path) -> io::Result<String> {
    let mut tries = 0;
    loop {
        match file_text::read(path) {
            Err(e) if tries < 40 && e.kind() != io::ErrorKind::InvalidData => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(25));
            }
            read => return read,
        }
    }
}

impl Settings {
    /// Never fails: a file that can't be read is kept as "settings.json.broken", and the settings start again.
    pub fn load(data_folder: &Path) -> Self {
        let path = data_folder.join("settings.json");
        let log = Log::new(data_folder);
        let is_new_here = !path.is_file();
        let mut now = Preferences { welcomed: !is_new_here, ..Default::default() };
        if !is_new_here {
            let read = read_when_free(&path).map_err(Box::<dyn std::error::Error>::from);
            match read.and_then(|text| Ok(Preferences::from_json(&text)?)) {
                Ok(read) => now = read,
                Err(e) => {
                    log.write("WARN", "settings", "The settings could not be read. They start again.", Some(&*e));
                    _ = fs::copy(&path, data_folder.join("settings.json.broken"));
                }
            }
        }
        Self { path, log, is_new_here, now: Mutex::new(now), listeners: Mutex::default() }
    }

    /// True until the first change is saved and the app starts again.
    pub fn is_new_here(&self) -> bool {
        self.is_new_here
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// All of them as they are now.
    pub fn get(&self) -> Preferences {
        lock(&self.now).clone()
    }

    /// Changes something, saves it, and tells everybody who listens. `change` must not ask these settings for anything.
    pub fn change(&self, change: impl FnOnce(&mut Preferences)) {
        let mut now = lock(&self.now);
        change(&mut now);
        now.put_right();
        self.save_and_tell(now);
    }

    fn save_and_tell(&self, now: MutexGuard<Preferences>) {
        let saved = now.write().map_err(Into::into).and_then(|text| safe_file::write_text(&self.path, &text));
        drop(now);
        if let Err(e) = saved {
            self.log.write("ERROR", "settings", "The settings could not be saved.", Some(&e));
        }
        let all: Vec<Call> = lock(&self.listeners).1.iter().map(|(_, call)| call.clone()).collect();
        all.iter().for_each(|call| call());
    }

    /// Calls `listener` after every change, on the thread that made it. It may read and change the settings.
    pub fn on_changed(&self, listener: impl Fn() + Send + Sync + 'static) -> Listener {
        let mut all = lock(&self.listeners);
        all.0 += 1;
        let number = all.0;
        all.1.push((number, Arc::new(listener)));
        Listener(number)
    }

    pub fn forget(&self, listener: Listener) {
        lock(&self.listeners).1.retain(|(number, _)| *number != listener.0);
    }

    /// All settings as one JSON, letter for letter what is in the file.
    pub fn to_json(&self) -> String {
        lock(&self.now).to_json()
    }

    /// Changes what this object has, and leaves the rest. `null` takes a choice away. Saves and tells as
    /// [`change`](Self::change) does. When something in it can't be read, nothing changes.
    pub fn change_json(&self, text: &str) -> Result<(), Wrong> {
        let mut now = lock(&self.now);
        now.take_json(text)?;
        self.save_and_tell(now);
        Ok(())
    }

    /// Keeps the choices of now under this name. One that has it already is replaced.
    pub fn save_preset(&self, name: &str) {
        self.change(|s| s.save_preset(name));
    }

    pub fn find_preset(&self, name: &str) -> Option<Preset> {
        lock(&self.now).find_preset(name).cloned()
    }
}
