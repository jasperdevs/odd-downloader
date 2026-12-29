//! Makes the command work in every new terminal, without admin rights, and takes it out again. For when the app is
//! installed, updated, and removed, never in a copy somebody only tries out.

use std::io;

use crate::text;

/// The person's own path of Windows. Tests have one of their own.
pub trait Store {
    /// As it stands there, with its %variables%. Otherwise they would be gone after writing it back.
    fn read(&mut self) -> io::Result<String>;
    fn write(&mut self, path: &str) -> io::Result<()>;
}

/// `name` is the command, such as oddzip, and `program` the whole path of the program. On Windows its folder goes on the
/// path, so nothing else may be in it. Elsewhere it gets a link in ~/.local/bin.
///
/// False when the shell doesn't look in ~/.local/bin yet. Then the app says how to change that.
pub fn add(name: &str, program: &str) -> io::Result<bool> {
    #[cfg(windows)]
    return add_to(&mut Registry, name, program);
    #[cfg(unix)]
    return add_link(&home()?, name, program);
}

pub fn remove(name: &str, program: &str) -> io::Result<()> {
    #[cfg(windows)]
    return remove_from(&mut Registry, name, program);
    #[cfg(unix)]
    return remove_link(&home()?, name, program);
}

/// Puts the folder of the program on the path in this store.
pub fn add_to(store: &mut dyn Store, _name: &str, program: &str) -> io::Result<bool> {
    change(store, |path| with(path, &folder_of(program)))?;
    Ok(true)
}

pub fn remove_from(store: &mut dyn Store, _name: &str, program: &str) -> io::Result<()> {
    change(store, |path| without(path, &folder_of(program)))
}

fn change(store: &mut dyn Store, change: impl Fn(&str) -> String) -> io::Result<()> {
    let before = store.read()?;
    let after = change(&before);
    if after == before { Ok(()) } else { store.write(&after) }
}

fn folder_of(program: &str) -> String {
    let program = program.replace('/', "\\");
    let end = program.rfind('\\').unwrap_or(0);
    // "C:\" is a folder, and "C:" is not the same.
    program[..if program[..end].ends_with(':') { end + 1 } else { end }].to_owned()
}

fn with(path: &str, folder: &str) -> String {
    if path.split(';').any(|part| same(part, folder)) {
        path.to_owned()
    } else if path.is_empty() || path.ends_with(';') {
        format!("{path}{folder}")
    } else {
        format!("{path};{folder}")
    }
}

fn without(path: &str, folder: &str) -> String {
    path.split(';').filter(|part| !same(part, folder)).collect::<Vec<_>>().join(";")
}

fn same(a: &str, b: &str) -> bool {
    text::same(a.trim_matches('"').trim_end_matches('\\'), b.trim_end_matches('\\'))
}

#[cfg(windows)]
use registry::Registry;

#[cfg(windows)]
mod registry {
    use std::io;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegQueryValueExW, RegSetValueExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use windows_sys::w;

    /// `Path` of `HKEY_CURRENT_USER\Environment`.
    pub struct Registry;

    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: it is open, and closed only here.
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn check(code: u32) -> io::Result<()> {
        if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code.cast_signed())) }
    }

    fn open() -> io::Result<Key> {
        let mut key: HKEY = null_mut();
        let access = KEY_READ | KEY_WRITE;
        // SAFETY: the names end with a zero, what may be missing is null, and `key` outlives the call.
        check(unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, w!("Environment"), 0, null(), 0, access, null(), &mut key, null_mut())
        })?;
        Ok(Key(key))
    }

    impl Key {
        /// The text and its kind. None when it isn't there.
        fn path(&self) -> io::Result<Option<(u32, String)>> {
            let mut units: Vec<u16> = Vec::new();
            loop {
                let (mut kind, mut size) = (0, u32::try_from(units.len() * 2).unwrap_or(u32::MAX));
                let to = if units.is_empty() { null_mut() } else { units.as_mut_ptr().cast() };
                // SAFETY: `size` is how many bytes there are at `to`, and null asks for the size only.
                let code = unsafe { RegQueryValueExW(self.0, w!("Path"), null(), &mut kind, to, &mut size) };
                if code == ERROR_FILE_NOT_FOUND {
                    return Ok(None);
                }
                let count = (size as usize).div_ceil(2);
                // 234: it has grown since it was asked for its size.
                if code != 234 {
                    check(code)?;
                    if count <= units.len() {
                        units.truncate(count);
                        units.pop_if(|last| *last == 0);
                        let is_text = kind == REG_SZ || kind == REG_EXPAND_SZ;
                        return Ok(Some((
                            kind,
                            if is_text { String::from_utf16_lossy(&units) } else { String::new() },
                        )));
                    }
                }
                units = vec![0; count.max(units.len() + 1)];
            }
        }
    }

    impl super::Store for Registry {
        fn read(&mut self) -> io::Result<String> {
            Ok(open()?.path()?.map(|(_, path)| path).unwrap_or_default())
        }

        fn write(&mut self, path: &str) -> io::Result<()> {
            let key = open()?;
            let kind = key.path()?.filter(|(_, before)| !before.is_empty()).map_or(REG_EXPAND_SZ, |(kind, _)| kind);
            let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let size = u32::try_from(units.len() * 2).map_err(io::Error::other)?;
            // SAFETY: `size` is how many bytes there are.
            check(unsafe { RegSetValueExW(key.0, w!("Path"), 0, kind, units.as_ptr().cast(), size) })?;
            // Tells Explorer, so that the next terminal it opens knows. Waits a second at most for programs that hang.
            let name = w!("Environment") as isize;
            // SAFETY: the name ends with a zero and is always there.
            unsafe {
                SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, name, SMTO_ABORTIFHUNG, 1000, null_mut())
            };
            Ok(())
        }
    }
}

