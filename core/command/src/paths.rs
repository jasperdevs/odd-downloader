//! Paths as .NET takes them apart.

use std::path::{MAIN_SEPARATOR, Path, is_separator};

/// `Path.GetFileName`.
pub fn file_name(path: &str) -> &str {
    path.rsplit(is_separator).next().unwrap_or(path)
}

/// `Path.GetExtension`: with its dot, or empty.
pub fn extension(path: &str) -> &str {
    let name = file_name(path);
    name.rfind('.').map(|at| &name[at..]).filter(|end| end.len() > 1).unwrap_or("")
}

/// `Path.GetFileNameWithoutExtension`.
pub fn stem(path: &str) -> &str {
    let name = file_name(path);
    name.rfind('.').map_or(name, |at| &name[..at])
}

/// `Path.GetDirectoryName`. None for a root.
pub fn folder_of(path: &str) -> Option<String> {
    let folder = Path::new(path).parent()?.to_string_lossy().into_owned();
    Some(if cfg!(windows) { folder.replace('/', "\\") } else { folder })
}

/// `Path.TrimEndingDirectorySeparator`. A root keeps its own.
pub fn trimmed(path: &str) -> &str {
    path.strip_suffix(is_separator).filter(|_| Path::new(path).parent().is_some()).unwrap_or(path)
}

/// Whether a file is anywhere below this folder.
pub fn is_below(file: &str, folder: &str) -> bool {
    file.strip_prefix(trimmed(folder)).is_some_and(|rest| rest.starts_with(MAIN_SEPARATOR))
}

/// `File.Exists`.
pub fn is_file(path: &str) -> bool {
    Path::new(path).metadata().is_ok_and(|about| !about.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_paths_apart() {
        assert_eq!(
            [extension("a/b.tar.gz"), extension("a."), extension("a.b/c"), extension(".x")],
            [".gz", "", "", ".x"]
        );
        assert_eq!([stem("a/b.tar.gz"), stem(".x"), stem("a")], ["b.tar", "", "a"]);
        assert_eq!([trimmed("/a/"), trimmed("/a"), trimmed("/")], ["/a", "/a", "/"]);
        assert_eq!(folder_of("/"), None);
        let (file, folder) = if cfg!(windows) { ("C:\\a\\b\\c", "C:\\a") } else { ("/a/b/c", "/a") };
        assert!(is_below(file, folder) && is_below(file, &format!("{folder}{MAIN_SEPARATOR}")));
        assert!(!is_below(&format!("{folder}b"), folder));
        assert_eq!(folder_of(file).as_deref().map(file_name), Some("b"));
        if cfg!(windows) {
            assert_eq!([trimmed("C:\\"), trimmed("C:\\a\\")], ["C:\\", "C:\\a"]);
        }
    }
}
