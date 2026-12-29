//! JSON as .NET reads and writes it.
//!
//! Answers of yt-dlp are up to several MB for the few KB that the app needs. [`Reader`] goes through them once, from
//! front to back, and keeps only what is asked for. A field that is something else than it should be counts as missing,
//! and never makes the rest unreadable.
//!
//! [`to_string`] writes the files that C# writes too, letter for letter.

use crate::{Wrong, wrong};
use serde::Serialize;
use serde_json::ser::{CharEscape, Formatter, Serializer};
use std::borrow::Cow;
use std::io::{self, Write};

type Read<T> = Result<T, Wrong>;

/// A JSON text, and how far it has been read.
pub struct Reader<'a> {
    text: &'a str,
    at: usize,
    depth: usize,
    deepest: usize,
}

/// What can stand in a field. Missing or of another kind, it is the default.
pub trait Field<'a>: Default {
    fn read(from: &mut Reader<'a>) -> Read<Self>;
}

/// Reads a whole text as one value.
pub fn read<'a, T: Field<'a>>(text: &'a str, deepest: usize) -> Read<T> {
    let mut from = Reader { text, at: 0, depth: 0, deepest };
    let value = T::read(&mut from)?;
    from.space();
    if from.at < text.len() { from.bad() } else { Ok(value) }
}

impl<'a> Reader<'a> {
    /// How many lists and objects are around this place.
    pub fn depth(&self) -> usize {
        self.depth
    }

    fn bad<T>(&self) -> Read<T> {
        wrong(format!("The answer is no JSON at its byte {}.", self.at))
    }

    fn byte(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.byte(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.space();
        self.byte()
    }

    fn takes(&mut self, byte: u8) -> bool {
        let is = self.peek() == Some(byte);
        self.at += usize::from(is);
        is
    }

    fn expect(&mut self, byte: u8) -> Read<()> {
        if self.takes(byte) { Ok(()) } else { self.bad() }
    }

    fn open(&mut self) -> Read<()> {
        self.at += 1;
        self.depth += 1;
        if self.depth > self.deepest { wrong("The answer is too deep.") } else { Ok(()) }
    }

    /// Calls `each` in front of every value of an object. It has to read or skip the value.
    pub fn object(&mut self, mut each: impl FnMut(Cow<'a, str>, &mut Self) -> Read<()>) -> Read<()> {
        self.open()?;
        if !self.takes(b'}') {
            loop {
                if self.peek() != Some(b'"') {
                    return self.bad();
                }
                let name = self.string()?;
                self.expect(b':')?;
                each(name, self)?;
                if !self.takes(b',') {
                    break;
                }
            }
            self.expect(b'}')?;
        }
        self.depth -= 1;
        Ok(())
    }

    /// The same for a list.
    pub fn list(&mut self, mut each: impl FnMut(&mut Self) -> Read<()>) -> Read<()> {
        self.open()?;
        if !self.takes(b']') {
            loop {
                each(self)?;
                if !self.takes(b',') {
                    break;
                }
            }
            self.expect(b']')?;
        }
        self.depth -= 1;
        Ok(())
    }

    pub fn skip(&mut self) -> Read<()> {
        match self.peek() {
            Some(b'"') => self.pass_string().map(drop),
            Some(b'{') => {
                self.open()?;
                if !self.takes(b'}') {
                    loop {
                        if self.peek() != Some(b'"') {
                            return self.bad();
                        }
                        self.pass_string()?;
                        self.expect(b':')?;
                        self.skip()?;
                        if !self.takes(b',') {
                            break;
                        }
                    }
                    self.expect(b'}')?;
                }
                self.depth -= 1;
                Ok(())
            }
            Some(b'[') => self.list(Self::skip),
            Some(b't') => self.word("true"),
            Some(b'f') => self.word("false"),
            Some(b'n') => self.word("null"),
            _ => self.number().map(drop),
        }
    }

    fn word(&mut self, word: &str) -> Read<()> {
        if !self.text.as_bytes()[self.at..].starts_with(word.as_bytes()) {
            return self.bad();
        }
        self.at += word.len();
        Ok(())
    }

    fn digits(&mut self) -> Read<()> {
        let start = self.at;
        while self.byte().is_some_and(|b| b.is_ascii_digit()) {
            self.at += 1;
        }
        if self.at == start { self.bad() } else { Ok(()) }
    }

    fn number(&mut self) -> Read<&'a str> {
        let start = self.at;
        self.at += usize::from(self.byte() == Some(b'-'));
        if self.byte() == Some(b'0') {
            self.at += 1
        } else {
            self.digits()?
        }
        if self.byte() == Some(b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.byte(), Some(b'e' | b'E')) {
            self.at += 1;
            self.at += usize::from(matches!(self.byte(), Some(b'+' | b'-')));
            self.digits()?;
        }
        Ok(&self.text[start..self.at])
    }

    /// Goes behind a string and gives what is between its quotes, and whether it has escapes.
    fn pass_string(&mut self) -> Read<(&'a str, bool)> {
        self.at += 1;
        let start = self.at;
        let mut escapes = false;
        loop {
            self.at += plain(&self.text.as_bytes()[self.at..]);
            match self.byte() {
                Some(b'"') => break,
                Some(b'\\') => {
                    escapes = true;
                    self.at += 1;
                    match self.byte() {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => self.at += 1,
                        Some(b'u') if unit(self.text, self.at + 1).is_some() => self.at += 5,
                        _ => return self.bad(),
                    }
                }
                _ => return self.bad(),
            }
        }
        self.at += 1;
        Ok((&self.text[start..self.at - 1], escapes))
    }

    fn string(&mut self) -> Read<Cow<'a, str>> {
        let (raw, escapes) = self.pass_string()?;
        Ok(if escapes { unescape(raw, |to| to.push(char::REPLACEMENT_CHARACTER)).into() } else { raw.into() })
    }
}

