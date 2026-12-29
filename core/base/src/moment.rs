//! A moment in time, as `DateTimeOffset` is.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::Ordering;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TICKS: i64 = 10_000_000;
const DAY: i64 = 86_400;
/// Seconds from the year 1 to 1970.
const TO_1970: i64 = 62_135_596_800;
/// Seconds from the year 1 to the year 10000.
const END: i64 = 315_537_897_600;

/// Counts in steps of 100 ns, as .NET does, so that a time in a file stays exactly what it was. Two are equal when they
/// are the same moment, wherever their clocks stand.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    /// Since the start of the year 1 in UTC.
    ticks: i64,
    /// What the clock that wrote it is ahead of UTC, in minutes.
    offset: i16,
}

impl Moment {
    pub fn now() -> Self {
        SystemTime::now().into()
    }

    /// `ticks` as `DateTimeOffset.UtcTicks` has them. None for what is outside of .NET's calendar.
    pub fn new(ticks: i64, offset: i16) -> Option<Self> {
        let good = |ticks: i64| (0..END * TICKS).contains(&ticks);
        let local = ticks.checked_add(i64::from(offset) * 60 * TICKS)?;
        (good(ticks) && good(local) && offset.abs() <= 14 * 60).then_some(Self { ticks, offset })
    }

    pub fn ticks(self) -> i64 {
        self.ticks
    }

    /// Minutes ahead of UTC.
    pub fn offset(self) -> i16 {
        self.offset
    }

    pub fn unix_seconds(self) -> i64 {
        self.ticks.div_euclid(TICKS) - TO_1970
    }

    /// The same moment on a clock that is this many minutes ahead of UTC.
    pub fn at_offset(self, offset: i16) -> Option<Self> {
        Self::new(self.ticks, offset)
    }

    /// How long ago `earlier` was, or None when it comes after this.
    pub fn since(self, earlier: Self) -> Option<Duration> {
        let ticks = u64::try_from(self.ticks - earlier.ticks).ok()?;
        Some(Duration::new(ticks / TICKS as u64, (ticks % TICKS as u64) as u32 * 100))
    }

    /// Later by this, or at the end of the calendar.
    pub fn plus(self, time: Duration) -> Self {
        let ticks = i64::try_from(time.as_nanos() / 100).unwrap_or(i64::MAX);
        Self::new(self.ticks.saturating_add(ticks), self.offset).unwrap_or(Self { ticks: END * TICKS - 1, offset: 0 })
    }

    /// Reads what .NET takes for a time in JSON: a day, or a day with a time. One that does not say where its clock
    /// stands is in UTC here.
    pub fn read(text: &str) -> Option<Self> {
        let mut from = Digits(text.as_bytes());
        let year = from.take(4)?;
        from.expect(b'-')?;
        let month = from.take(2)?;
        from.expect(b'-')?;
        let day = from.take(2)?;
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=days_in(year, month)).contains(&day) {
            return None;
        }
        let (mut seconds, mut ticks, mut offset) = (days_before(year, month, day) * DAY, 0, 0);
        if !from.0.is_empty() {
            from.expect(b'T')?;
            let hour = from.take(2)?;
            from.expect(b':')?;
            let minute = from.take(2)?;
            let mut second = 0;
            if from.expect(b':').is_some() {
                second = from.take(2)?;
                if from.expect(b'.').is_some() {
                    ticks = from.fraction()?;
                }
            }
            if hour > 23 || minute > 59 || second > 59 {
                return None;
            }
            seconds += hour * 3600 + minute * 60 + second;
            offset = from.offset()?;
        }
        if !from.0.is_empty() {
            return None;
        }
        Self::new((seconds - i64::from(offset) * 60) * TICKS + ticks, offset)
    }
}

struct Digits<'a>(&'a [u8]);

