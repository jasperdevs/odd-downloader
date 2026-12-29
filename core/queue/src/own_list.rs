use crate::DownloadQueue;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The folder of one running command line, which no other one touches while it runs. The first gets "1", one that is
/// started next to it "2". What was half done when one was ended by force goes when its folder is used again.
/// `CommandLineRun` in C#.
pub struct OwnList {
    folder: PathBuf,
    /// The system lets go of it when the program ends, however it ends.
    _lock: File,
}

impl OwnList {
    /// Takes the first folder that is free.
    pub fn start(data_folder: &Path) -> io::Result<Self> {
        let mut number = 1;
        loop {
            let folder = root(data_folder).join(number.to_string());
            fs::create_dir_all(&folder)?;
            match lock_file(&folder.join("running")) {
                Ok(lock) => return Ok(Self { folder, _lock: lock }),
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied || number >= 100 => return Err(e),
                Err(_) => number += 1,
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The folders of all that ever ran.
    pub fn all(data_folder: &Path) -> Vec<PathBuf> {
        let entries = fs::read_dir(root(data_folder)).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).filter(|path| path.is_dir()).collect()
    }

    /// Forgets which files the command line has downloaded before. The files stay.
    pub fn forget_all(data_folder: &Path) -> io::Result<()> {
        Self::all(data_folder).iter().try_for_each(|folder| DownloadQueue::forget_done_in(folder))
    }
}

fn root(data_folder: &Path) -> PathBuf {
    data_folder.join("command-line")
}

/// As .NET opens a file that it shares with nobody.
#[cfg(windows)]
fn lock_file(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(path)
}

#[cfg(unix)]
fn lock_file(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
    match file.try_lock() {
        Err(fs::TryLockError::WouldBlock) => Err(io::ErrorKind::WouldBlock.into()),
        // A disk that knows no locks is used without one, as in .NET.
        _ => Ok(file),
    }
}
