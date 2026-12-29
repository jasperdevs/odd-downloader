//! Names of files, and what is said when one doesn't work. Both as .NET does it, because people and scripts know it so.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, MAIN_SEPARATOR, Path, Prefix, is_separator};

use crate::text;

/// The whole path, without `.` and `..`.
pub fn full_path(path: &str) -> io::Result<String> {
    if path.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "The path is empty. (Parameter 'path')"));
    }
    if cfg!(windows) {
        return Ok(std::path::absolute(path)?.to_string_lossy().into_owned());
    }
    let mut parts: Vec<&str> = Vec::new();
    let here =
        if path.starts_with('/') { String::new() } else { std::env::current_dir()?.to_string_lossy().into_owned() };
    for part in here.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => _ = parts.pop(),
            _ => parts.push(part),
        }
    }
    let end = if path.ends_with('/') && !parts.is_empty() { "/" } else { "" };
    Ok(format!("/{}{end}", parts.join("/")))
}

/// Gives an error about a file the words that .NET has for it, with the path in them. It keeps its kind.
pub fn trouble(error: io::Error, path: &str) -> io::Error {
    let code = error.raw_os_error();
    let name = if path.is_empty() { String::new() } else { format!(" '{path}'") };
    let windows = |number: i32| cfg!(windows) && code == Some(number);
    let is_part = if cfg!(windows) { code == Some(3) } else { !Path::new(path).parent().is_none_or(Path::is_dir) };
    let words = match error.kind() {
        _ if code.is_none() => return error,
        io::ErrorKind::NotFound if (windows(2) || windows(3) || cfg!(unix)) && is_part => {
            format!("Could not find a part of the path{name}.")
        }
        io::ErrorKind::NotFound if (windows(2) || cfg!(unix)) && path.is_empty() => {
            "Unable to find the specified file.".to_owned()
        }
        io::ErrorKind::NotFound if windows(2) || cfg!(unix) => format!("Could not find file{name}."),
        io::ErrorKind::PermissionDenied if windows(5) || cfg!(unix) => format!("Access to the path{name} is denied."),
        io::ErrorKind::AlreadyExists if !path.is_empty() && windows(183) => {
            format!("Cannot create{name} because a file or directory with the same name already exists.")
        }
        io::ErrorKind::AlreadyExists if !path.is_empty() => format!("The file{name} already exists."),
        _ if windows(32) || (cfg!(unix) && error.kind() == io::ErrorKind::WouldBlock) => {
            format!("The process cannot access the file{name} because it is being used by another process.")
        }
        _ if windows(206) && !path.is_empty() => {
            format!("The path{name} is too long, or a component of the specified path is too long.")
        }
        _ if path.is_empty() => words(&error),
        _ => format!("{} :{name}.", words(&error)),
    };
    io::Error::new(error.kind(), words)
}

/// What an error says, without the number of the system behind it.
pub fn words(error: &io::Error) -> String {
    let mut words = error.to_string();
    if let Some(code) = error.raw_os_error() {
        words.truncate(words.trim_end_matches(&format!(" (os error {code})")).len());
    }
    words
}

/// The lines of a text, whatever they end with. It is UTF-8, or what the first bytes say, as Windows PowerShell writes it.
pub fn read_lines(mut from: impl Read) -> io::Result<Vec<String>> {
    let mut bytes = Vec::new();
    from.read_to_end(&mut bytes)?;
    Ok(text::lines(&text::decode(&bytes)).map(str::to_owned).collect())
}

/// Opens a file to read it, unless somebody is writing into it.
pub fn open(path: &str) -> io::Result<File> {
    if path.is_empty() {
        let words = "The value cannot be an empty string. (Parameter 'path')";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, words));
    }
    let path = full_path(path)?;
    open_shared(&path).map_err(|error| trouble(error, &path))
}

#[cfg(windows)]
fn open_shared(path: &str) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new().read(true).share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ).open(path)
}

#[cfg(unix)]
fn open_shared(path: &str) -> io::Result<File> {
    let file = File::open(path)?;
    if file.metadata()?.is_dir() {
        return Err(io::Error::from_raw_os_error(libc::EACCES));
    }
    match file.try_lock_shared() {
        Err(fs::TryLockError::WouldBlock) => Err(io::Error::from_raw_os_error(libc::EWOULDBLOCK)),
        _ => Ok(file),
    }
}

/// A new file for what isn't whole yet.
pub(crate) fn create(path: &str) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 1);
    options.open(path).map_err(|error| trouble(error, path))
}

/// Gives it its name. What had it before is gone.
#[cfg(windows)]
pub(crate) fn rename(from: &str, to: &str) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_COPY_ALLOWED, MOVEFILE_REPLACE_EXISTING, MoveFileExW};
    // Not fs::rename: that one also replaces a file that another program has open.
    let wide = |path: &str| -> Vec<u16> { path.encode_utf16().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both end with a zero and outlive the call.
    let done = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_COPY_ALLOWED | MOVEFILE_REPLACE_EXISTING) };
    if done == 0 { Err(trouble(io::Error::last_os_error(), "")) } else { Ok(()) }
}

#[cfg(unix)]
pub(crate) fn rename(from: &str, to: &str) -> io::Result<()> {
    fs::rename(from, to).map_err(|error| trouble(error, to))
}

/// Whether there is a file, a folder, or a link of this name.
pub fn exists(path: &str) -> bool {
    !path.is_empty()
        && fs::symlink_metadata(path).is_ok()
        && (!path.ends_with(is_separator) || Path::new(path).is_dir())
}

