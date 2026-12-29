//! All settings of the window under names that can be typed.

use crate::preferences::{is_search, languages};
use crate::{Preferences, SoundChoice, TerminalCommand, clock};
use odd_base::choices::{AudioKind, SponsorParts, VideoKind};
use odd_base::text::{lower, same};
use odd_base::yt_dlp_args::{BROWSERS, SEARCHES};
use odd_base::{Named, languages as all_languages, name_pattern, passed_on};
use std::fmt;
use std::sync::LazyLock;

pub const TERMINAL: &str = "terminal";
pub const SIGN_IN: &str = "sign-in";

/// What the command line asks of an open window to change one.
pub const SET_IN_WINDOW: &str = "set";

type Get = Box<dyn Fn(&Preferences, &dyn TerminalCommand) -> String + Send + Sync>;
type Read = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
type Put = Box<dyn Fn(&mut Preferences, &str) + Send + Sync>;

/// One setting for the command line.
pub struct SettingName {
    pub name: &'static str,
    /// What the window calls it.
    pub title: &'static str,
    /// What it can be, for the help and for a value that makes no sense.
    pub values: String,
    get: Get,
    read: Read,
    put: Put,
}

impl fmt::Debug for SettingName {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.debug_struct("SettingName").field("name", &self.name).finish_non_exhaustive()
    }
}

impl SettingName {
    /// As a person would type it. Only "terminal" asks the system.
    pub fn get(&self, settings: &Preferences, terminal: &dyn TerminalCommand) -> String {
        (self.get)(settings, terminal)
    }

    /// The value as it is saved, or None when it makes no sense.
    pub fn read(&self, typed: &str) -> Option<String> {
        (self.read)(typed)
    }

    /// Takes what [`read`](Self::read) gave. For "terminal" this only notes it down.
    pub fn put(&self, settings: &mut Preferences, value: &str) {
        (self.put)(settings, value);
    }

    /// The sentence for a value that makes no sense.
    pub fn mistake(&self, typed: &str) -> String {
        format!("{} can be {}, not \"{typed}\".", self.name, self.values)
    }
}

/// In the order in which they are shown.
pub fn all() -> &'static [SettingName] {
    static ALL: LazyLock<Vec<SettingName>> = LazyLock::new(make);
    &ALL
}

pub fn find(name: &str) -> Option<&'static SettingName> {
    all().iter().find(|one| same(one.name, name))
}

/// The sentence for a name that [`find`] does not know.
pub fn no_such(name: &str) -> String {
    let names: Vec<_> = all().iter().map(|one| one.name).collect();
    format!("There is no setting \"{name}\". There are: {}.", names.join(", "))
}

fn new(
    name: &'static str,
    title: &'static str,
    values: impl Into<String>,
    get: impl Fn(&Preferences) -> String + Send + Sync + 'static,
    read: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    put: impl Fn(&mut Preferences, &str) + Send + Sync + 'static,
) -> SettingName {
    let get = Box::new(move |s: &Preferences, _: &dyn TerminalCommand| get(s));
    SettingName { name, title, values: values.into(), get, read: Box::new(read), put: Box::new(put) }
}

fn on_off(on: bool) -> String {
    if on { "on" } else { "off" }.to_owned()
}

fn switch(
    name: &'static str,
    title: &'static str,
    get: fn(&Preferences) -> bool,
    put: fn(&mut Preferences, bool),
) -> SettingName {
    let read = |typed: &str| match &*lower(typed) {
        "on" | "true" | "yes" => Some(on_off(true)),
        "off" | "false" | "no" => Some(on_off(false)),
        _ => None,
    };
    new(name, title, "on or off", move |s| on_off(get(s)), read, move |s, value| put(s, value == "on"))
}

/// One of a few, under the names that they have in the program.
fn one<T: Named + Send + Sync>(
    name: &'static str,
    title: &'static str,
    get: fn(&Preferences) -> T,
    put: fn(&mut Preferences, T),
) -> SettingName {
    new(
        name,
        title,
        names::<T>().join(", "),
        move |s| get(s).name().to_ascii_lowercase(),
        |typed| T::find(typed).map(|one| one.name().to_ascii_lowercase()),
        move |s, value| {
            if let Some(one) = T::find(value) {
                put(s, one);
            }
        },
    )
}

fn names<T: Named>() -> Vec<String> {
    T::ALL.iter().map(|one| one.name().to_ascii_lowercase()).collect()
}

