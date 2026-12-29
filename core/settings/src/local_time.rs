//! What the clock on the wall shows. The system knows when it is changed.

use odd_base::Moment;

const MINUTE: i64 = 60 * 10_000_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// The same moment on the clock of this place.
pub fn here(moment: Moment) -> Moment {
    moment.at_offset(offset(moment.ticks())).unwrap_or(moment)
}

/// The moment at which the clock of this place shows these ticks since the year 1. In spring an hour is never shown and
/// in autumn one is shown twice: .NET counts both as winter time.
pub fn at_wall(ticks: i64) -> Option<Moment> {
    let ticks_at = |offset: i16| ticks - i64::from(offset) * MINUTE;
    let (one, other) = (offset(ticks - DAY), offset(ticks + DAY));
    let (early, late) = (one.min(other), one.max(other));
    let is_late = offset(ticks_at(late)) == late && offset(ticks_at(early)) != early;
    let offset = if is_late { late } else { early };
    Moment::new(ticks_at(offset), offset)
}

/// Minutes ahead of UTC.
#[cfg(windows)]
fn offset(ticks: i64) -> i16 {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{
        FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
    };
    /// Windows counts from 1601.
    const TO_1601: i64 = 504_911_232_000_000_000;
    /// After 400 years the calendar begins again, with the same days of the week.
    const AGAIN: i64 = 146_097 * DAY;
    // One day away from the start, so that the time of this place is after it too.
    let mut utc = ticks - TO_1601;
    while utc < DAY {
        utc += AGAIN;
    }
    let utc = utc as u64;
    let time = FILETIME { dwLowDateTime: utc as u32, dwHighDateTime: (utc >> 32) as u32 };
    let (mut day, mut local, mut back) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
    // SAFETY: all of them live through the calls. Null means the time zone of the person.
    let good = unsafe {
        FileTimeToSystemTime(&time, &mut day) != 0
            && SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &day, &mut local) != 0
            && SystemTimeToFileTime(&local, &mut back) != 0
    };
    if !good {
        return 0;
    }
    let local = i64::from(back.dwHighDateTime) << 32 | i64::from(back.dwLowDateTime);
    // Windows leaves out what is less than a millisecond.
    let ahead = local - (utc as i64 - utc as i64 % 10_000);
    i16::try_from(ahead / MINUTE).unwrap_or(0)
}

#[cfg(unix)]
fn offset(ticks: i64) -> i16 {
    const TO_1970: i64 = 62_135_596_800;
    let seconds = (ticks.div_euclid(10_000_000) - TO_1970) as libc::time_t;
    // SAFETY: `tm` is plain numbers and a pointer, for which zeros are fine.
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both live through the call.
    let good = unsafe { !libc::localtime_r(&seconds, &mut local).is_null() };
    if good { i16::try_from(local.tm_gmtoff / 60).unwrap_or(0) } else { 0 }
}
