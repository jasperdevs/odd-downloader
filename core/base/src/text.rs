//! The rules of .NET for text and numbers, where those of Rust are others.

/// The length as .NET counts it.
pub fn length(text: &str) -> usize {
    if text.is_ascii() { text.len() } else { text.encode_utf16().count() }
}

/// `ToLowerInvariant`: every letter by itself, and one stays one.
pub fn lower(text: &str) -> String {
    if text.is_ascii() { text.to_ascii_lowercase() } else { text.chars().map(lower_letter).collect() }
}

fn lower_letter(letter: char) -> char {
    let mut all = letter.to_lowercase();
    match (all.next(), all.next()) {
        (Some(one), None) => one,
        _ => letter,
    }
}

fn upper_letter(letter: char) -> char {
    let mut all = letter.to_uppercase();
    match (all.next(), all.next()) {
        // No letter outside ASCII is the same as one in it.
        (Some(one), None) if one.is_ascii() == letter.is_ascii() => one,
        _ => letter,
    }
}

/// `StringComparison.OrdinalIgnoreCase`.
pub fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
        || !(a.is_ascii() && b.is_ascii()) && a.chars().map(upper_letter).eq(b.chars().map(upper_letter))
}

/// The same for the start of a text. `start` is ASCII.
pub fn starts_with(text: &str, start: &str) -> bool {
    text.as_bytes().get(..start.len()).is_some_and(|begin| begin.eq_ignore_ascii_case(start.as_bytes()))
}

/// The same for the end of a text. `end` is ASCII.
pub fn ends_with(text: &str, end: &str) -> bool {
    text.len() >= end.len() && text.as_bytes()[text.len() - end.len()..].eq_ignore_ascii_case(end.as_bytes())
}

/// The same for any place in a text. `part` is ASCII.
pub fn contains(text: &str, part: &str) -> bool {
    text.as_bytes().windows(part.len()).any(|here| here.eq_ignore_ascii_case(part.as_bytes()))
}

/// Without equal ones, whatever their case. The first one stays.
pub(crate) fn distinct(all: impl Iterator<Item = String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for one in all {
        if !kept.iter().any(|other| same(other, &one)) {
            kept.push(one);
        }
    }
    kept
}

/// A number as .NET writes it: the shortest digits that give the same number again.
pub fn number(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let mut written = format!("{value:e}");
    // Of two that are as short and as near, .NET takes the even one.
    let places = written.bytes().take_while(|b| *b != b'e').filter(u8::is_ascii_digit).count().saturating_sub(1);
    let even = format!("{value:.places$e}");
    if even != written && even.parse() == Ok(value) {
        written = even;
    }
    let Some((digits, power)) = written.split_once('e') else { return written };
    let power: i32 = power.parse().unwrap_or(0);
    if (-4..=16).contains(&power) {
        return if places < 14 { value.to_string() } else { plainly(digits, power) };
    }
    format!("{digits}E{}{:02}", if power < 0 { '-' } else { '+' }, power.abs())
}

/// 1.25 and 1 as 12.5.
fn plainly(digits: &str, power: i32) -> String {
    let (sign, digits) = digits.strip_prefix('-').map_or(("", digits), |digits| ("-", digits));
    let mut digits = digits.replace('.', "");
    if power < 0 {
        return format!("{sign}0.{}{digits}", "0".repeat(power.unsigned_abs() as usize - 1));
    }
    let point = power as usize + 1;
    if digits.len() > point {
        digits.insert(point, '.');
    }
    format!("{sign}{digits:0<point$}")
}

/// Rounded as .NET's own number formats such as "0.0" do it: from 15 digits, and a half always goes up.
/// Has all `places`, zeros at the end too.
pub(crate) fn rounded(value: f64, places: usize) -> String {
    let written = format!("{:.14e}", value.abs());
    let Some((digits, power)) = written.split_once('e') else { return written };
    let digits: Vec<u8> = digits.bytes().filter(u8::is_ascii_digit).map(|digit| digit - b'0').collect();
    let power: i32 = power.parse().unwrap_or(0);
    // How many of the digits are kept. The one behind them decides.
    let kept = power + 1 + places as i32;
    let digit = |at: i32| usize::try_from(at).ok().and_then(|at| digits.get(at)).copied().unwrap_or(0);
    let first = (-power).max(0);
    let mut all: Vec<u8> = (-first..kept).map(digit).collect();
    if digit(kept) >= 5 && kept >= 0 {
        let mut up = true;
        for one in all.iter_mut().rev() {
            *one += 1;
            up = *one == 10;
            if !up {
                break;
            }
            *one = 0;
        }
        if up {
            all.insert(0, 1);
        }
    }
    while all.len() < places + 1 {
        all.insert(0, 0);
    }
    let mut to: String = all.iter().map(|digit| char::from(digit + b'0')).collect();
    if places > 0 {
        to.insert(to.len() - places, '.');
    }
    if value < 0.0 && all.iter().any(|digit| *digit > 0) {
        to.insert(0, '-');
    }
    to
}

/// What `int.TryParse` and `double.TryParse` let through around a number.
fn unpadded(text: &str) -> &str {
    let space = |letter: char| matches!(letter, '\t'..='\r' | ' ');
    text.trim_end_matches('\0').trim_matches(space)
}

/// `double.TryParse` with `NumberStyles.Float`, and only numbers that end.
pub(crate) fn read_number(text: &str) -> Option<f64> {
    let text = unpadded(text);
    // Rust also takes "inf" and "nan".
    let plain = text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E'));
    if plain { text.parse().ok().filter(|number: &f64| number.is_finite()) } else { None }
}

/// `int.TryParse` with white space around it, and no sign.
pub(crate) fn read_whole(text: &str) -> Option<i32> {
    let text = unpadded(text);
    if text.bytes().all(|b| b.is_ascii_digit()) { text.parse().ok() } else { None }
}
