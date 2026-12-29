use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, Prefix};
use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, GetLastError};
use windows_sys::Win32::Security::Authentication::Identity::{GetUserNameExW, NameSamCompatible};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, GetDiskFreeSpaceExW, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

fn wide(text: &Path) -> Vec<u16> {
    text.as_os_str().encode_wide().chain([0]).collect()
}

/// Makes a folder one that Explorer does not show.
pub(crate) fn hide(folder: &Path) -> io::Result<()> {
    let path = wide(folder);
    // SAFETY: the text ends with a zero and lives through both calls.
    let done = unsafe {
        match GetFileAttributesW(path.as_ptr()) {
            INVALID_FILE_ATTRIBUTES => 0,
            now => SetFileAttributesW(path.as_ptr(), now | FILE_ATTRIBUTE_HIDDEN),
        }
    };
    if done == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// How much this person can still put on the disk of a folder, or None when it is not a disk that says so.
pub(crate) fn free_bytes(folder: &Path) -> Option<u64> {
    let whole = std::path::absolute(folder).ok()?;
    let Some(Component::Prefix(prefix)) = whole.components().next() else { return None };
    let Prefix::Disk(letter) = prefix.kind() else { return None };
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    let mut free = 0;
    // SAFETY: the text ends with a zero, and Windows takes null for what nobody wants to know.
    let told = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (told != 0).then_some(free)
}

/// Whether two folders are on different disks, so that a file would have to be copied from one to the other.
pub(crate) fn has_own_disk(folder: &Path, other: &Path) -> bool {
    let disk = |path: &Path| match std::path::absolute(path).ok()?.components().next()? {
        Component::Prefix(prefix) => Some(prefix.as_os_str().to_string_lossy().into_owned()),
        _ => None,
    };
    match (disk(folder), disk(other)) {
        (Some(one), Some(two)) => !odd_base::text::same(&one, &two),
        (one, two) => one != two,
    }
}

/// The day of the clock on the wall, as 20261224.
pub(crate) fn today() -> String {
    let mut now = Default::default();
    // SAFETY: the place lives through the call.
    unsafe { GetLocalTime(&mut now) };
    format!("{:04}{:02}{:02}", now.wYear, now.wMonth, now.wDay)
}

/// `Environment.UserName`.
pub(crate) fn user_name() -> String {
    let mut letters = vec![0u16; 40];
    loop {
        let mut length = letters.len() as u32;
        // SAFETY: there is room for as many letters as `length` says.
        if unsafe { GetUserNameExW(NameSamCompatible, letters.as_mut_ptr(), &mut length) } {
            let name = String::from_utf16_lossy(&letters[..length as usize]);
            // The computer or the domain is in front of it.
            return name.split_once('\\').map_or(name.clone(), |(_, name)| name.to_owned());
        }
        // SAFETY: only reads a number of this thread.
        if unsafe { GetLastError() } != ERROR_MORE_DATA || letters.len() > 100_000 {
            return String::new();
        }
        letters.resize((length as usize).max(letters.len() * 2), 0);
    }
}