/// How many bytes from here belong to a string and mean nothing else. Eight at once, because most of an answer is this.
fn plain(bytes: &[u8]) -> usize {
    const ONES: u64 = u64::from_le_bytes([1; 8]);
    const HIGH: u64 = ONES << 7;
    let mut at = 0;
    while let Some(Ok(eight)) = bytes.get(at..at + 8).map(<[u8; 8]>::try_from) {
        let word = u64::from_le_bytes(eight);
        let none = |with: u64| (word ^ with).wrapping_sub(ONES) & !(word ^ with);
        let control = word.wrapping_sub(ONES * 0x20) & !word;
        if (none(ONES * u64::from(b'"')) | none(ONES * u64::from(b'\\')) | control) & HIGH != 0 {
            break;
        }
        at += 8;
    }
    at + bytes[at..].iter().take_while(|b| **b >= 0x20 && !matches!(b, b'"' | b'\\')).count()
}

/// The four digits after `\u`.
fn unit(text: &str, at: usize) -> Option<u32> {
    let digits = text.as_bytes().get(at..at + 4)?;
    digits.iter().try_fold(0, |all, digit| Some(all * 16 + char::from(*digit).to_digit(16)?))
}

/// Python writes half an emoji (`\ud83d` alone) where a site has cut a title in its middle. `half` says what becomes
/// of it. The escapes have been checked.
fn unescape(raw: &str, mut half: impl FnMut(&mut String)) -> String {
    let mut to = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('\\') {
        to.push_str(&rest[..at]);
        let mut length = 2;
        match rest.as_bytes().get(at + 1) {
            Some(b'b') => to.push('\u{8}'),
            Some(b'f') => to.push('\u{c}'),
            Some(b'n') => to.push('\n'),
            Some(b'r') => to.push('\r'),
            Some(b't') => to.push('\t'),
            Some(b'u') => {
                length = 6;
                let first = unit(rest, at + 2).unwrap_or(0);
                let second = (0xD800..0xDC00).contains(&first).then(|| rest.get(at + 6..at + 8)).flatten();
                let second = second.filter(|start| *start == "\\u").and_then(|_| unit(rest, at + 8));
                if let Some(low @ 0xDC00..0xE000) = second {
                    length = 12;
                    to.extend(char::from_u32(0x10000 + ((first - 0xD800) << 10) + (low - 0xDC00)));
                } else if let Some(letter) = char::from_u32(first) {
                    to.push(letter);
                } else {
                    half(&mut to);
                }
            }
            Some(other) => to.push(char::from(*other)),
            None => length = 1,
        }
        rest = &rest[at + length..];
    }
    to + rest
}

/// Text, or nothing.
#[derive(Debug, Default, Clone)]
pub struct Text<'a>(pub Cow<'a, str>);

/// A number, or nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct Number(pub Option<f64>);

/// Only `true` is yes.
#[derive(Debug, Default, Clone, Copy)]
pub struct Flag(pub bool);

/// A list, or an empty one.
#[derive(Debug)]
pub struct List<T>(pub Vec<T>);

/// An object, or nothing.
#[derive(Debug)]
pub struct Object<T>(pub Option<T>);

/// The names in an object, in their order.
#[derive(Debug, Default)]
pub struct Names<'a>(pub Vec<Cow<'a, str>>);

