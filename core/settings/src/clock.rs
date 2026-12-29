//! Times of the day, for downloads that start later.

use crate::local_time;
use odd_base::Moment;
use std::sync::LazyLock;

const MINUTE: i64 = 60 * 10_000_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// The next time that a clock shows this, today or tomorrow, or None when it is no time. "23:30", "7", "7:05 pm".
pub fn next(text: &str) -> Option<Moment> {
    next_after(text, Moment::now())
}

pub fn next_after(text: &str, now: Moment) -> Option<Moment> {
    let minutes = read(text)?;
    let now = local_time::here(now);
    let wall = now.ticks() + i64::from(now.offset()) * MINUTE;
    let next = wall - wall % DAY + minutes * MINUTE;
    local_time::at_wall(if next > wall { next } else { next + DAY })
}

/// Minutes since midnight.
fn read(text: &str) -> Option<i64> {
    let typed = odd_base::text::lower(text.trim()).replace('.', ":");
    let half = ["am", "pm"].into_iter().find(|half| typed.ends_with(half));
    let typed = typed[..typed.len() - half.map_or(0, str::len)].trim();
    let (hour, minute) = match typed.split_once(':') {
        Some((hour, minute)) => (hour, Some(minute)),
        // "2130" and "930", as many people write it.
        None if matches!(typed.len(), 3 | 4) && typed.bytes().all(|b| b.is_ascii_digit()) => {
            let (hour, minute) = typed.split_at(typed.len() - 2);
            (hour, Some(minute))
        }
        None => (typed, None),
    };
    let mut hour = number(hour)?;
    let minute = match minute {
        Some(minute) if minute.len() == 2 => number(minute)?,
        Some(_) => return None,
        None => 0,
    };
    if let Some(half) = half {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if half == "pm" { 12 } else { 0 };
    }
    (hour <= 23 && minute <= 59).then_some(hour * 60 + minute)
}

/// Only digits. .NET lets zeros at the end of a text through.
pub(crate) fn number(text: &str) -> Option<i64> {
    let text = text.trim_end_matches('\0');
    let number: i32 = if text.bytes().all(|b| b.is_ascii_digit()) { text.parse().ok()? } else { return None };
    Some(number.into())
}

/// A time to begin with, as it is written here, and in a way that [`next`] can read.
pub fn late() -> &'static str {
    static LATE: LazyLock<String> = LazyLock::new(|| {
        let usual = write(23, 0);
        if next(&usual).is_some() { usual } else { "23:00".to_owned() }
    });
    &LATE
}

/// "23:30", or "11:30 PM" where people write it like that.
pub fn say(at: Moment) -> String {
    let here = local_time::here(at);
    let minutes = (here.ticks() + i64::from(here.offset()) * MINUTE) % DAY / MINUTE;
    write((minutes / 60) as u16, (minutes % 60) as u16)
}

/// As the person has set it up in Windows.
#[cfg(windows)]
fn write(hour: u16, minute: u16) -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::Globalization::{GetLocaleInfoEx, GetTimeFormatEx, LOCALE_SSHORTTIME};
    let time = SYSTEMTIME { wYear: 2026, wMonth: 1, wDay: 1, wHour: hour, wMinute: minute, ..Default::default() };
    let (mut pattern, mut text) = ([0_u16; 128], [0_u16; 128]);
    // SAFETY: the texts live through the calls, with their lengths beside them. Null means the person's own settings.
    let length = unsafe {
        let null = std::ptr::null();
        if GetLocaleInfoEx(null, LOCALE_SSHORTTIME, pattern.as_mut_ptr(), pattern.len() as i32) == 0 {
            0
        } else {
            GetTimeFormatEx(null, 0, &time, pattern.as_ptr(), text.as_mut_ptr(), text.len() as i32)
        }
    };
    match usize::try_from(length) {
        // The last one is the zero at the end.
        Ok(length @ 2..) => String::from_utf16_lossy(&text[..length - 1]),
        _ => format!("{hour:02}:{minute:02}"),
    }
}

/// .NET asks a library of 30 MB. Here it is only whether the country counts to 12 or to 24.
#[cfg(unix)]
fn write(hour: u16, minute: u16) -> String {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let language = set("LC_ALL").or_else(|| set("LC_MESSAGES")).or_else(|| set("LANG")).unwrap_or_default();
    write_in(&language, hour, minute)
}

#[cfg(any(unix, test))]
pub(crate) fn write_in(language: &str, hour: u16, minute: u16) -> String {
    const TO_12: [&str; 14] = ["US", "CA", "AU", "NZ", "PH", "IN", "PK", "BD", "EG", "SA", "MY", "CO", "MX", "ZA"];
    // These speak French, Spanish or Afrikaans there, and count to 24.
    let to_24 = ["fr_CA", "es_MX", "af_ZA"].iter().any(|one| language.starts_with(one));
    let country = language.split(['.', '@']).next().and_then(|name| name.split(['_', '-']).nth(1)).unwrap_or("");
    if !to_24 && TO_12.contains(&country) {
        format!("{}:{minute:02} {}", (hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" })
    } else {
        format!("{hour:02}:{minute:02}")
    }
}
