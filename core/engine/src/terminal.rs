//! "odddownloader" in every terminal. The window says where, because its tests have another place for it.

use crate::data::{put_text, read_maybe};
use odd_border::{Answer, Ask, Call, Result};
use odd_settings::terminal_command::{self, Script, TerminalCommand};

fn read(ask: &mut Ask) -> Result<Box<dyn TerminalCommand>> {
    if ask.yes()? {
        let program = read_maybe(ask, |ask| ask.text().map(str::to_owned))?;
        return Ok(Box::new(Script { program, folder: ask.path()?, profile: ask.path()? }));
    }
    let (folder, key) = (ask.path()?, ask.text()?);
    #[cfg(windows)]
    return Ok(windows::in_path(folder, key));
    #[cfg(not(windows))]
    {
        _ = (folder, key);
        Err(odd_border::Trouble::new(odd_border::Kind::Other, "only Windows has a PATH in its registry"))
    }
}

/// Whether it can be, whether it is, and whether a line is missing before a terminal finds it.
pub fn terminal_state(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let terminal = read(ask)?;
    Ok(Answer::new().yes(terminal.is_possible()).yes(terminal.is_on()).yes(terminal.needs_profile()))
}

pub fn terminal_set(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let terminal = read(ask)?;
    terminal.set(ask.yes()?)?;
    Ok(Answer::new())
}

pub fn terminal_add_to_profile(ask: &mut Ask, _: &Call) -> Result<Answer> {
    read(ask)?.add_to_profile()?;
    Ok(Answer::new())
}

pub fn terminal_set_unless_off(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let terminal = read(ask)?;
    terminal_command::set_unless_off(&*terminal, &ask.path()?);
    Ok(Answer::new())
}

/// Program, folder and profile of the script for this copy of the app.
pub fn terminal_here(_: &mut Ask, _: &Call) -> Result<Answer> {
    #[cfg(not(windows))]
    let here = {
        // On a Mac the window finds itself, and the command is a program of its own beside it, which answers sooner. An
        // AppImage is one file, so there it has to go through the app.
        let mut here = Script::here();
        let me = std::env::current_exe().unwrap_or_default();
        let command = me.with_file_name("command").join("odddownloader");
        if here.program.as_deref().is_some_and(|program| me.as_os_str() == program) && command.is_file() {
            here.program = Some(command.to_string_lossy().into_owned());
        }
        here
    };
    #[cfg(windows)]
    let here = {
        // Only the tests of the other systems' window get here.
        let home = std::env::home_dir().unwrap_or_default();
        Script { program: None, folder: home.join(".local").join("bin"), profile: home.join(".zprofile") }
    };
    Ok(put_text(Answer::new(), here.program.as_deref()).path(here.folder).path(here.profile))
}

#[cfg(windows)]
mod windows {
    use odd_settings::terminal_command::{InPath, PathKind, PathStore, RegistryPath, TerminalCommand};
    use std::io;
    use std::path::PathBuf;
    use windows_registry::{CURRENT_USER, Type, Value};

    const NAME: &str = "Path";

    pub fn in_path(folder: PathBuf, key: &str) -> Box<dyn TerminalCommand> {
        if key == "Environment" {
            Box::new(InPath::new(folder, RegistryPath::of_the_person()))
        } else {
            Box::new(InPath::new(folder, OtherKey(key.to_owned())))
        }
    }

    /// The PATH in another key of the person, so that a test leaves the real one alone.
    struct OtherKey(String);

    impl PathStore for OtherKey {
        fn read(&self) -> io::Result<Option<(String, PathKind)>> {
            let Ok(value) = CURRENT_USER.open(&self.0).and_then(|key| key.get_value(NAME)) else { return Ok(None) };
            let kind = if value.ty() == Type::ExpandString { PathKind::Expands } else { PathKind::Plain };
            Ok(String::try_from(value).ok().map(|path| (path, kind)))
        }

        fn write(&self, path: &str, kind: PathKind) -> io::Result<()> {
            let mut value = Value::from(path);
            if kind == PathKind::Expands {
                value.set_ty(Type::ExpandString);
            }
            CURRENT_USER.create(&self.0).and_then(|key| key.set_value(NAME, &value)).map_err(io::Error::other)
        }
    }
}
