//! JSON to the letter as `System.Text.Json` writes it: all but plain ASCII is escaped, and so are `"&'+<>` and the
//! backtick. A 60 is `60` and no `60.0`.

use std::io::{self, Write};

use serde::{Serialize, Serializer};
use serde_json::ser::{CharEscape, Formatter};
use serde_json::value::RawValue;

pub fn line(value: &impl Serialize) -> serde_json::Result<String> {
    let mut to = Vec::with_capacity(256);
    value.serialize(&mut serde_json::Serializer::with_formatter(&mut to, DotNet))?;
    // It is ASCII, except for what came in as raw JSON, and that was a string.
    Ok(String::from_utf8_lossy(&to).into_owned())
}

/// For `serialize_with`: a time such as `2026-12-29T10:11:12+01:00`. In a time C# doesn't escape the plus.
pub fn time<S: Serializer>(time: &impl AsRef<str>, to: S) -> Result<S::Ok, S::Error> {
    RawValue::from_string(format!("\"{}\"", time.as_ref())).map_err(serde::ser::Error::custom)?.serialize(to)
}

/// The same for one that can be missing.
pub fn time_or_nothing<S: Serializer>(time: &Option<impl AsRef<str>>, to: S) -> Result<S::Ok, S::Error> {
    match time {
        Some(time) => self::time(time, to),
        None => to.serialize_none(),
    }
}

struct DotNet;

impl Formatter for DotNet {
    fn write_f64<W: ?Sized + Write>(&mut self, to: &mut W, value: f64) -> io::Result<()> {
        number(to, &format!("{value:e}"), 17)
    }

    fn write_f32<W: ?Sized + Write>(&mut self, to: &mut W, value: f32) -> io::Result<()> {
        number(to, &format!("{value:e}"), 9)
    }

    fn write_string_fragment<W: ?Sized + Write>(&mut self, to: &mut W, text: &str) -> io::Result<()> {
        let mut done = 0;
        for (at, letter) in text.char_indices() {
            if matches!(letter, ' '..='~') && !matches!(letter, '&' | '\'' | '+' | '<' | '>' | '`') {
                continue;
            }
            to.write_all(&text.as_bytes()[done..at])?;
            done = at + letter.len_utf8();
            for unit in letter.encode_utf16(&mut [0; 2]) {
                write!(to, "\\u{unit:04X}")?;
            }
        }
        to.write_all(&text.as_bytes()[done..])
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
}

/// From the shortest digits, `-1.25e-7`, to how .NET writes them. Up to `most` digits before the point stand there whole.
fn number<W: ?Sized + Write>(to: &mut W, short: &str, most: i32) -> io::Result<()> {
    let (digits, power) = short.split_once('e').unwrap_or((short, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    if power >= most || power < -4 {
        let sign = if power < 0 { '-' } else { '+' };
        return write!(to, "{digits}E{sign}{:02}", power.abs());
    }
    let (sign, digits) = digits.strip_prefix('-').map_or(("", digits), |digits| ("-", digits));
    let digits = digits.replace('.', "");
    // It is between -4 and 16 here.
    let whole = usize::try_from(power + 1).unwrap_or(0);
    if power < 0 {
        write!(to, "{sign}0.{}{digits}", "0".repeat(power.unsigned_abs() as usize - 1))
    } else if digits.len() <= whole {
        write!(to, "{sign}{digits:0<whole$}")
    } else {
        write!(to, "{sign}{}.{}", &digits[..whole], &digits[whole..])
    }
}
