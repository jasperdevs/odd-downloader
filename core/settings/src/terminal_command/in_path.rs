use super::{COMMAND, TerminalCommand};
use odd_base::text::same;
use std::io;
use std::path::PathBuf;

/// On Windows its folder is added to the person's own PATH, not to that of the whole PC.
pub struct InPath {
    folder: PathBuf,
    path: Box<dyn PathStore>,
}

/// How Windows keeps a PATH: with "%USERPROFILE%" in it, or without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Plain,
    Expands,
}

/// Where a PATH is kept.
pub trait PathStore: Send + Sync {
    /// As it was written, with "%USERPROFILE%" and not what that means. None when there is none.
    fn read(&self) -> io::Result<Option<(String, PathKind)>>;
    fn write(&self, path: &str, kind: PathKind) -> io::Result<()>;
}

impl InPath {
    pub fn new(folder: impl Into<PathBuf>, path: impl PathStore + 'static) -> Self {
        Self { folder: folder.into(), path: Box::new(path) }
    }

    /// The folder is one of its own in the one of the app, because Windows takes "odddownloader.exe" and
    /// "OddDownloader.exe" for the same file. It stays the same after every update.
    #[cfg(windows)]
    pub fn here() -> Self {
        let here = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from)).unwrap_or_default();
        // The command itself is in there. For the window it is one below.
        let folder = if here.file_name().is_some_and(|name| name == "command") { here } else { here.join("command") };
        Self::new(folder, super::RegistryPath::of_the_person())
    }

    fn is_ours(&self, entry: &str) -> bool {
        let entry = entry.trim().trim_matches('"');
        same(entry.strip_suffix(['\\', '/']).unwrap_or(entry), &self.folder.to_string_lossy())
    }
}

impl TerminalCommand for InPath {
    fn is_possible(&self) -> bool {
        self.folder.join(format!("{COMMAND}.exe")).is_file()
    }

    fn is_on(&self) -> bool {
        self.path.read().ok().flatten().is_some_and(|(path, _)| path.split(';').any(|entry| self.is_ours(entry)))
    }

    fn set(&self, on: bool) -> io::Result<()> {
        let (before, kind) = self.path.read()?.unwrap_or((String::new(), PathKind::Expands));
        let folder = self.folder.to_string_lossy();
        let mut parts: Vec<&str> =
            before.split(';').filter(|entry| !entry.is_empty() && !self.is_ours(entry)).collect();
        if on {
            parts.push(&folder);
        }
        let after = parts.join(";");
        if after == before { Ok(()) } else { self.path.write(&after, kind) }
    }

    fn needs_profile(&self) -> bool {
        false
    }

    fn add_to_profile(&self) -> io::Result<()> {
        Ok(())
    }
}