fn make() -> Vec<SettingName> {
    let searches: Vec<_> = SEARCHES.iter().map(|(name, _)| *name).collect();
    let parts: Vec<_> = name_pattern::NAMES.iter().map(|name| format!("{{{name}}}")).collect();
    let mut all = vec![
        new(
            "kind",
            "Video or audio",
            "video or audio",
            |s| if s.audio_only { "audio" } else { "video" }.to_owned(),
            |v| Some(lower(v)).filter(|v| matches!(&**v, "video" | "audio")),
            |s, v| s.audio_only = v == "audio",
        ),
        new(
            "quality",
            "Quality",
            "plays-everywhere, best, or a height such as 1080",
            |s| match s.max_height {
                Some(height) => height.to_string(),
                None => if s.any_codec { "best" } else { "plays-everywhere" }.to_owned(),
            },
            |v| {
                let word = Some(lower(v)).filter(|v| matches!(&**v, "best" | "plays-everywhere"));
                word.or_else(|| whole(v.trim_end_matches(['p', 'P']), 100, 9999))
            },
            |s, v| (s.max_height, s.any_codec) = (v.parse().ok(), v == "best"),
        ),
        new(
            "format",
            "Format",
            names::<VideoKind>().join(", ") + ", or subtitles for nothing else",
            |s| if s.only_subtitles { "subtitles".to_owned() } else { s.video.name().to_ascii_lowercase() },
            |v| Some(lower(v)).filter(|word| word == "subtitles" || VideoKind::find(v).is_some()),
            |s, v| {
                s.only_subtitles = v == "subtitles";
                if let Some(kind) = VideoKind::find(v) {
                    s.video = kind;
                }
            },
        ),
        new(
            "audio-quality",
            "Quality",
            "best, or kilobits per second from 32 to 512",
            |s| s.audio_rate.map_or("best".to_owned(), |rate| rate.to_string()),
            |v| if v == "best" { Some(v.to_owned()) } else { whole(v, 32, 512) },
            |s, v| s.audio_rate = v.parse().ok(),
        ),
        one::<AudioKind>("audio-format", "Format", |s| s.audio, |s, v| s.audio = v),
        switch("auto", "Auto", |s| s.auto, |s, on| s.auto = on),
        switch("many-links", "Many links", |s| s.many_links, |s, on| s.many_links = on),
        switch("notice-links", "Notice copied links", |s| s.notice_links, |s, on| s.notice_links = on),
        new(
            "search-site",
            "Search on",
            searches.join(" or "),
            |s| s.search_site.clone(),
            |v| is_search(v).then(|| lower(v)),
            |s, v| s.search_site = v.to_owned(),
        ),
        new(
            "folder",
            "Folder",
            "a folder, or default",
            Preferences::real_folder,
            |v| if v == "default" { Some(v.to_owned()) } else { whole_path(v) },
            |s, v| s.folder = if v == "default" { "" } else { v }.to_owned(),
        ),
        new(
            "at-once",
            "Downloads at the same time",
            "a number from 1 to 10",
            |s| s.at_once.to_string(),
            |v| whole(v, 1, 10),
            |s, v| s.at_once = v.parse().unwrap_or(s.at_once),
        ),
        new(
            "speed-limit",
            "Speed limit",
            "a size for each second such as 2MB, or off",
            |s| s.speed_limit.map_or("off".to_owned(), |limit| limit.to_string()),
            speed,
            |s, v| s.speed_limit = v.parse().ok(),
        ),
        new(
            "file-names",
            "File names",
            "a pattern of ".to_owned() + &parts.join(", "),
            |s| s.file_names.clone(),
            |v| name_pattern::check(v).is_none().then(|| v.to_owned()),
            |s, v| s.file_names = v.to_owned(),
        ),
        switch("details", "Details", |s| s.details, |s, on| s.details = on),
        switch("cover", "Cover", |s| s.cover, |s, on| s.cover = on),
        switch("chapters", "Chapters", |s| s.chapters, |s, on| s.chapters = on),
        switch("subtitles", "Subtitles", |s| s.subtitles, |s, on| s.subtitles = on),
        new(
            "subtitle-languages",
            "Languages",
            "short codes or names, such as en,German",
            |s| languages(&s.subtitle_languages).join(","),
            codes,
            |s, v| s.subtitle_languages = v.to_owned(),
        ),
        switch("subtitle-files", "Save them beside the video", |s| s.subtitle_files, |s, on| s.subtitle_files = on),
        switch("automatic-subtitles", "Also automatic ones", |s| s.auto_subtitles, |s, on| s.auto_subtitles = on),
        new(
            "sound-language",
            "Language of the sound",
            "original, or a short code such as es",
            |s| if s.sound_language.is_empty() { "original".to_owned() } else { s.sound_language.clone() },
            |v| {
                if same(v, "original") {
                    return Some("original".to_owned());
                }
                codes(v).filter(|code| !code.contains(','))
            },
            |s, v| s.sound_language = if v == "original" { "" } else { v }.to_owned(),
        ),
        one::<SponsorParts>("sponsor-parts", "Sponsor parts", |s| s.sponsors, |s, v| s.sponsors = v),
        switch("playlist-folders", "A folder for each playlist", |s| s.list_folders, |s, on| s.list_folders = on),
        new(
            SIGN_IN,
            "Use the sign-in of my browser",
            "off, ".to_owned() + &BROWSERS.join(", "),
            |s| s.sign_in_browser.clone().unwrap_or_else(|| "off".to_owned()),
            |v| (v == "off" || BROWSERS.contains(&v)).then(|| v.to_owned()),
            |s, v| s.sign_in_browser = (v != "off").then(|| v.to_owned()),
        ),
        switch(
            "daily-yt-dlp",
            "Use the daily yt-dlp when needed",
            |s| s.daily_when_needed,
            |s, on| s.daily_when_needed = on,
        ),
        new(
            "yt-dlp-options",
            "Options for yt-dlp",
            "options such as \"-N 8\", or off",
            |s| if s.yt_dlp_options.is_empty() { "off".to_owned() } else { s.yt_dlp_options.clone() },
            |v| match v.trim() {
                "off" | "" => Some("off".to_owned()),
                typed => passed_on::try_read(v).is_ok().then(|| typed.to_owned()),
            },
            |s, v| s.yt_dlp_options = if v == "off" { "" } else { v }.to_owned(),
        ),
        switch("keep-going", "Keep going when the window is closed", |s| s.keep_running, |s, on| s.keep_running = on),
        switch(
            "tell-when-done",
            "Tell me when a download is done",
            |s| s.tell_when_done,
            |s, on| s.tell_when_done = on,
        ),
        one::<SoundChoice>("sounds", "Sounds", |s| s.sounds, |s, v| s.sounds = v),
        new(
            "scale",
            "UI scale",
            "a number from 80 to 140",
            |s| ((s.ui_scale * 100.0).round_ties_even() as i32).to_string(),
            |v| whole(v.trim_end_matches(['%', ' ']), 80, 140),
            |s, v| s.ui_scale = v.parse().map_or(s.ui_scale, |scale: f64| scale / 100.0),
        ),
        switch("animations", "Disable animations", |s| !s.no_animations, |s, on| s.no_animations = !on),
        switch(
            "look-for-updates",
            "Look for updates when it starts",
            |s| s.check_for_updates,
            |s, on| s.check_for_updates = on,
        ),
        switch("show-news", "Show what's new after an update", |s| s.show_news, |s, on| s.show_news = on),
        switch(TERMINAL, "Use in the terminal", |_| false, |s, on| s.terminal = Some(on)),
    ];
    if let Some(terminal) = all.last_mut() {
        terminal.get = Box::new(|_, terminal| on_off(terminal.is_possible() && terminal.is_on()));
    }
    all
}

