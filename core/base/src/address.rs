//! Reads and writes an http or https address as .NET's `Uri` does. Links are compared as text, and the lists on the disk
//! have those of C#, so each has to come out letter for letter the same. The `url` crate follows browsers, which is
//! another set of rules: it writes "пример.рф" in its xn-- form.

use std::fmt::Write;
use std::net::Ipv6Addr;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

pub(crate) struct Address {
    /// `Uri.AbsoluteUri`
    pub absolute: String,
    pub host: String,
    /// With its question mark, or empty.
    pub query: String,
    pub has_user: bool,
}

/// None for what is no address, and for one that is not http or https.
pub(crate) fn read(text: &str) -> Option<Address> {
    let text = text.trim_matches([' ', '\t', '\r', '\n']);
    let (scheme, rest) = text.split_once(':')?;
    let (scheme, usual_port) = match () {
        () if scheme.eq_ignore_ascii_case("https") => ("https", 443),
        () if scheme.eq_ignore_ascii_case("http") => ("http", 80),
        () => return None,
    };
    let rest = rest.strip_prefix(['/', '\\'])?.strip_prefix(['/', '\\'])?;

    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    // .NET does not look at the last sign, so one that ends in "@" has no user.
    let (user, rest) = match rest[..end].find('@').filter(|at| at + 1 < rest.len()) {
        Some(at) => (Some(&rest[..at]), &rest[at + 1..]),
        None => (None, rest),
    };
    let (host, rest) = read_host(rest)?;
    let (port, rest) = match rest.strip_prefix(':') {
        Some(rest) => {
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            (read_port(&rest[..end])?, &rest[end..])
        }
        None => (None, rest),
    };
    if rest.starts_with('\\') {
        return None;
    }

    let (rest, fragment) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
    let (path, query) = rest.split_at(rest.find('?').unwrap_or(rest.len()));

    let mut absolute = format!("{scheme}://");
    if let Some(user) = user {
        escape(user, &mut absolute);
        absolute.push('@');
    }
    absolute.push_str(&host);
    if let Some(port) = port.filter(|port| *port != usual_port) {
        let _ = write!(absolute, ":{port}");
    }
    let mut whole_path = String::with_capacity(path.len());
    escape(&path.replace('\\', "/"), &mut whole_path);
    push_path(&whole_path, &mut absolute);
    let start = absolute.len();
    escape(query, &mut absolute);
    let query = absolute[start..].to_owned();
    escape(fragment, &mut absolute);
    Some(Address { absolute, host, query, has_user: user.is_some_and(|user| !user.is_empty()) })
}

fn read_port(digits: &str) -> Option<Option<u16>> {
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = if digits.is_empty() { return Some(None) } else { digits.trim_start_matches('0') };
    if digits.is_empty() { Some(Some(0)) } else { digits.parse().ok().map(Some) }
}

/// The host as it is written into the address, and what comes behind it.
fn read_host(text: &str) -> Option<(String, &str)> {
    if let Some(inside) = text.strip_prefix('[') {
        let (address, rest) = inside.split_once(']')?;
        return Some((format!("[{}]", write_v6(read_v6(address)?)), rest));
    }
    let end = text.find(['/', '?', '#', ':']).unwrap_or(text.len());
    let (host, rest) = text.split_at(end);
    if let Some(number) = read_v4(host) {
        return Some((std::net::Ipv4Addr::from(number).to_string(), rest));
    }
    let is_domain = is_domain(host);
    if !is_domain && !is_network_name(host) {
        return None;
    }
    if host.is_ascii() {
        return Some((host.to_ascii_lowercase(), rest));
    }
    // Signs that turn the reading direction around are taken out.
    let turns = |letter: &char| matches!(letter, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}');
    let host = if is_domain { host.chars().filter(|letter| !turns(letter)).nfc().collect() } else { host.to_owned() };
    Some((if host.bytes().any(|b| b.is_ascii_uppercase()) { crate::text::lower(&host) } else { host }, rest))
}