#[cfg(unix)]
pub use links::{add_link, remove_link};

#[cfg(unix)]
use links::home;

#[cfg(unix)]
mod links {
    use std::path::{Path, PathBuf};
    use std::{fs, io};

    use crate::files::trouble;

    pub fn home() -> io::Result<PathBuf> {
        std::env::home_dir().ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn link_of(home: &Path, name: &str) -> PathBuf {
        home.join(".local/bin").join(name)
    }

    /// The same as [`super::add`] in this home.
    pub fn add_link(home: &Path, name: &str, program: &str) -> io::Result<bool> {
        let link = link_of(home, name);
        let shown = link.display().to_string();
        let folder = home.join(".local/bin");
        fs::create_dir_all(&folder)?;
        match fs::symlink_metadata(&link) {
            Ok(about) if about.is_symlink() => fs::remove_file(&link).map_err(|error| trouble(error, &shown))?,
            Ok(_) => return Err(io::Error::other(format!("{shown} is something else already."))),
            Err(_) => {}
        }
        std::os::unix::fs::symlink(program, &link).map_err(|error| trouble(error, &shown))?;
        Ok(std::env::var("PATH").unwrap_or_default().split(':').any(|part| Path::new(part) == folder))
    }

    pub fn remove_link(home: &Path, name: &str, program: &str) -> io::Result<()> {
        let link = link_of(home, name);
        if fs::read_link(&link).is_ok_and(|to| to == Path::new(program)) { fs::remove_file(link) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Made(String, usize);

    impl Store for Made {
        fn read(&mut self) -> io::Result<String> {
            Ok(self.0.clone())
        }
        fn write(&mut self, path: &str) -> io::Result<()> {
            (self.0, self.1) = (path.to_owned(), self.1 + 1);
            Ok(())
        }
    }

    #[test]
    fn the_path_keeps_what_was_there() {
        let before = r"%USERPROFILE%\bin;C:\Tools\;";
        let after = with(before, r"C:\Apps\OddZip\cli");
        assert_eq!(format!(r"{before}C:\Apps\OddZip\cli"), after);
        assert_eq!(after, with(&after, r"c:\apps\oddzip\cli\"));
        assert_eq!(before.trim_end_matches(';'), without(&after, r"C:\Apps\OddZip\cli").trim_end_matches(';'));
        assert_eq!(r"C:\a", with("", r"C:\a"));
    }

    /// The twin of C# changes the real path on GitHub's machines. Here it is a made-up one, everywhere.
    #[test]
    fn a_new_terminal_finds_the_command() {
        let mut store = Made(r"C:\Tools".into(), 0);
        for _ in 0..2 {
            assert!(add_to(&mut store, "oddsample", r"C:\Apps/Odd\oddsample.exe").unwrap());
        }
        assert_eq!((store.0.as_str(), store.1), (r"C:\Tools;C:\Apps\Odd", 1));
        for _ in 0..2 {
            remove_from(&mut store, "oddsample", r"C:\Apps\Odd\oddsample.exe").unwrap();
        }
        assert_eq!((store.0.as_str(), store.1), (r"C:\Tools", 2));
        assert_eq!(folder_of(r"C:\a.exe"), r"C:\");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_home_of_somebody() {
        let home = std::env::temp_dir().join(format!("odd-commands-home-{}", std::process::id()));
        assert!(!add_link(&home, "odd", "/bin/ls").unwrap() && !add_link(&home, "odd", "/bin/cat").unwrap());
        remove_link(&home, "odd", "/bin/ls").unwrap();
        assert!(home.join(".local/bin/odd").exists());
        remove_link(&home, "odd", "/bin/cat").unwrap();
        std::fs::write(home.join(".local/bin/odd"), "").unwrap();
        assert!(add_link(&home, "odd", "/bin/cat").is_err());
        std::fs::remove_dir_all(home).unwrap();
    }
}
