//! Options that somebody passes on to yt-dlp. A list of what may, not of what may not: yt-dlp gets new options every
//! month. Left out on purpose is what OddDownloader does by itself (names, folders, what is printed), what starts other
//! programs or reads other settings, signs in with a password, or hides who is downloading.

use crate::{Wrong, wrong};

/// The option, and how many values it takes.
pub const KNOWN: &[(&str, usize)] = &[
    ("--format", 1),
    ("--format-sort", 1),
    ("--prefer-free-formats", 0),
    ("--check-formats", 0),
    ("--video-multistreams", 0),
    ("--audio-multistreams", 0),
    ("--merge-output-format", 1),
    ("--remux-video", 1),
    ("--recode-video", 1),
    ("--audio-quality", 1),
    ("--postprocessor-args", 1),
    ("--sponsorblock-remove", 1),
    ("--sponsorblock-mark", 1),
    ("--remove-chapters", 1),
    ("--force-keyframes-at-cuts", 0),
    ("--write-subs", 0),
    ("--write-auto-subs", 0),
    ("--embed-subs", 0),
    ("--sub-langs", 1),
    ("--sub-format", 1),
    ("--convert-subs", 1),
    ("--parse-metadata", 1),
    ("--replace-in-metadata", 3),
    ("--convert-thumbnails", 1),
    ("--embed-info-json", 0),
    ("--concurrent-fragments", 1),
    ("--retries", 1),
    ("--fragment-retries", 1),
    ("--extractor-retries", 1),
    ("--retry-sleep", 1),
    ("--throttled-rate", 1),
    ("--buffer-size", 1),
    ("--http-chunk-size", 1),
    ("--socket-timeout", 1),
    ("--sleep-requests", 1),
    ("--sleep-interval", 1),
    ("--max-sleep-interval", 1),
    ("--sleep-subtitles", 1),
    ("--min-filesize", 1),
    ("--max-filesize", 1),
    ("--abort-on-unavailable-fragments", 0),
    ("--force-ipv4", 0),
    ("--force-ipv6", 0),
    ("--referer", 1),
    ("--extractor-args", 1),
];

const SHORT: [(&str, &str); 6] = [
    ("-f", "--format"),
    ("-S", "--format-sort"),
    ("-N", "--concurrent-fragments"),
    ("-R", "--retries"),
    ("-4", "--force-ipv4"),
    ("-6", "--force-ipv6"),
];

/// The same for one line of text, as it is typed into a terminal: spaces separate, and quotes keep together.
pub fn try_read(text: &str) -> Result<Vec<String>, Wrong> {
    read(&split(text)?)
}

fn split(text: &str) -> Result<Vec<String>, Wrong> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quote, mut is_word) = (None, false);
    for letter in text.chars() {
        match quote {
            Some(end) if letter == end => quote = None,
            Some(_) => word.push(letter),
            None if matches!(letter, '"' | '\'') => (quote, is_word) = (Some(letter), true),
            None if letter.is_whitespace() => {
                if is_word {
                    words.push(std::mem::take(&mut word));
                    is_word = false;
                }
            }
            None => {
                word.push(letter);
                is_word = true;
            }
        }
    }
    if let Some(quote) = quote {
        return wrong(format!("A {quote} is missing at the end."));
    }
    if is_word {
        words.push(word);
    }
    Ok(words)
}

/// The options as yt-dlp gets them, or which one can't be passed on.
pub fn read<T: AsRef<str>>(typed: &[T]) -> Result<Vec<String>, Wrong> {
    let mut args = Vec::new();
    let mut typed = typed.iter().map(AsRef::as_ref);
    while let Some(option) = typed.next() {
        let (name, value) = match option.split_once('=') {
            Some((name, value)) if option.starts_with("--") => (name, Some(value)),
            _ => (option, None),
        };
        let name = SHORT.iter().find(|(short, _)| *short == name).map_or(name, |(_, long)| long);
        let Some((_, values)) = KNOWN.iter().find(|(known, _)| *known == name) else {
            return wrong(if name.starts_with('-') {
                format!("{name} can't be passed on to yt-dlp.")
            } else {
                format!("\"{name}\" is no option of yt-dlp.")
            });
        };
        if value.is_some() && *values != 1 {
            return wrong(format!("{name} can't be written with \"=\"."));
        }
        args.push(name.to_owned());
        for _ in 0..*values {
            let Some(value) = value.or_else(|| typed.next()) else {
                return wrong(format!("{name} needs something after it."));
            };
            args.push(value.to_owned());
        }
    }
    Ok(args)
}
