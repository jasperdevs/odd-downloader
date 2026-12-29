use std::ffi::{CStr, CString};
use std::io;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Its name begins with a point, which is enough here.
pub(crate) fn hide(_folder: &Path) -> io::Result<()> {
    Ok(())
}

/// How much this person can still put on the disk of a folder, or None when it is not a disk that says so.
pub(crate) fn free_bytes(folder: &Path) -> Option<u64> {
    let path = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut about = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the text ends with a zero, and the place lives through the call.
    if unsafe { libc::statvfs(path.as_ptr(), about.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: the call has filled it.
    let about = unsafe { about.assume_init() };
    #[allow(clippy::unnecessary_cast, reason = "smaller on a Mac")]
    Some((about.f_bavail as u64).saturating_mul(about.f_frsize as u64))
}

/// Here every disk is a folder, and C# does not look.
pub(crate) fn has_own_disk(_folder: &Path, _other: &Path) -> bool {
    false
}

/// The day of the clock on the wall, as 20261224.
pub(crate) fn today() -> String {
    let mut day = MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: both places live through the calls, and a `tm` of zeros is a good one.
    let day = unsafe {
        let now = libc::time(std::ptr::null_mut());
        libc::localtime_r(&now, day.as_mut_ptr());
        day.assume_init()
    };
    format!("{:04}{:02}{:02}", day.tm_year + 1900, day.tm_mon + 1, day.tm_mday)
}

/// `Environment.UserName`.
pub(crate) fn user_name() -> String {
    let mut room = vec![0; 1 << 14];
    let mut entry = MaybeUninit::<libc::passwd>::uninit();
    let mut found = std::ptr::null_mut();
    // SAFETY: every place lives through the call, and `room` has the length that it says.
    let failed =
        unsafe { libc::getpwuid_r(libc::geteuid(), entry.as_mut_ptr(), room.as_mut_ptr(), room.len(), &mut found) };
    if failed != 0 || found.is_null() {
        return String::new();
    }
    // SAFETY: it was found, so its name is a text in `room` that ends with a zero.
    unsafe { CStr::from_ptr((*found).pw_name) }.to_string_lossy().into_owned()
}
