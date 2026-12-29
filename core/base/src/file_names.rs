//! Makes a file name out of any title, one that Windows, macOS and Linux all take.

use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::{UnicodeNormalization, is_nfc};
use unicode_segmentation::UnicodeSegmentation;

/// Most systems stop at 255 bytes. This leaves room for a number, an extension and a sync program's additions.
pub const LONGEST_BYTES: usize = 180;

const RESERVED: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

pub fn from(title: &str, fallback: &str) -> String {
    from_with(title, fallback, LONGEST_BYTES)
}

pub fn from_with(title: &str, fallback: &str, longest_bytes: usize) -> String {
    let whole = if is_nfc(title) { title.to_owned() } else { title.nfc().collect() };
    let mut name = String::with_capacity(whole.len() + 1);
    let mut space = false;
    let mut letters = whole.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter.is_whitespace() {
            space = true;
            continue;
        }
        if is_invisible(letter) {
            continue;
        }
        if space && !name.is_empty() {
            name.push(' ');
        }
        space = false;
        match letter {
            // "At 5:44" is a time.
            ':' if name.ends_with(|c: char| c.is_ascii_digit()) && letters.peek().is_some_and(char::is_ascii_digit) => {
                name.push('.');
            }
            ':' => name.push_str(" -"),
            '"' => name.push('\''),
            '/' | '\\' | '|' => name.push('-'),
            '<' => name.push('('),
            '>' => name.push(')'),
            '?' | '*' => {}
            other => name.push(other),
        }
    }

    let name = name.replace("  ", " ").replace(" - -", " -");
    let mut text = cut(&name, longest_bytes).trim_matches([' ', '.', '-']).to_owned();
    if text.is_empty() {
        let has_other = !fallback.is_empty() && fallback != title;
        text = if has_other { from_with(fallback, "", longest_bytes) } else { "Video".to_owned() };
    }
    if is_reserved(text.split('.').next().unwrap_or("").trim_end()) {
        text.insert(0, '_');
    }
    text
}

/// Control characters, and the invisible ones that can turn the reading direction around: "gpj.exe" for "exe.jpg".
fn is_invisible(letter: char) -> bool {
    use GeneralCategory::{Control, PrivateUse, Unassigned};
    match letter {
        ' '..='~' => false,
        '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{FEFF}' => true,
        '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => true,
        _ => matches!(get_general_category(letter), Control | PrivateUse | Unassigned),
    }
}

fn is_reserved(stem: &str) -> bool {
    let is = |name: &&str| stem.eq_ignore_ascii_case(name);
    let is_port = |start: &str| {
        let number = stem.get(..3).filter(|begin| begin.eq_ignore_ascii_case(start)).map(|_| stem[3..].chars());
        number.is_some_and(|mut n| matches!((n.next(), n.next()), (Some('0'..='9' | '¹' | '²' | '³'), None)))
    };
    RESERVED.iter().any(is) || is_port("COM") || is_port("LPT")
}

pub fn with_number(name: &str, number: i32) -> String {
    let ending = format!(" ({number})");
    format!("{}{ending}", cut(name, LONGEST_BYTES + 8 - ending.len()).trim_end())
}

/// Cuts between whole characters as people see them, so that no emoji or accent is torn apart.
pub(crate) fn cut(text: &str, bytes: usize) -> String {
    if text.len() <= bytes {
        return text.to_owned();
    }
    let mut used = 0;
    for letter in text.graphemes(true).flat_map(as_dot_net) {
        if used + letter.len() + 3 > bytes {
            break;
        }
        used += letter.len();
    }
    format!("{}…", text[..used].trim_end())
}

/// Newer rules for Hindi and its neighbours keep "क्षि" together. .NET parts it after the second sign.
fn as_dot_net(letter: &str) -> impl Iterator<Item = &str> {
    let mut rest = letter;
    std::iter::from_fn(move || {
        let mut before = None;
        for (at, one) in rest.char_indices() {
            let is_indic = matches!(one, '\u{900}'..='\u{10FF}' | '\u{1200}'..='\u{1FFF}' | '\u{A980}'..='\u{ABFF}' | '\u{10A00}'..='\u{11FFF}');
            if is_indic && is_first(one) && before.is_some_and(|before| !holds_next(before)) {
                let first;
                (first, rest) = rest.split_at(at);
                return Some(first);
            }
            before = Some(one);
        }
        (!rest.is_empty()).then(|| std::mem::take(&mut rest))
    })
}

/// Whether two signs stay together as one letter.
fn is_one(pair: [char; 2]) -> bool {
    String::from_iter(pair).graphemes(true).nth(1).is_none()
}

/// True for a letter, and not for a sign that belongs to the letter before it.
fn is_first(sign: char) -> bool {
    !is_one(['a', sign])
}

/// True for the few signs that belong to the letter after them.
fn holds_next(sign: char) -> bool {
    is_one([sign, 'a'])
}