/// Whether an object has anything in it.
#[derive(Debug, Default, Clone, Copy)]
pub struct HasAny(pub bool);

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

impl<'a> Field<'a> for Text<'a> {
    fn read(from: &mut Reader<'a>) -> Read<Self> {
        if from.peek() == Some(b'"') { from.string().map(Self) } else { from.skip().map(|()| Self::default()) }
    }
}

impl Field<'_> for Number {
    fn read(from: &mut Reader) -> Read<Self> {
        match from.peek() {
            Some(b'-' | b'0'..=b'9') => Ok(Self(from.number()?.parse().ok().filter(|number: &f64| number.is_finite()))),
            _ => from.skip().map(|()| Self(None)),
        }
    }
}

impl Field<'_> for Flag {
    fn read(from: &mut Reader) -> Read<Self> {
        let yes = from.peek() == Some(b't');
        from.skip().map(|()| Self(yes))
    }
}

impl<'a, T: Field<'a>> Field<'a> for List<T> {
    fn read(from: &mut Reader<'a>) -> Read<Self> {
        let mut all = Vec::new();
        if from.peek() == Some(b'[') {
            from.list(|from| T::read(from).map(|one| all.push(one)))?;
        } else {
            from.skip()?;
        }
        Ok(Self(all))
    }
}

/// What [`fields`](crate::json::fields) makes.
pub trait Fields<'a>: Default {
    fn take(&mut self, name: &str, from: &mut Reader<'a>) -> Read<()>;
}

impl<'a, T: Fields<'a>> Field<'a> for Object<T> {
    fn read(from: &mut Reader<'a>) -> Read<Self> {
        if from.peek() != Some(b'{') {
            return from.skip().map(|()| Self(None));
        }
        let mut all = T::default();
        from.object(|name, from| all.take(&name, from))?;
        Ok(Self(Some(all)))
    }
}

impl<'a> Field<'a> for Names<'a> {
    fn read(from: &mut Reader<'a>) -> Read<Self> {
        let mut all = Vec::new();
        if from.peek() == Some(b'{') {
            from.object(|name, from| {
                all.push(name);
                from.skip()
            })?;
        } else {
            from.skip()?;
        }
        Ok(Self(all))
    }
}

impl Field<'_> for HasAny {
    fn read(from: &mut Reader) -> Read<Self> {
        let mut any = false;
        if from.peek() == Some(b'{') {
            from.object(|_, from| {
                any = true;
                from.skip()
            })?;
        } else {
            from.skip()?;
        }
        Ok(Self(any))
    }
}

/// Makes a struct whose fields are read from an object with the same names. As in .NET the last one counts when a name
/// is there twice.
macro_rules! fields {
    ($(#[$about:meta])* $see:vis struct $kind:ident { $($field:ident $(= $name:literal)?: $of:ty),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Debug, Default)]
        $see struct $kind<'a> { $($field: $of),+ }

        impl<'a> $crate::json::Fields<'a> for $kind<'a> {
            fn take(&mut self, name: &str, from: &mut $crate::json::Reader<'a>) -> Result<(), $crate::Wrong> {
                $(if name == $crate::json::name_of!($field $($name)?) {
                    self.$field = $crate::json::Field::read(from)?;
                    return Ok(());
                })+
                from.skip()
            }
        }
    };
}
macro_rules! name_of {
    ($field:ident $name:literal) => {
        $name
    };
    ($field:ident) => {
        stringify!($field)
    };
}
pub(crate) use {fields, name_of};

/// A text that is only a string or a number, as yt-dlp prints one field with `%(…)j`. Nothing for everything else.
/// None when half an emoji is in it: C# drops the whole line then.
pub(crate) fn printed(text: &str) -> Option<String> {
    let mut from = Reader { text, at: 0, depth: 0, deepest: 64 };
    let mut halves = false;
    let value = match from.peek() {
        Some(b'"') => from.pass_string().map(|(raw, _)| unescape(raw, |_| halves = true)),
        _ => from.number().map(str::to_owned),
    };
    from.space();
    let value = value.ok().filter(|_| from.at == text.len()).unwrap_or_default();
    (!halves || from.at < text.len()).then_some(value)
}

/// JSON in one line, as .NET writes it: everything that is not plain ASCII is escaped, and so are `"`, `&`, `'`, `+`,
/// `<`, `>` and a backtick.
pub fn to_string<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<String> {
    write(value, false)
}

/// The same with a line for everything, and with the line ends of this system.
pub fn to_string_indented<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<String> {
    write(value, true)
}

