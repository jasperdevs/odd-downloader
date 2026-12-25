//! Reads JSON from yt-dlp without trust: a field that is something else than it should be counts as missing, and never
//! makes the rest unreadable. All of it is read once, from front to back, and what the app does not need is skipped.

use serde::de::value::MapAccessDeserializer;
use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;

/// Text, or nothing.
#[derive(Default, Debug, PartialEq)]
pub struct Text(pub String);

/// A number, or nothing.
#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub struct Number(pub Option<f64>);

/// Only `true` is yes.
#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub struct Flag(pub bool);

/// A list, or an empty one.
#[derive(Debug, PartialEq)]
pub struct List<T>(pub Vec<T>);

/// An object, or nothing.
#[derive(Debug, PartialEq)]
pub struct Object<T>(pub Option<T>);

/// The names in an object, in their order.
#[derive(Default, Debug, PartialEq)]
pub struct Names(pub Vec<String>);

impl<T> Default for List<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<T> Default for Object<T> {
    fn default() -> Self {
        Self(None)
    }
}

/// Takes every kind of value. Those that are not overwritten are skipped and give nothing.
trait Taker<'de>: Sized {
    type Value: Default;
    fn bool(self, _: bool) -> Self::Value {
        Self::Value::default()
    }
    fn number(self, _: f64) -> Self::Value {
        Self::Value::default()
    }
    fn text(self, _: Cow<str>) -> Self::Value {
        Self::Value::default()
    }
    fn list<A: SeqAccess<'de>>(self, mut all: A) -> Result<Self::Value, A::Error> {
        while all.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Self::Value::default())
    }
    fn object<A: MapAccess<'de>>(self, mut all: A) -> Result<Self::Value, A::Error> {
        while all.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Self::Value::default())
    }
}

struct Any<T>(T);

impl<'de, T: Taker<'de>> Visitor<'de> for Any<T> {
    type Value = T::Value;
    fn expecting(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.write_str("a value")
    }
    fn visit_unit<E>(self) -> Result<T::Value, E> {
        Ok(T::Value::default())
    }
    fn visit_bool<E>(self, it: bool) -> Result<T::Value, E> {
        Ok(self.0.bool(it))
    }
    fn visit_i64<E>(self, it: i64) -> Result<T::Value, E> {
        Ok(self.0.number(it as f64))
    }
    fn visit_u64<E>(self, it: u64) -> Result<T::Value, E> {
        Ok(self.0.number(it as f64))
    }
    fn visit_f64<E>(self, it: f64) -> Result<T::Value, E> {
        Ok(self.0.number(it))
    }
    fn visit_str<E>(self, it: &str) -> Result<T::Value, E> {
        Ok(self.0.text(it.into()))
    }
    fn visit_string<E>(self, it: String) -> Result<T::Value, E> {
        Ok(self.0.text(it.into()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, all: A) -> Result<T::Value, A::Error> {
        self.0.list(all)
    }
    fn visit_map<A: MapAccess<'de>>(self, all: A) -> Result<T::Value, A::Error> {
        self.0.object(all)
    }
}

struct Take<T>(PhantomData<T>);

macro_rules! read_as {
    ($kind:ty $(, $inner:ident)?) => {
        impl<'de $(, $inner: Deserialize<'de>)?> Deserialize<'de> for $kind {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                from.deserialize_any(Any(Take::<Self>(PhantomData)))
            }
        }
    };
}
read_as!(Text);
read_as!(Number);
read_as!(Flag);
read_as!(Names);
read_as!(List<T>, T);
read_as!(Object<T>, T);

impl Taker<'_> for Take<Text> {
    type Value = Text;
    fn text(self, it: Cow<str>) -> Text {
        Text(it.into_owned())
    }
}
impl Taker<'_> for Take<Number> {
    type Value = Number;
    fn number(self, it: f64) -> Number {
        Number(Some(it))
    }
}
impl Taker<'_> for Take<Flag> {
    type Value = Flag;
    fn bool(self, it: bool) -> Flag {
        Flag(it)
    }
}
impl<'de> Taker<'de> for Take<Names> {
    type Value = Names;
    fn object<A: MapAccess<'de>>(self, mut all: A) -> Result<Names, A::Error> {
        let mut names = Vec::new();
        while let Some((name, IgnoredAny)) = all.next_entry()? {
            names.push(name);
        }
        Ok(Names(names))
    }
}
impl<'de, T: Deserialize<'de>> Taker<'de> for Take<List<T>> {
    type Value = List<T>;
    fn list<A: SeqAccess<'de>>(self, mut all: A) -> Result<List<T>, A::Error> {
        let mut list = Vec::new();
        while let Some(one) = all.next_element()? {
            list.push(one);
        }
        Ok(List(list))
    }
}
impl<'de, T: Deserialize<'de>> Taker<'de> for Take<Object<T>> {
    type Value = Object<T>;
    fn object<A: MapAccess<'de>>(self, all: A) -> Result<Object<T>, A::Error> {
        T::deserialize(MapAccessDeserializer::new(all)).map(|it| Object(Some(it)))
    }
}

