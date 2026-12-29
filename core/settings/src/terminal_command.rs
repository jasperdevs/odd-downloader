//! Lets people type "odddownloader" in any new terminal. Setup turns it on, a portable copy leaves it off, and it is
//! gone with the app.

use crate::{Log, Settings, as_command};
use std::io;
use std::path::Path;

mod in_path;
#[cfg(windows)]
mod registry;
mod script;

pub use in_path::{InPath, PathKind, PathStore};
#[cfg(windows)]
pub use registry::RegistryPath;
pub use script::Script;
#[cfg(test)]
pub(crate) use script::is_installed_on_mac;

pub const COMMAND: &str = as_command::PROGRAM;

/// On Windows this is [`InPath`], and on Linux and macOS [`Script`]. Tests put another place into either.
pub trait TerminalCommand: Send + Sync {
    /// False for a copy that has no lasting place, such as one that runs from its source.
    fn is_possible(&self) -> bool;

    fn is_on(&self) -> bool;

    /// Fails when the system does not let it.
    fn set(&self, on: bool) -> io::Result<()>;

    /// True when a new terminal would not find it before a line is added to ~/.zprofile. Only on a Mac.
    fn needs_profile(&self) -> bool;

    /// Adds that line. Only when the person said yes to it.
    fn add_to_profile(&self) -> io::Result<()>;
}

/// The one of this copy of the app, on this system. This changes what belongs to the person: not for tests.
pub fn here() -> Box<dyn TerminalCommand> {
    #[cfg(windows)]
    return Box::new(InPath::here());
    #[cfg(not(windows))]
    return Box::new(Script::here());
}

/// After setup and after an update, unless the person turned it off.
pub fn set_unless_off(terminal: &dyn TerminalCommand, data_folder: &Path) {
    if terminal.is_possible()
        && Settings::load(data_folder).get().terminal != Some(false)
        && let Err(e) = terminal.set(true)
    {
        Log::new(data_folder).write("WARN", "terminal", "The command could not be added.", Some(&e));
    }
}
