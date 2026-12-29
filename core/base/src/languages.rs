//! Languages as people write them: "en", "pt-BR", "German", "Deutsch". A table, because the command line has no other
//! names.

use crate::text::{distinct, length, same};

/// The code, and then what it is called.
const NAMES: &[&str] = &[
    "ar Arabic العربية",
    "bg Bulgarian Български",
    "bn Bengali বাংলা",
    "ca Catalan Català",
    "cs Czech Čeština",
    "da Danish Dansk",
    "de German Deutsch",
    "el Greek Ελληνικά",
    "en English",
    "es Spanish Español",
    "et Estonian Eesti",
    "fa Persian Farsi فارسی",
    "fi Finnish Suomi",
    "fil Filipino",
    "fr French Français",
    "he Hebrew עברית",
    "hi Hindi हिन्दी",
    "hr Croatian Hrvatski",
    "hu Hungarian Magyar",
    "id Indonesian",
    "it Italian Italiano",
    "ja Japanese 日本語",
    "ko Korean 한국어",
    "lt Lithuanian Lietuvių",
    "lv Latvian Latviešu",
    "ms Malay Melayu",
    "nl Dutch Nederlands",
    "no Norwegian Norsk",
    "pl Polish Polski",
    "pt Portuguese Português",
    "ro Romanian Română",
    "ru Russian Русский",
    "sk Slovak Slovenčina",
    "sl Slovenian Slovenščina",
    "sr Serbian Српски",
    "sv Swedish Svenska",
    "sw Swahili Kiswahili",
    "ta Tamil தமிழ்",
    "te Telugu తెలుగు",
    "th Thai ไทย",
    "tr Turkish Türkçe",
    "uk Ukrainian Українська",
    "ur Urdu اردو",
    "vi Vietnamese",
    "zh Chinese 中文",
];

/// The code of one language, or None for what is none. A code has 2 or 3 letters, and can go on after a hyphen.
pub fn read(text: &str) -> Option<String> {
    let text = text.trim();
    for line in NAMES {
        let mut words = line.split(' ');
        let code = words.next().unwrap_or("");
        if words.any(|name| same(name, text)) {
            return Some(code.to_owned());
        }
    }
    let mut parts = text.split('-');
    let first = parts.next().unwrap_or("");
    let is_code = length(text) <= 12
        && matches!(first.len(), 2 | 3)
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|part| (2..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric()));
    is_code.then(|| text.to_owned())
}

/// "en, German" as codes, and what is none of them.
pub fn read_all(text: &str) -> (Vec<String>, Vec<String>) {
    let parts = || text.split([',', ' ', ';']).map(str::trim).filter(|part| !part.is_empty());
    let mut codes = distinct(parts().filter_map(read));
    codes.truncate(10);
    (codes, parts().filter(|part| read(part).is_none()).map(str::to_owned).collect())
}
