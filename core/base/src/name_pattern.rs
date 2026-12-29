//! How files are named: "{author} - {title}". A "/" makes a folder. What a video does not have is left out, with the
//! line or the brackets around it.

use crate::text::{contains, length, lower};
use crate::{file_names, moment};

/// What the name of a file can be made of.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NameParts {
    pub title: String,
    pub author: String,
    /// The day it was put on the site, as 20261224, or empty.
    pub date: String,
    pub site: String,
    pub id: String,
    pub quality: String,
    pub playlist: String,
    /// Its place in the playlist with zeros in front, or empty.
    pub number: String,
}

pub const USUAL: &str = "{title}";
pub const LONGEST: usize = 200;

/// What can be in the braces.
pub const NAMES: [&str; 8] = ["title", "author", "date", "site", "quality", "id", "number", "playlist"];

/// Text, and what is in braces with them around it.
enum Piece<'a> {
    Text(&'a str),
    Part(&'a str),
}

fn pieces(pattern: &str) -> Vec<Piece<'_>> {
    let mut all = Vec::new();
    let mut rest = pattern;
    // Of "{a{b}" only "{b}" is a part.
    while let Some(end) = rest.find('{').and_then(|start| rest[start..].find('}').map(|end| start + end)) {
        let start = rest[..end].rfind('{').unwrap_or(0);
        all.push(Piece::Text(&rest[..start]));
        all.push(Piece::Part(&rest[start..=end]));
        rest = &rest[end + 1..];
    }
    all.push(Piece::Text(rest));
    all
}

fn name(part: &str) -> String {
    lower(part.trim_matches(['{', '}']).trim())
}

/// What is wrong with a pattern, as a sentence, or None.
pub fn check(pattern: &str) -> Option<String> {
    if pattern.trim().is_empty() {
        return Some("The name needs something in it, such as {title}.".to_owned());
    }
    if length(pattern) > LONGEST {
        return Some("This is too long for a name.".to_owned());
    }
    let pieces = pieces(pattern);
    for piece in &pieces {
        if let Piece::Part(part) = piece
            && !NAMES.contains(&&*name(part))
        {
            return Some(format!("There is no {part}."));
        }
    }
    if pieces.iter().any(|piece| matches!(piece, Piece::Text(text) if text.contains(['{', '}']))) {
        return Some("A { needs a } after it.".to_owned());
    }
    // Without one of these, every file has the same name.
    let is_good = uses(pattern, "title") || uses(pattern, "id");
    (!is_good).then(|| "The name needs {title} or {id} in it.".to_owned())
}

pub fn uses(pattern: &str, name: &str) -> bool {
    contains(pattern, &format!("{{{name}}}"))
}

/// The folders below the one that was chosen, and the name without its end.
pub fn make(pattern: &str, parts: &NameParts) -> (Vec<String>, String) {
    let pattern = if check(pattern).is_some() { USUAL } else { pattern };
    let mut filled: Vec<String> = pattern.split(['/', '\\']).map(|piece| fill(piece, parts)).collect();
    let last = filled.pop().unwrap_or_default();
    let folders = filled.iter().filter(|folder| !folder.is_empty()).take(6);
    (
        folders.map(|folder| file_names::from_with(folder, "Videos", 100)).collect(),
        file_names::from(&last, title(parts)),
    )
}

fn title(parts: &NameParts) -> &str {
    if parts.title.is_empty() { &parts.id } else { &parts.title }
}

fn fill(piece: &str, parts: &NameParts) -> String {
    let mut text = String::new();
    for piece in pieces(piece) {
        match piece {
            Piece::Text(plain) => text.push_str(plain),
            Piece::Part(part) => match &*name(part) {
                "title" => text.push_str(title(parts)),
                "author" => text.push_str(&parts.author),
                "date" => text.push_str(&day(&parts.date)),
                "site" => text.push_str(&parts.site),
                "quality" => text.push_str(&parts.quality),
                "id" => text.push_str(&parts.id),
                "number" => text.push_str(&parts.number),
                _ => text.push_str(&parts.playlist),
            },
        }
    }
    let text = without_double_lines(&without_empty_brackets(&text));
    without_loose_ends(&text).trim().to_owned()
}

/// Brackets with nothing or only white space in them go.
fn without_empty_brackets(text: &str) -> String {
    let mut to = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['(', '[']) {
        let end = if rest.as_bytes()[at] == b'(' { ')' } else { ']' };
        let behind = rest[at + 1..].trim_start().strip_prefix(end);
        to.push_str(&rest[..at + usize::from(behind.is_none())]);
        rest = behind.unwrap_or(&rest[at + 1..]);
    }
    to + rest
}

/// Of " - - - " one line stays.
fn without_double_lines(text: &str) -> String {
    let mut to = String::with_capacity(text.len());
    let mut copied = 0;
    let mut before = [None, None];
    for (at, letter) in text.char_indices() {
        if at < copied {
            continue;
        }
        if let [Some(space), Some('-')] = before
            && char::is_whitespace(space)
        {
            // Every further line with white space on both sides.
            let mut end = at;
            while let Some(next) = text[end..].trim_start().strip_prefix('-')
                && text[end..].starts_with(char::is_whitespace)
                && next.starts_with(char::is_whitespace)
            {
                end = text.len() - next.len();
            }
            if end > at {
                to.push_str(&text[copied..at]);
                copied = end;
            }
        }
        before = [before[1], Some(letter)];
        if at < copied {
            before = [Some(' '), Some('-')];
        }
    }
    to + &text[copied..]
}

/// Lines and points at the start and the end that separate nothing.
fn without_loose_ends(text: &str) -> &str {
    let mut text = text;
    while let Some(rest) = text.trim_start().strip_prefix(['-', '_', '.', ','])
        && rest.starts_with(char::is_whitespace)
    {
        text = rest.trim_start();
    }
    while let Some(rest) = text.trim_end().strip_suffix(['-', '_', ','])
        && rest.ends_with(char::is_whitespace)
    {
        text = rest.trim_end();
    }
    text
}

/// 20261224 as 2026-12-24, and nothing for what is no day.
fn day(date: &str) -> String {
    let digits = date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit());
    let number = |from: usize, to: usize| date[from..to].parse().unwrap_or(0);
    if digits && moment::is_date(number(0, 4), number(4, 6), number(6, 8)) {
        format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..])
    } else {
        String::new()
    }
}
