//! Paths as .NET takes them apart. Rust thinks that ".part" has no extension.

use std::path::{Path, PathBuf};

fn is_separator(letter: char) -> bool {
    letter == '/' || cfg!(windows) && letter == '\\'
}

pub(crate) fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `Path.GetFileName`.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(is_separator).next().unwrap_or(path)
}

/// `Path.GetExtension`: with its dot, or empty.
pub(crate) fn extension(path: &str) -> &str {
    let name = file_name(path);
    name.rfind('.').map(|at| &name[at..]).filter(|end| end.len() > 1).unwrap_or("")
}

/// `Path.GetFileNameWithoutExtension`.
pub(crate) fn stem(path: &str) -> &str {
    let name = file_name(path);
    name.rfind('.').map_or(name, |at| &name[..at])
}

/// `Path.GetDirectoryName`, or empty. On Windows it writes every separator the same way.
pub(crate) fn folder_of(path: &str) -> String {
    let folder = text(Path::new(path).parent().unwrap_or(Path::new("")));
    if cfg!(windows) { folder.replace('/', "\\") } else { folder }
}

/// `File.Exists`.
pub(crate) fn is_file(path: &str) -> bool {
    Path::new(path).metadata().is_ok_and(|about| !about.is_dir())
}

/// The files in a folder, as `Directory.GetFiles`.
pub(crate) fn files_in(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if !path.is_dir() {
            all.push(path);
        }
    }
    Ok(all)
}

/// Whether a name ends like this. On Windows case does not matter.
pub(crate) fn has_end(name: &str, end: &str) -> bool {
    if cfg!(windows) { odd_base::text::ends_with(name, end) } else { name.ends_with(end) }
}
