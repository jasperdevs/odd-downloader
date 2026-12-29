//! Finds the links in pasted or dropped text. Only what is plainly a web address gets to yt-dlp.

use crate::address;
use crate::text::{length, starts_with};
use std::borrow::Cow;
use std::collections::HashSet;

/// More than this in one paste is a mistake, not a wish.
pub const MOST: usize = 500;
const LONGEST_LINK: usize = 4096;

/// Every link in the text, in order, each one once.
pub fn find(text: &str) -> Vec<String> {
    let text = with_whole_file_names(text);
    let mut found = Found::default();
    let mut rest = 0;
    while let Some((start, end)) = next_link(&text, rest) {
        if let Some(link) = try_clean(&text[start..end])
            && !found.add(link)
        {
            return found.links;
        }
        rest = end;
    }
    if !found.links.is_empty() {
        return found.links;
    }

    // "example.com/watch?v=1" without the https:// in front, one per line.
    for line in text.split('\n').map(str::trim) {
        if !line.is_empty()
            && length(line) <= LONGEST_LINK
            && is_bare_address(line)
            && let Some(link) = try_clean(&format!("https://{line}"))
            && !found.add(link)
        {
            break;
        }
    }
    found.links
}

#[derive(Default)]
struct Found {
    links: Vec<String>,
    seen: HashSet<String>,
}

impl Found {
    /// False when there are enough.
    fn add(&mut self, link: String) -> bool {
        if self.seen.insert(link.clone()) {
            self.links.push(link);
        }
        self.links.len() < MOST
    }
}

/// How long "http://" or "https://" is at the start of this, or None.
fn scheme(text: &str) -> Option<usize> {
    ["https://", "http://"].iter().find(|scheme| starts_with(text, scheme)).map(|scheme| scheme.len())
}

fn ends_link(letter: char) -> bool {
    letter.is_whitespace() || matches!(letter, '\0'..='\u{1F}' | '<' | '>' | '"' | '`')
}

/// An apostrophe can be part of an address. It only ends one that begins after an apostrophe too, as in the source of a
/// page.
fn next_link(text: &str, from: usize) -> Option<(usize, usize)> {
    let mut at = from;
    loop {
        at += text[at..].find(['h', 'H'])?;
        if let Some(skip) = scheme(&text[at..]) {
            let body = &text[at + skip..];
            let end = body.find(ends_link).unwrap_or(body.len());
            let quoted = if text[..at].ends_with('\'') { body[..end].find('\'').unwrap_or(end) } else { end };
            let end = if quoted > 0 { quoted } else { end };
            if end > 0 {
                return Some((at, at + skip + end));
            }
        }
        at += 1;
    }
}

/// The address of a file with real spaces in its name, on a line of its own, gets them as %20.
fn with_whole_file_names(text: &str) -> Cow<'_, str> {
    let mut to = String::new();
    let mut copied = 0;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content).trim_end_matches([' ', '\t']);
        if is_file_address(content) {
            to.push_str(&text[copied..start]);
            to.push_str(&content.replace(' ', "%20"));
            copied = start + content.len();
        }
        start += line.len();
    }
    if copied == 0 { text.into() } else { (to + &text[copied..]).into() }
}

fn is_file_address(line: &str) -> bool {
    const ENDS: [&str; 13] =
        ["mp4", "mkv", "webm", "mov", "m4v", "avi", "mp3", "m4a", "opus", "ogg", "flac", "wav", "m3u8"];
    let line = line.trim_start_matches([' ', '\t']);
    let Some(address) = scheme(line).map(|skip| &line[skip..]) else { return false };
    let Some((folder, name)) = address.rsplit_once('/') else { return false };
    let Some((name, end)) = name.rsplit_once('.') else { return false };
    !folder.is_empty()
        && !folder.contains(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
        && name.contains(' ')
        && !name.contains(['\r', '<', '>', '"', ':', '?', '#'])
        && ENDS.iter().any(|known| end.chars().map(kelvin).eq(known.chars()))
}

/// To the patterns of .NET the sign for kelvin is a k, when case does not matter.
fn kelvin(letter: char) -> char {
    if letter == '\u{212A}' { 'k' } else { letter.to_ascii_lowercase() }
}

/// "example.com" or "www.example.com/a", and nothing else.
fn is_bare_address(line: &str) -> bool {
    let end = line.find(['/', '?', '#']).unwrap_or(line.len());
    if line[end..].contains(char::is_whitespace) {
        return false;
    }
    let is_letter = |c: char| kelvin(c).is_ascii_lowercase();
    let is_label = |label: &str| {
        let good = |c: char| is_letter(c) || c.is_ascii_digit();
        (1..=63).contains(&label.chars().count())
            && label.chars().all(|c| good(c) || c == '-')
            && label.starts_with(good)
            && label.ends_with(good)
    };
    let Some((labels, last)) = line[..end].rsplit_once('.') else { return false };
    labels.split('.').all(is_label) && (2..=24).contains(&last.chars().count()) && last.chars().all(is_letter)
}

/// The address as it is used from here on, for an http or https address with a host. Everything else is refused: yt-dlp
/// also understands "ytsearch:", file paths and its own options, and none of those may come from a paste.
pub fn try_clean(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut text = raw.trim_end_matches(['.', ',', ';', ')', ']', '}', '>', '!', '?', '\'', '"']);
    // A closing bracket belongs to the link when it has its opening one: .../Film_(2008)
    let count = |wanted: u8| text.bytes().filter(|byte| *byte == wanted).count();
    let with_bracket;
    if raw.ends_with(')') && count(b'(') > count(b')') {
        with_bracket = format!("{text})");
        text = &with_bracket;
    }

    if text.is_empty() || length(text) > LONGEST_LINK || text.contains(|c: char| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let address = address::read(text)?;
    (!address.host.is_empty() && !address.has_user).then_some(address.absolute)
}

/// True for a link to one video that was opened from a list, so that both can be offered.
pub fn is_video_in_list(link: &str) -> bool {
    let Some(address) = address::read(link) else { return false };
    let has = |name: &str| {
        let query = address.query.trim_start_matches('?');
        query.split('&').any(|part| part.strip_prefix(name).is_some_and(|value| !value.is_empty()))
    };
    has("list=") && (has("v=") || address.host.eq_ignore_ascii_case("youtu.be"))
}

/// The site that asks a small riddle in JavaScript before it gives out its files. Deno solves it.
pub fn needs_java_script(link: &str) -> bool {
    let Some(address) = address::read(link) else { return false };
    let host = address.host.to_ascii_lowercase();
    host == "youtu.be"
        || ["youtube.com", "youtube-nocookie.com"]
            .iter()
            .any(|site| host.strip_suffix(site).is_some_and(|before| before.is_empty() || before.ends_with('.')))
}
