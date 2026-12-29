use crate::{Error, Stop};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The time, and waiting. Tests put one in its place where waiting takes no time.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    /// Waits this long, or ends with [`Error::Stopped`] as soon as it is stopped.
    fn wait(&self, how_long: Duration, stop: &Stop) -> Result<(), Error> {
        if stop.wait(how_long) { Err(Error::Stopped) } else { Ok(()) }
    }
}

pub struct SystemClock;

impl Clock for SystemClock {}

/// .NET counts in steps of 100 nanoseconds.
const TICKS: i128 = 10_000_000;
const DAY: i128 = 86_400;

/// As .NET writes a `DateTimeOffset` in JSON: "2026-12-29T09:05:01.1234567+00:00", without zeros at the end.
pub(crate) fn write(time: SystemTime) -> String {
    let ticks = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => (after.as_nanos() / 100) as i128,
        Err(before) => -(before.duration().as_nanos().div_ceil(100) as i128),
    };
    let (seconds, part) = (ticks.div_euclid(TICKS), ticks.rem_euclid(TICKS));
    let (year, month, day) = date(seconds.div_euclid(DAY));
    let second = seconds.rem_euclid(DAY);
    let mut text =
        format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", second / 3600, second / 60 % 60, second % 60);
    if part > 0 {
        text += format!(".{part:07}").trim_end_matches('0');
    }
    text + "+00:00"
}

/// Reads what [`write`] wrote, and the same with another offset or "Z".
pub(crate) fn read(text: &str) -> Option<SystemTime> {
    let number = |from: usize, to: usize| -> Option<i128> {
        let digits = text.get(from..to)?;
        digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse().ok())?
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    for (at, one) in [(4, "-"), (7, "-"), (10, "T"), (13, ":"), (16, ":")] {
        if text.get(at..at + 1)? != one {
            return None;
        }
    }

    let mut rest = text.get(19..)?;
    let mut part = 0;
    if let Some(behind) = rest.strip_prefix('.') {
        let length = behind.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 {
            return None;
        }
        part = format!("{:0<7}", &behind[..length.min(7)]).parse().ok()?;
        rest = &behind[length..];
    }
    let offset = match rest.as_bytes() {
        // Without an offset .NET takes it for the time of this place. It never writes that.
        b"" | b"Z" => 0,
        [plus @ (b'+' | b'-'), h1, h2, b':', m1, m2] if [h1, h2, m1, m2].iter().all(|d| d.is_ascii_digit()) => {
            let two = |a: &u8, b: &u8| i128::from(a - b'0') * 10 + i128::from(b - b'0');
            (two(h1, h2) * 3600 + two(m1, m2) * 60) * if *plus == b'-' { -1 } else { 1 }
        }
        _ => return None,
    };
    if hour > 23 || minute > 59 || second > 59 || year < 1 || !(1..=12).contains(&month) {
        return None;
    }
    let days = days(year, month, day);
    if date(days) != (year, month, day) {
        return None;
    }
    let ticks = (days * DAY + hour * 3600 + minute * 60 + second - offset) * TICKS + part;
    let away = u64::try_from(ticks.unsigned_abs() * 100).ok().map(Duration::from_nanos)?;
    if ticks < 0 { UNIX_EPOCH.checked_sub(away) } else { UNIX_EPOCH.checked_add(away) }
}

/// Days since 1970 of a date. Years are counted from March, so that the day of a leap year is the last one.
fn days(year: i128, month: i128, day: i128) -> i128 {
    let year = if month <= 2 { year - 1 } else { year };
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + of_year - 719_468
}

fn date(days: i128) -> (i128, i128, i128) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i128::from(month <= 2), month, day)
}