fn write<T: Serialize + ?Sized>(value: &T, lines: bool) -> serde_json::Result<String> {
    let mut to = Vec::new();
    value.serialize(&mut Serializer::with_formatter(&mut to, AsDotNet { lines, depth: 0, any: false }))?;
    String::from_utf8(to).map_err(serde::ser::Error::custom)
}

struct AsDotNet {
    lines: bool,
    depth: usize,
    /// Whether the list or object that ends now has something in it.
    any: bool,
}

impl AsDotNet {
    fn line<W: ?Sized + Write>(&self, to: &mut W) -> io::Result<()> {
        if !self.lines {
            return Ok(());
        }
        to.write_all(if cfg!(windows) { b"\r\n" } else { b"\n" })?;
        (0..self.depth).try_for_each(|_| to.write_all(b"  "))
    }

    fn begin<W: ?Sized + Write>(&mut self, to: &mut W, sign: &[u8]) -> io::Result<()> {
        self.depth += 1;
        self.any = false;
        to.write_all(sign)
    }

    fn end<W: ?Sized + Write>(&mut self, to: &mut W, sign: &[u8]) -> io::Result<()> {
        self.depth -= 1;
        if self.any {
            self.line(to)?;
        }
        self.any = true;
        to.write_all(sign)
    }

    fn next<W: ?Sized + Write>(&mut self, to: &mut W, first: bool) -> io::Result<()> {
        if !first {
            to.write_all(b",")?;
        }
        self.line(to)
    }
}

impl Formatter for AsDotNet {
    fn write_f64<W: ?Sized + Write>(&mut self, to: &mut W, value: f64) -> io::Result<()> {
        to.write_all(crate::text::number(value).as_bytes())
    }

    fn write_string_fragment<W: ?Sized + Write>(&mut self, to: &mut W, text: &str) -> io::Result<()> {
        let mut plain = 0;
        for (at, letter) in text.char_indices() {
            if matches!(letter, ' '..='~') && !matches!(letter, '"' | '&' | '\'' | '+' | '<' | '>' | '`' | '\\') {
                continue;
            }
            to.write_all(&text.as_bytes()[plain..at])?;
            plain = at + letter.len_utf8();
            for unit in letter.encode_utf16(&mut [0; 2]) {
                write!(to, "\\u{unit:04X}")?;
            }
        }
        to.write_all(&text.as_bytes()[plain..])
    }

    fn write_char_escape<W: ?Sized + Write>(&mut self, to: &mut W, letter: CharEscape) -> io::Result<()> {
        match letter {
            CharEscape::Quote => to.write_all(b"\\u0022"),
            CharEscape::ReverseSolidus => to.write_all(b"\\\\"),
            CharEscape::Solidus => to.write_all(b"/"),
            CharEscape::Backspace => to.write_all(b"\\b"),
            CharEscape::FormFeed => to.write_all(b"\\f"),
            CharEscape::LineFeed => to.write_all(b"\\n"),
            CharEscape::CarriageReturn => to.write_all(b"\\r"),
            CharEscape::Tab => to.write_all(b"\\t"),
            CharEscape::AsciiControl(byte) => write!(to, "\\u{byte:04X}"),
        }
    }

    fn begin_array<W: ?Sized + Write>(&mut self, to: &mut W) -> io::Result<()> {
        self.begin(to, b"[")
    }

    fn end_array<W: ?Sized + Write>(&mut self, to: &mut W) -> io::Result<()> {
        self.end(to, b"]")
    }

    fn begin_array_value<W: ?Sized + Write>(&mut self, to: &mut W, first: bool) -> io::Result<()> {
        self.next(to, first)
    }

    fn end_array_value<W: ?Sized + Write>(&mut self, _: &mut W) -> io::Result<()> {
        self.any = true;
        Ok(())
    }

    fn begin_object<W: ?Sized + Write>(&mut self, to: &mut W) -> io::Result<()> {
        self.begin(to, b"{")
    }

    fn end_object<W: ?Sized + Write>(&mut self, to: &mut W) -> io::Result<()> {
        self.end(to, b"}")
    }

    fn begin_object_key<W: ?Sized + Write>(&mut self, to: &mut W, first: bool) -> io::Result<()> {
        self.next(to, first)
    }

    fn begin_object_value<W: ?Sized + Write>(&mut self, to: &mut W) -> io::Result<()> {
        to.write_all(if self.lines { b": " } else { b":" })
    }

    fn end_object_value<W: ?Sized + Write>(&mut self, _: &mut W) -> io::Result<()> {
        self.any = true;
        Ok(())
    }
}
