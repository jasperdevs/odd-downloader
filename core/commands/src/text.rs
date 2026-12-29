//! Text as .NET sees it: its length and its letters are those of UTF-16.

/// What `Environment.NewLine` is.
pub const NEW_LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

pub fn length(text: &str) -> usize {
    if text.is_ascii() { text.len() } else { text.encode_utf16().count() }
}

pub fn spaces(count: usize) -> String {
    " ".repeat(count)
}

/// `ToUpperInvariant`: one letter for one letter, so ß stays. These two would become ASCII, and .NET leaves them too.
fn upper_one(letter: char) -> char {
    let mut all = letter.to_uppercase();
    match (all.next(), all.next()) {
        (Some(one), None) if letter != 'ı' && letter != 'ſ' => one,
        _ => letter,
    }
}

/// To compare or to sort without looking at large and small letters.
pub fn upper(text: &str) -> Vec<u16> {
    let mut to = Vec::with_capacity(text.len());
    for letter in text.chars() {
        to.extend_from_slice(upper_one(letter).encode_utf16(&mut [0; 2]));
    }
    to
}

pub fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || (!(a.is_ascii() && b.is_ascii()) && upper(a) == upper(b))
}

/// What a `StreamReader` makes of it: UTF-8, unless the first bytes say something else.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |bytes: &[u8], from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.chunks(2).map(|two| two.try_into().map_or(0xfffd, from)).collect();
        String::from_utf16_lossy(&units)
    };
    let wider = |bytes: &[u8], from: fn([u8; 4]) -> u32| {
        let one = |four: &[u8]| four.try_into().ok().and_then(|four| char::from_u32(from(four))).unwrap_or('\u{fffd}');
        bytes.chunks(4).map(one).collect()
    };
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xff, 0xfe, 0, 0, rest @ ..] => wider(rest, u32::from_le_bytes),
        [0, 0, 0xfe, 0xff, rest @ ..] => wider(rest, u32::from_be_bytes),
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Like `ReadLine` until the end: a line ends with `\n`, `\r`, or both.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut left = text;
    std::iter::from_fn(move || {
        if left.is_empty() {
            return None;
        }
        let end = left.find(['\r', '\n']).unwrap_or(left.len());
        let (line, rest) = left.split_at(end);
        left = rest.strip_prefix("\r\n").or_else(|| rest.get(1..)).unwrap_or("");
        Some(line)
    })
}