fn is_domain(host: &str) -> bool {
    if !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_') || c >= '\u{A0}') {
        return false;
    }
    let mut rest = host;
    loop {
        let dot = rest.char_indices().find(|(_, c)| matches!(c, '.' | '\u{3002}' | '\u{FF0E}' | '\u{FF61}'));
        let label = &rest[..dot.map_or(rest.len(), |(at, _)| at)];
        if !label.starts_with(|c: char| c.is_ascii_alphanumeric() || c >= '\u{A0}') {
            return false;
        }
        // What it comes to about when it is written in ASCII.
        let more = if label.is_ascii() { 0 } else { 4 + label.encode_utf16().filter(|unit| *unit > 0xFF).count() };
        if crate::text::length(label) + more > 63 {
            return false;
        }
        match dot {
            None => return true,
            Some((at, dot)) => rest = &rest[at + dot.len_utf8()..],
        }
        if rest.is_empty() {
            return true;
        }
    }
}

/// The name of a computer in a Windows network, which .NET also takes: "_a.example".
fn is_network_name(host: &str) -> bool {
    use GeneralCategory::*;
    // Those that .NET needs two units for are no letters to it here.
    let is_letter = |c: char| {
        c.is_ascii_alphabetic()
            || !c.is_ascii()
                && c <= '\u{FFFF}'
                && matches!(
                    get_general_category(c),
                    UppercaseLetter | LowercaseLetter | TitlecaseLetter | ModifierLetter | OtherLetter
                )
    };
    let good = |c: char| c == '-' || c == '_' || c.is_ascii_digit() || is_letter(c);
    let host_length = crate::text::length(host);
    let mut parts = host.strip_suffix('.').unwrap_or(host).split('.');
    let first = parts.next().unwrap_or("");
    host_length <= 256
        && first.chars().all(good)
        && first.contains(|c: char| !c.is_ascii_digit())
        && parts
            .enumerate()
            .all(|(at, part)| !part.is_empty() && part.chars().all(good) && (at == 0 || !part.starts_with(['-', '_'])))
}

/// One to four numbers, each in tens, eights (010) or sixteens (0xA). The last one fills what is left.
fn read_v4(host: &str) -> Option<u32> {
    let parts: Vec<&str> = host.split('.').collect();
    let (last, before) = parts.split_last()?;
    if before.len() > 3 {
        return None;
    }
    let number = |part: &str| {
        let (digits, base) = match part.strip_prefix('0') {
            Some(rest) if rest.starts_with(['x', 'X']) => (&rest[1..], 16),
            Some(rest) if !rest.is_empty() => (rest, 8),
            _ => (part, 10),
        };
        let is_number = !digits.is_empty() && digits.chars().all(|digit| digit.is_digit(base));
        if is_number { u32::from_str_radix(digits, base).ok() } else { None }
    };
    let mut all = 0;
    for (at, part) in before.iter().enumerate() {
        all |= number(part).filter(|number| *number < 256)? << (24 - 8 * at);
    }
    let rest = number(last)?;
    (u64::from(rest) < 1 << (32 - 8 * before.len())).then_some(all | rest)
}