fn whole(text: &str, from: i64, to: i64) -> Option<String> {
    clock::number(text).filter(|number| (from..=to).contains(number)).map(|number| number.to_string())
}

fn speed(text: &str) -> Option<String> {
    if matches!(text, "off" | "0") {
        return Some("off".to_owned());
    }
    let unit = text.to_ascii_uppercase();
    let unit = unit.trim_end_matches('B').trim_end();
    let (number, times) = match unit.as_bytes().last()? {
        b'K' => (&unit[..unit.len() - 1], 1 << 10),
        b'M' => (&unit[..unit.len() - 1], 1 << 20),
        b'G' => (&unit[..unit.len() - 1], 1 << 30),
        _ => (unit, 1),
    };
    let number = number.trim_end_matches('\0').trim_end_matches(['\t', '\n', '\u{B}', '\u{C}', '\r', ' ']);
    if !number.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let bytes = number.parse::<f64>().ok()? * f64::from(times);
    (1000.0..1e12).contains(&bytes).then(|| (bytes as i64).to_string())
}

/// "en, German" as "en,de", or None when something in it is no language.
pub fn codes(text: &str) -> Option<String> {
    let (codes, unknown) = all_languages::read_all(text);
    (!codes.is_empty() && unknown.is_empty()).then(|| codes.join(","))
}

/// `Path.GetFullPath`. None for what can be no path, where .NET fails.
fn whole_path(text: &str) -> Option<String> {
    if text.is_empty() || text.contains('\0') {
        return None;
    }
    let whole = std::path::absolute(text).ok()?;
    let whole = whole.to_string_lossy();
    Some(if cfg!(windows) { whole.into_owned() } else { without_dots(&whole) })
}

/// Windows does this by itself.
fn without_dots(path: &str) -> String {
    let mut kept = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => _ = kept.pop(),
            _ => kept.push(part),
        }
    }
    let end = if !kept.is_empty() && path.ends_with('/') { "/" } else { "" };
    format!("/{}{end}", kept.join("/"))
}