/// Reads a whole answer.
pub fn read<T: for<'de> Deserialize<'de>>(json: &str) -> serde_json::Result<T> {
    serde_json::from_str(json).or_else(|error| match without_halves(json) {
        Cow::Owned(json) => serde_json::from_str(&json),
        Cow::Borrowed(_) => Err(error),
    })
}

/// Python writes half an emoji (`\ud83d` alone) where a site has cut a title in its middle. That becomes "�".
fn without_halves(json: &str) -> Cow<'_, str> {
    let unit = |at: usize| {
        let escape = json.as_bytes().get(at..at + 6)?;
        let digits = std::str::from_utf8(escape.strip_prefix(b"\\u")?).ok()?;
        u16::from_str_radix(digits, 16).ok()
    };
    let (mut to, mut copied, mut at) = (String::new(), 0, 0);
    while let Some(next) = json[at..].find('\\') {
        at += next;
        at += match (unit(at), unit(at + 6)) {
            (Some(0xD800..=0xDBFF), Some(0xDC00..=0xDFFF)) => 12,
            (Some(0xD800..=0xDFFF), _) => {
                to += &json[copied..at];
                to += "\\ufffd";
                copied = at + 6;
                6
            }
            (Some(_), _) => 6,
            // The one after it belongs to it: \\ud83d is no emoji but a backslash and some letters.
            _ => 1 + json[at + 1..].chars().next().map_or(0, char::len_utf8),
        };
    }
    if copied == 0 { json.into() } else { (to + &json[copied..]).into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<T: for<'de> Deserialize<'de>>(json: &str) -> T {
        read(json).unwrap()
    }

    #[test]
    fn a_field_of_another_kind_is_missing() {
        for other in ["null", "true", "12", "-1.5", "[1,[2]]", r#"{"a":{"b":1}}"#] {
            assert_eq!(value::<Text>(other), Text::default());
        }
        for other in ["null", "false", r#""12""#, "[1]", "{}"] {
            assert_eq!(value::<Number>(other).0, None);
            assert_eq!(value::<Flag>(other), Flag(false));
            assert!(value::<List<Text>>(other).0.len() < 2);
        }
        assert_eq!(value::<Object<Text>>("[{}]"), Object(None));
        assert_eq!(value::<Names>("[]"), Names::default());
    }

    #[test]
    fn values_come_as_they_are() {
        assert_eq!(value::<Text>(r#""a\"\u00fc\ud83d\ude42\n""#).0, "a\"ü🙂\n");
        assert_eq!(value::<Number>("-0.1").0, Some(-0.1));
        assert_eq!(value::<Number>("1766600000").0, Some(1766600000.0));
        assert_eq!(value::<Flag>("true"), Flag(true));
        assert_eq!(value::<List<Number>>(" [1, null] ").0, [Number(Some(1.0)), Number(None)]);
        assert_eq!(value::<Names>(r#"{"en":[{"url":"x"}],"de-\u00e4":0}"#).0, ["en", "de-ä"]);
    }

    #[test]
    fn half_an_emoji_does_not_spoil_the_answer() {
        for (json, text) in [
            (r#""cut \ud83d""#, "cut \u{fffd}"),
            (r#""\ude42 \ud83d\ude42 \ud83d\n""#, "\u{fffd} 🙂 \u{fffd}\n"),
            (r#""\\ud83d \ud83d\ud83d\ude42""#, "\\ud83d \u{fffd}🙂"),
        ] {
            assert_eq!(value::<Text>(json).0, text);
        }
        for json in [r#""\"#, r#""\ud8"#, r#""\ud83dü"#, "\"\\ü\""] {
            assert!(read::<Text>(json).is_err());
        }
    }
}