/// Which network card is meant (%4) and how much of it counts (/64) may stand behind it. Neither is kept.
fn read_v6(text: &str) -> Option<Ipv6Addr> {
    let (address, behind) = text.split_at(text.find(['%', '/']).unwrap_or(text.len()));
    if let Some((_, count)) = behind.split_once('/') {
        let count = count.split('%').next().unwrap_or("");
        if address == "::" || !matches!(count.len(), 1 | 2) || !count.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    address.parse().ok().or_else(|| {
        // Here "::" may also stand for a single zero.
        let (before, after) =
            address.split_once("::").filter(|(_, after)| !after.starts_with(':') && !after.contains("::"))?;
        let zero = [before, "0", after].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>();
        zero.join(":").parse().ok()
    })
}

fn write_v6(address: Ipv6Addr) -> String {
    let parts = address.segments();
    let has_v4 = match parts {
        [0, 0, 0, 0, 0, 0 | 0xFFFF, high, _] => high != 0,
        [0, 0, 0, 0, 0xFFFF, 0, high, _] => high != 0,
        [_, _, _, _, 0, 0x5EFE, _, _] => true,
        _ => false,
    };
    let count = if has_v4 { 6 } else { 8 };
    // The longest row of zeros is left out, when it has more than one.
    let (mut start, mut length) = (0, 1);
    for from in 0..count {
        let zeros = parts[from..count].iter().take_while(|part| **part == 0).count();
        if zeros > length {
            (start, length) = (from, zeros);
        }
    }
    let mut to = String::new();
    let mut at = 0;
    while at < count {
        if length > 1 && at == start {
            to.push_str("::");
            at += length;
            continue;
        }
        if !to.is_empty() && !to.ends_with(':') {
            to.push(':');
        }
        let _ = write!(to, "{:x}", parts[at]);
        at += 1;
    }
    if has_v4 {
        if !to.ends_with(':') {
            to.push(':');
        }
        let [.., a, b, c, d] = address.octets();
        let _ = write!(to, "{a}.{b}.{c}.{d}");
    }
    to
}

/// Takes the "." and ".." out of a path.
fn push_path(path: &str, to: &mut String) {
    let mut kept: Vec<&str> = Vec::new();
    let mut ends_open = true;
    // Only an address in [] can have a path right behind it, and .NET drops dots there.
    let path = match path.strip_prefix('/') {
        Some(path) => path,
        None => {
            let first = path.split('/').next().unwrap_or("");
            let has_dots = !first.is_empty() && first.bytes().all(|b| b == b'.');
            if has_dots { path[first.len()..].strip_prefix('/').unwrap_or(".") } else { path }
        }
    };
    for part in path.split('/') {
        ends_open = matches!(part, "." | "..");
        match part {
            "." => {}
            ".." => drop(kept.pop()),
            part => kept.push(part),
        }
    }
    for part in &kept {
        to.push('/');
        to.push_str(part);
    }
    if ends_open {
        to.push('/');
    }
}

/// Everything that may not stand in an address by itself as %XX, and what does not need that as it is.
fn escape(text: &str, to: &mut String) {
    let plain;
    let text = if text.contains('%') {
        plain = without_needless_codes(text);
        &plain
    } else {
        text
    };
    for (at, byte) in text.bytes().enumerate() {
        let is_plain = byte.is_ascii_alphanumeric()
            || b"-._~!$&'()*+,;=:@/?#[]".contains(&byte)
            || byte == b'%' && coded(text, at).is_some();
        if is_plain { to.push(char::from(byte)) } else { push_coded(byte, to) }
    }
}

/// The byte that %XX stands for.
fn coded(text: &str, at: usize) -> Option<u8> {
    let [b'%', high, low] = text.as_bytes().get(at..at + 3)? else { return None };
    let digit = |digit: &u8| char::from(*digit).to_digit(16);
    Some((digit(high)? * 16 + digit(low)?) as u8)
}

/// %41 is A. Codes of other letters get capitals, and what is none of these stays as it was.
fn without_needless_codes(text: &str) -> String {
    let mut to = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(letter) = text[at..].chars().next() {
        if letter != '%' {
            to.push(letter);
            at += letter.len_utf8();
            continue;
        }
        match coded(text, at) {
            Some(byte) if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) => {
                to.push(char::from(byte));
                at += 3;
            }
            Some(byte) if byte.is_ascii() => {
                to.push_str(&text[at..at + 3]);
                at += 3;
            }
            Some(_) => {
                let row = (0..).map_while(|step| coded(text, at + 3 * step).filter(|byte| !byte.is_ascii()));
                for chunk in row.collect::<Vec<u8>>().utf8_chunks() {
                    chunk.valid().bytes().for_each(|byte| push_coded(byte, &mut to));
                    at += 3 * chunk.valid().len();
                    let bad = 3 * chunk.invalid().len();
                    to.push_str(&text[at..at + bad]);
                    at += bad;
                }
            }
            None => {
                // .NET takes the two behind it along without a look, and counts in halves of an emoji.
                to.push('%');
                at += 1;
                let mut behind = text[at..].chars();
                let (first, second) = (behind.next(), behind.next());
                match (first, second) {
                    (Some(first), _) if first.len_utf16() == 2 => {
                        to.push(first);
                        at += first.len_utf8();
                    }
                    (Some(first), Some(second)) => {
                        to.push(first);
                        if second.len_utf16() == 2 {
                            to.push_str("\u{FFFD}\u{FFFD}")
                        } else {
                            to.push(second)
                        }
                        at += first.len_utf8() + second.len_utf8();
                    }
                    _ => {}
                }
            }
        }
    }
    to
}

fn push_coded(byte: u8, to: &mut String) {
    let _ = write!(to, "%{byte:02X}");
}
