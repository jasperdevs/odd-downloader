use super::{PathKind, PathStore};
use std::io;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, LPARAM};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};

const NAME: &str = "Path";
const ENVIRONMENT: &str = "Environment";

/// "Path" in a key of the registry.
pub struct RegistryPath {
    root: Root,
    key: Vec<u16>,
    /// Whether the others are told, so that the next terminal has it.
    tells: bool,
}

struct Root(HKEY);
// SAFETY: a key is a number for Windows, and every thread may use it.
unsafe impl Send for Root {}
// SAFETY: as above.
unsafe impl Sync for Root {}

/// Closes itself.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: it was opened here, and nobody else has it.
        unsafe { RegCloseKey(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(code: u32) -> io::Result<()> {
    if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code as i32)) }
}

impl RegistryPath {
    /// The real one.
    pub fn of_the_person() -> Self {
        Self { root: Root(HKEY_CURRENT_USER), key: wide(ENVIRONMENT), tells: true }
    }

    /// Another key below `root`, which stays open longer than this.
    #[cfg(test)]
    pub(crate) fn below(root: HKEY, key: &str) -> Self {
        Self { root: Root(root), key: wide(key), tells: false }
    }
}

impl PathStore for RegistryPath {
    fn read(&self) -> io::Result<Option<(String, PathKind)>> {
        let mut key = null_mut();
        // SAFETY: the name ends with a zero, and both live through the call.
        let code = unsafe { RegOpenKeyExW(self.root.0, self.key.as_ptr(), 0, KEY_READ, &mut key) };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(code)?;
        let key = Key(key);
        let name = wide(NAME);
        let mut value: Vec<u16> = vec![0; 1024];
        let (kind, bytes) = loop {
            let (mut kind, mut bytes) = (0, (value.len() * 2) as u32);
            // SAFETY: Windows writes at most `bytes` into `value`, which is that long.
            let code = unsafe {
                RegQueryValueExW(key.0, name.as_ptr(), null(), &mut kind, value.as_mut_ptr().cast(), &mut bytes)
            };
            match code {
                ERROR_FILE_NOT_FOUND => return Ok(None),
                // Somebody can make it longer in between, so it is asked again.
                ERROR_MORE_DATA => value.resize(bytes as usize / 2 + 1024, 0),
                code => {
                    check(code)?;
                    break (kind, bytes);
                }
            }
        };
        let kind = match kind {
            REG_SZ => PathKind::Plain,
            REG_EXPAND_SZ => PathKind::Expands,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "PATH is no text")),
        };
        value.truncate(bytes as usize / 2);
        value.pop_if(|last| *last == 0);
        // Better no command than a PATH with a letter that has changed.
        let path = String::from_utf16(&value).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        Ok(Some((path, kind)))
    }

    fn write(&self, path: &str, kind: PathKind) -> io::Result<()> {
        let mut key = null_mut();
        // SAFETY: the name ends with a zero, and all of it lives through the call.
        check(unsafe {
            RegCreateKeyExW(
                self.root.0,
                self.key.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                null(),
                &mut key,
                null_mut(),
            )
        })?;
        let key = Key(key);
        let (name, value) = (wide(NAME), wide(path));
        let kind = if kind == PathKind::Plain { REG_SZ } else { REG_EXPAND_SZ };
        // SAFETY: the length is that of `value` in bytes, with its zero.
        check(unsafe {
            RegSetValueExW(key.0, name.as_ptr(), 0, kind, value.as_ptr().cast(), (value.len() * 2) as u32)
        })?;
        if self.tells {
            // Explorer reads it again, so that the next terminal has it.
            let what = wide(ENVIRONMENT);
            // SAFETY: the text lives through the call, which waits for the others.
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    0,
                    what.as_ptr() as LPARAM,
                    SMTO_ABORTIFHUNG,
                    2000,
                    null_mut(),
                );
            }
        }
        Ok(())
    }
}