/// Finds what `*` and `?` stand for, because the terminals of Windows leave that to the program.
pub fn matches(pattern: &str) -> io::Result<Vec<String>> {
    // The parts of a path one after the other, so that */*.txt works too.
    let (root, rest) = pattern.split_at(root_length(pattern));
    let mut at = vec![if cfg!(windows) { root.replace('/', "\\") } else { root.to_owned() }];
    for part in rest.split(is_separator) {
        let mut next = Vec::new();
        for folder in &at {
            if !part.contains(['*', '?']) {
                next.push(combine(folder, part));
                continue;
            }
            let place = if folder.is_empty() { "." } else { folder };
            if !Path::new(place).is_dir() {
                continue;
            }
            let mut names = Vec::new();
            let full = |error| trouble(error, &full_path(place).unwrap_or_default());
            for entry in fs::read_dir(place).map_err(full)? {
                let name = entry.map_err(full)?.file_name().to_string_lossy().into_owned();
                if (part.starts_with('.') || !name.starts_with('.')) && fits(part, &name) {
                    names.push(name);
                }
            }
            names.sort_by_cached_key(|name| text::upper(name));
            next.extend(names.iter().map(|name| combine(folder, name)));
        }
        at = next;
    }
    at.retain(|path| exists(path));
    Ok(at)
}

/// `Path.GetPathRoot`: `C:\`, `C:`, `\`, or `\\server\share`.
fn root_length(path: &str) -> usize {
    match Path::new(path).components().next() {
        Some(Component::Prefix(prefix)) => {
            let length = prefix.as_os_str().len();
            let is_share = matches!(prefix.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..));
            length + usize::from(!is_share && path[length..].starts_with(is_separator))
        }
        Some(Component::RootDir) => 1,
        _ => 0,
    }
}

/// `Path.Combine`.
fn combine(folder: &str, name: &str) -> String {
    if name.is_empty() || folder.is_empty() || root_length(name) > 0 {
        return if name.is_empty() { folder } else { name }.to_owned();
    }
    // As in .NET, where "C:" and "a" become "C:\a", although "C:a" is meant.
    if folder.ends_with(is_separator) { format!("{folder}{name}") } else { format!("{folder}{MAIN_SEPARATOR}{name}") }
}

/// `*` is anything, and `?` is one letter. A `\` before one of them takes it as it is, which only matters where it is
/// no separator.
fn fits(pattern: &str, name: &str) -> bool {
    let units = |text: &str| if cfg!(target_os = "linux") { text.encode_utf16().collect() } else { text::upper(text) };
    let (pattern, name): (Vec<u16>, Vec<u16>) = (units(pattern), units(name));
    const ANY: u16 = b'*' as u16;
    const ONE: u16 = b'?' as u16;
    const AS_IT_IS: u16 = b'\\' as u16;
    let (mut p, mut n) = (0, 0);
    // Where to go on when it doesn't fit: the last star takes one letter more.
    let mut back: Option<(usize, usize)> = None;
    loop {
        let step = match pattern.get(p) {
            Some(&ANY) => {
                back = Some((p + 1, n));
                p += 1;
                continue;
            }
            Some(&ONE) if n < name.len() => Some(1),
            Some(&AS_IT_IS) if p + 1 < pattern.len() && pattern.get(p + 1) == name.get(n) => Some(2),
            Some(&AS_IT_IS) if p + 1 < pattern.len() => None,
            Some(letter) if name.get(n) == Some(letter) => Some(1),
            None if n == name.len() => return true,
            _ => None,
        };
        match (step, back) {
            (Some(step), _) => (p, n) = (p + step, n + 1),
            (None, Some((after, taken))) if taken < name.len() => {
                back = Some((after, taken + 1));
                (p, n) = (after, taken + 1);
            }
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_and_question_marks() {
        for (pattern, name) in [
            ("*", "a"),
            ("*.txt", "a.b.txt"),
            ("a*b*c", "aXbbYc"),
            ("?", "a"),
            ("??", "🙂"),
            ("*a", "aba"),
            ("**", "x"),
        ] {
            assert!(fits(pattern, name), "{pattern} {name}");
        }
        for (pattern, name) in
            [("*.txt", "a.txt2"), ("?", ""), ("?", "ab"), ("a*b*c", "acb"), ("?", "🙂"), ("*a", "ab")]
        {
            assert!(!fits(pattern, name), "{pattern} {name}");
        }
        assert_eq!(fits("Ä.TXT", "ä.txt"), !cfg!(target_os = "linux"));
        assert!(fits("a\\*", "a*") && !fits("a\\*", "ab"));
    }

    #[test]
    fn whole_paths() {
        let full = |path: &str| full_path(path).unwrap();
        if cfg!(windows) {
            assert_eq!(full("C:/x/../y"), "C:\\y");
            assert_eq!(full("C:\\a\\\\b\\"), "C:\\a\\b\\");
            assert_eq!([root_length("C:\\a"), root_length("C:a"), root_length("/a"), root_length("a")], [3, 2, 1, 0]);
            assert_eq!([root_length("\\\\s\\h\\a"), root_length("\\\\?\\C:\\a")], [5, 7]);
        } else {
            assert_eq!(full("/x/.././y//z/"), "/y/z/");
            assert_eq!(full("/../.."), "/");
            assert!(full("a").ends_with("/a"));
        }
        assert!(full_path("").is_err());
    }
}
