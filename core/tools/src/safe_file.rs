//! Files that are written and moved so that nothing is lost.

use crate::{Error, Stop};
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use unicode_segmentation::UnicodeSegmentation;

/// Writes next to the file and then takes its place, so that a crash leaves the old one whole.
pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", &random()[..8]));
    let temporary = PathBuf::from(temporary);
    let written = write_and_replace(&temporary, path, text);
    if written.is_err() {
        _ = fs::remove_file(&temporary);
    }
    written
}

fn write_and_replace(temporary: &Path, path: &Path, text: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    for turn in 1.. {
        match fs::rename(temporary, path) {
            Err(_) if turn < 5 => std::thread::sleep(Duration::from_millis(30 * turn)),
            end => return end,
        }
    }
    Ok(())
}

/// Moves a finished file to its place without ever replacing one that is there: "Name.mp4" becomes "Name (2).mp4".
/// To another disk it is copied under a temporary name first. Returns where it went.
pub fn move_into_place(from: &Path, folder: &Path, name: &str, extension: &str, stop: &Stop) -> Result<PathBuf, Error> {
    fs::create_dir_all(folder)?;
    let mut copy = None;
    if !same_disk(from, folder) {
        copy = Some(Copy::make(from, folder, stop)?);
    }
    let mut number = 1;
    while number < 10_000 {
        let path = folder.join(if number == 1 { name.to_owned() } else { with_number(name, number) } + extension);
        if is_taken(&path) {
            number += 1;
            continue;
        }
        match move_new(copy.as_ref().map_or(from, |c| &c.0), &path) {
            Ok(()) => {
                if copy.is_some() {
                    _ = fs::remove_file(from);
                }
                return Ok(path);
            }
            // Two folders of one disk can still be apart, for a system that mounts parts of it.
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices && copy.is_none() => {
                copy = Some(Copy::make(from, folder, stop)?);
            }
            // Somebody else took the name in this very moment.
            Err(e) if e.kind() != io::ErrorKind::PermissionDenied && is_taken(&path) => number += 1,
            Err(e) => return Err(e.into()),
        }
    }
    Err(io::Error::other(format!("No free name for {name}")).into())
}

/// Also by a link that leads nowhere.
fn is_taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// A copy under a temporary name, which goes away unless it was moved.
struct Copy(PathBuf);

impl Copy {
    fn make(from: &Path, folder: &Path, stop: &Stop) -> Result<Self, Error> {
        let mut input = File::open(from)?;
        let path = folder.join(format!(".{}.part", &random()[..12]));
        let mut output = OpenOptions::new().write(true).create_new(true).open(&path)?;
        let copy = Self(path);
        let mut buffer = vec![0; 1 << 20];
        loop {
            let read = input.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            stop.check()?;
            output.write_all(&buffer[..read])?;
        }
        output.sync_all()?;
        Ok(copy)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// 16 letters nobody else has.
pub(crate) fn random() -> String {
    format!("{:016x}", std::hash::RandomState::new().build_hasher().finish())
}

/// As `FileNames.WithNumber`: "Name (2)", and a name that is too long is cut between whole characters.
fn with_number(name: &str, number: u32) -> String {
    const LONGEST_BYTES: usize = 180;
    let ending = format!(" ({number})");
    let most = LONGEST_BYTES + 8 - ending.len();
    if name.len() <= most {
        return name.trim_end().to_owned() + &ending;
    }
    let mut end = 0;
    for letter in name.graphemes(true) {
        if end + letter.len() > most - 3 {
            break;
        }
        end += letter.len();
    }
    format!("{}…{ending}", name[..end].trim_end())
}

#[cfg(windows)]
fn same_disk(file: &Path, folder: &Path) -> bool {
    let disk = |path: &Path| match std::path::absolute(path).ok()?.components().next()? {
        std::path::Component::Prefix(prefix) => Some(prefix.as_os_str().to_ascii_lowercase()),
        _ => None,
    };
    disk(file) == disk(folder)
}

#[cfg(unix)]
fn same_disk(file: &Path, folder: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let disk = |path: &Path| fs::metadata(path).map(|m| m.dev()).ok();
    disk(file).is_some_and(|d| Some(d) == disk(folder))
}

/// Moves a file, and fails when the name is taken. `fs::rename` would replace what is there.
#[cfg(windows)]
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_COPY_ALLOWED, MoveFileExW};
    let wide = |path: &Path| -> io::Result<Vec<u16>> {
        let mut letters: Vec<u16> = std::path::absolute(path)?.as_os_str().encode_wide().collect();
        let start = |text: &str| text.encode_utf16().collect::<Vec<_>>();
        // Windows takes long paths only in this form.
        if letters.len() >= 248 && !letters.starts_with(&start(r"\\?\")) {
            letters = if letters.starts_with(&start(r"\\")) {
                [start(r"\\?\UNC\"), letters[2..].to_vec()].concat()
            } else {
                [start(r"\\?\"), letters].concat()
            };
        }
        letters.push(0);
        Ok(letters)
    };
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: both texts end with a zero and live through the call.
    let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_COPY_ALLOWED) };
    if moved == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

#[cfg(unix)]
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Ok(()) => fs::remove_file(from),
        Err(e) if matches!(e.kind(), io::ErrorKind::AlreadyExists | io::ErrorKind::CrossesDevices) => Err(e),
        // Some disks, like exFAT, know no second name for a file.
        Err(_) if !is_taken(to) => fs::rename(from, to),
        Err(e) => Err(e),
    }
}