impl Digits<'_> {
    fn take(&mut self, count: usize) -> Option<i64> {
        let (digits, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        digits.iter().try_fold(0, |all, digit| digit.is_ascii_digit().then(|| all * 10 + i64::from(digit - b'0')))
    }

    fn expect(&mut self, letter: u8) -> Option<()> {
        self.0 = self.0.strip_prefix(&[letter])?;
        Some(())
    }

    /// Up to 16 digits, of which 7 count. None at all are fine for .NET.
    fn fraction(&mut self) -> Option<i64> {
        let count = self.0.iter().take_while(|b| b.is_ascii_digit()).count();
        if count > 16 {
            return None;
        }
        let digits = &self.0[..count];
        self.0 = &self.0[count..];
        Some((0..7).fold(0, |all, at| all * 10 + digits.get(at).map_or(0, |digit| i64::from(digit - b'0'))))
    }

    fn offset(&mut self) -> Option<i16> {
        if self.0.is_empty() || self.expect(b'Z').is_some() {
            return Some(0);
        }
        let sign = if self.expect(b'+').is_some() { 1 } else { -self.expect(b'-').map(|()| 1)? };
        let hours = self.take(2)?;
        let minutes = if self.expect(b':').is_some() { self.take(2)? } else { 0 };
        (hours <= 14 && minutes <= 59).then_some(sign * (hours * 60 + minutes) as i16)
    }
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in(year: i64, month: i64) -> i64 {
    match month {
        2 => 28 + i64::from(is_leap(year)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from the first one of the year 1.
fn days_before(year: i64, month: i64, day: i64) -> i64 {
    let past = year - 1;
    past * 365 + past / 4 - past / 100 + past / 400 + (1..month).map(|month| days_in(year, month)).sum::<i64>() + day
        - 1
}

/// The year, month and day of a day counted from the first one of the year 1.
fn date(days: i64) -> (i64, i64, i64) {
    let mut year = days / 366 + 1;
    while days_before(year + 1, 1, 1) <= days {
        year += 1;
    }
    let mut left = days - days_before(year, 1, 1);
    let mut month = 1;
    while left >= days_in(year, month) {
        left -= days_in(year, month);
        month += 1;
    }
    (year, month, left + 1)
}

/// True for a day that is in the calendar, for whoever reads only a date.
pub(crate) fn is_date(year: i64, month: i64, day: i64) -> bool {
    (1..=9999).contains(&year) && (1..=12).contains(&month) && (1..=days_in(year, month)).contains(&day)
}

/// As .NET writes it into JSON: "2026-12-25T12:00:00.5+01:00".
impl fmt::Display for Moment {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        let local = self.ticks + i64::from(self.offset) * 60 * TICKS;
        let (seconds, ticks) = (local / TICKS, local % TICKS);
        let (year, month, day) = date(seconds / DAY);
        let second = seconds % DAY;
        write!(to, "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", second / 3600, second / 60 % 60, second % 60)?;
        if ticks > 0 {
            write!(to, ".{}", format!("{ticks:07}").trim_end_matches('0'))?;
        }
        let ahead = self.offset.abs();
        write!(to, "{}{:02}:{:02}", if self.offset < 0 { '-' } else { '+' }, ahead / 60, ahead % 60)
    }
}

impl From<SystemTime> for Moment {
    fn from(time: SystemTime) -> Self {
        let start = Self { ticks: TO_1970 * TICKS, offset: 0 };
        // A clock before 1970 is a broken one.
        start.plus(time.duration_since(UNIX_EPOCH).unwrap_or_default())
    }
}

impl PartialEq for Moment {
    fn eq(&self, other: &Self) -> bool {
        self.ticks == other.ticks
    }
}

impl Eq for Moment {}

impl PartialOrd for Moment {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Moment {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ticks.cmp(&other.ticks)
    }
}

/// The time of a value that has none: .NET's `default`.
impl Default for Moment {
    fn default() -> Self {
        Self { ticks: 0, offset: 0 }
    }
}

impl Serialize for Moment {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        // .NET escapes every "+" in a text, but not the one in a time.
        let written = serde_json::value::RawValue::from_string(format!("\"{self}\""));
        written.map_err(serde::ser::Error::custom)?.serialize(to)
    }
}

impl<'de> Deserialize<'de> for Moment {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = std::borrow::Cow::<str>::deserialize(from)?;
        Self::read(&text).ok_or_else(|| serde::de::Error::custom("not a time"))
    }
}
