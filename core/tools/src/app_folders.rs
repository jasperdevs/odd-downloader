//! Where OddDownloader keeps its own things. ODDDOWNLOADER_DATA moves all of it, for tests and portable use.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub fn data() -> &'static Path {
    static DATA: OnceLock<PathBuf> = OnceLock::new();
    DATA.get_or_init(|| find_data(std::env::var_os("ODDDOWNLOADER_DATA").map(PathBuf::from)))
}

pub fn tools() -> PathBuf {
    data().join("tools")
}

/// The folder that was chosen in the app, or the Downloads folder.
pub fn chosen() -> PathBuf {
    chosen_in(data()).unwrap_or_else(downloads)
}

/// The Downloads folder of the system, wherever the person has put it.
pub fn downloads() -> PathBuf {
    let home = home();
    system_downloads(&home).unwrap_or_else(|| home.join("Downloads"))
}

pub(crate) fn find_data(moved: Option<PathBuf>) -> PathBuf {
    if let Some(moved) = moved.filter(|m| !m.to_string_lossy().trim().is_empty()) {
        return full(&moved);
    }
    // On Windows not the folder the app is installed to (LocalAppData\OddDownloader): that one is emptied with the app.
    if cfg!(windows) {
        local_data().join("OddDownloaderData")
    } else if cfg!(target_vendor = "apple") {
        home().join("Library").join("Application Support").join("OddDownloader")
    } else {
        local_data().join("OddDownloader")
    }
}

pub(crate) fn chosen_in(data: &Path) -> Option<PathBuf> {
    let text = std::fs::read(data.join("settings.json")).ok()?;
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
    let settings: serde_json::Value = serde_json::from_slice(text).ok()?;
    let folder = PathBuf::from(settings.get("folder")?.as_str()?);
    folder.is_absolute().then_some(folder)
}

/// The whole path, without "." and "..", as `Path.GetFullPath` gives it. Links are not followed.
pub(crate) fn full(path: &Path) -> PathBuf {
    use std::path::Component;
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut clean = PathBuf::new();
    for part in whole.components() {
        match part {
            Component::ParentDir => _ = clean.pop(),
            Component::CurDir => {}
            part => clean.push(part),
        }
    }
    clean
}

/// .NET gives an empty path for a folder that isn't there.
fn when_there(folder: Option<PathBuf>) -> PathBuf {
    folder.filter(|f| f.exists()).unwrap_or_default()
}

#[cfg(windows)]
fn home() -> PathBuf {
    when_there(known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Profile))
}

#[cfg(windows)]
fn local_data() -> PathBuf {
    when_there(known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_LocalAppData))
}

#[cfg(windows)]
fn system_downloads(_home: &Path) -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Downloads).filter(|f| f.is_dir())
}

#[cfg(windows)]
fn known_folder(which: &windows_sys::core::GUID) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
    let mut text = std::ptr::null_mut();
    // SAFETY: both pointers are to places that live through the call.
    let answer = unsafe { SHGetKnownFolderPath(which, 0, std::ptr::null_mut(), &mut text) };
    let mut path = None;
    if answer == 0 && !text.is_null() {
        // SAFETY: Windows gave a text that ends with a zero.
        let letters = unsafe { std::slice::from_raw_parts(text, (0..).take_while(|&i| *text.add(i) != 0).count()) };
        path = Some(PathBuf::from(std::ffi::OsString::from_wide(letters)));
    }
    // SAFETY: the text is from that call, and nobody reads it any more. Null is allowed.
    unsafe { CoTaskMemFree(text.cast()) };
    path
}

#[cfg(unix)]
fn home() -> PathBuf {
    when_there(std::env::home_dir())
}

#[cfg(unix)]
fn local_data() -> PathBuf {
    let set = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    when_there(Some(set.unwrap_or_else(|| home().join(".local").join("share"))))
}

#[cfg(unix)]
fn system_downloads(home: &Path) -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let config = std::env::var_os("XDG_CONFIG_HOME").filter(|set| !set.is_empty());
    let config = config.map_or_else(|| home.join(".config"), PathBuf::from);
    let text = std::fs::read(config.join("user-dirs.dirs")).ok()?;
    named_downloads(&String::from_utf8_lossy(&text), &home.to_string_lossy())
}

/// What `user-dirs.dirs` of Linux says. The home folder itself means that there is none.
#[cfg(any(unix, test))]
pub(crate) fn named_downloads(text: &str, home: &str) -> Option<PathBuf> {
    let value = text.lines().find_map(|line| line.strip_prefix("XDG_DOWNLOAD_DIR="))?;
    let path = value.trim_matches('"').replace("$HOME", home);
    (path.len() > 1 && path.trim_end_matches('/') != home).then(|| PathBuf::from(path))
}
