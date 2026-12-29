//! Reads JSON as strictly as .NET does. A field of another kind makes the whole text unreadable, also when the same name
//! comes again later.

use odd_base::{Moment, Named, Wrong};
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::fmt;
use std::str::FromStr;

type Read<T> = Result<T, Wrong>;

/// So many lists and objects can be in each other.
const DEEPEST: usize = 64;

fn bad<T>(what: impl fmt::Display) -> Read<T> {
    Err(Wrong(format!("The settings can't be read: {what}.")))
}

/// Calls `each` with the name and the JSON of every field.
pub fn object(text: &str, each: impl FnMut(&str, &str) -> Read<()>) -> Read<()> {
    struct Fields<F>(F);
    impl<'de, F: FnMut(&str, &str) -> Read<()>> Visitor<'de> for Fields<F> {
        type Value = ();
        fn expecting(&self, to: &mut fmt::Formatter) -> fmt::Result {
            to.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(mut self, mut all: A) -> Result<(), A::Error> {
            while let Some(name) = all.next_key::<String>()? {
                (self.0)(&name, all.next_value::<&RawValue>()?.get()).map_err(serde::de::Error::custom)?;
            }
            Ok(())
        }
    }
    let mut from = serde_json::Deserializer::from_str(text);
    from.deserialize_map(Fields(each)).and_then(|()| from.end()).or_else(bad)
}

/// Whether the text goes deeper than .NET follows it. A text that is no JSON is found out elsewhere.
pub fn too_deep(text: &str) -> bool {
    let (mut depth, mut in_text, mut escaped) = (0_usize, false, false);
    for byte in text.bytes() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if in_text => escaped = true,
            b'"' => in_text = !in_text,
            _ if in_text => {}
            b'[' | b'{' => {
                depth += 1;
                if depth > DEEPEST {
                    return true;
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// The JSON of everything in a list.
pub fn list(raw: &str) -> Read<Vec<&str>> {
    let all: Vec<&RawValue> = serde_json::from_str(raw).or_else(bad)?;
    Ok(all.into_iter().map(RawValue::get).collect())
}

pub fn flag(raw: &str) -> Read<bool> {
    raw.parse().or_else(|_| bad("something is neither true nor false"))
}

pub fn number<T: FromStr>(raw: &str) -> Read<T> {
    raw.parse().or_else(|_| bad("something is no number, or too large"))
}

pub fn text(raw: &str) -> Read<Option<String>> {
    serde_json::from_str(raw).or_else(bad)
}

/// None for "null".
pub fn maybe<'a, T>(raw: &'a str, read: impl FnOnce(&'a str) -> Read<T>) -> Read<Option<T>> {
    if raw == "null" { Ok(None) } else { read(raw).map(Some) }
}

/// The number of a name. There may be no name for it.
pub fn named<T: Named>(raw: &str) -> Read<i32> {
    if !raw.starts_with('"') {
        return number(raw);
    }
    let text = text(raw)?.unwrap_or_default();
    let text = text.trim();
    if let Ok(number) = text.parse() {
        return Ok(number);
    }
    // .NET takes several names, and puts their numbers together bit by bit.
    let place = |name: &str| T::ALL.iter().position(|one| one.name().eq_ignore_ascii_case(name.trim()));
    let all = text.split(',').try_fold(0, |all, name| Some(all | place(name)?));
    all.and_then(|all| i32::try_from(all).ok()).map_or_else(|| bad("something is not one of the known names"), Ok)
}

/// The one with this number. A number without a name counts as the usual one everywhere.
pub fn at<T: Named + Default>(number: i32) -> T {
    usize::try_from(number).ok().and_then(|at| T::ALL.get(at)).copied().unwrap_or_default()
}

/// A time that does not say where its clock stands is one of this place.
pub fn moment(raw: &str) -> Read<Moment> {
    let text = text(raw)?.unwrap_or_default();
    let moment = Moment::read(&text).and_then(|moment| {
        let says_where = text.get(10..).is_some_and(|time| time.contains(['Z', '+', '-']));
        if says_where { Some(moment) } else { crate::local_time::at_wall(moment.ticks()) }
    });
    moment.map_or_else(|| bad("something is no time"), Ok)
}
