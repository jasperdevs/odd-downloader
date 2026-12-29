//! What the person chose.

use crate::read_json::{at, flag, list, maybe, moment, named, number, object, text, too_deep};
use crate::{Preset, preset, same_name};
use odd_base::choices::{AudioKind, DownloadChoice, SponsorParts, VideoKind};
use odd_base::job::EngineOptions;
use odd_base::yt_dlp_args::{BROWSERS, SEARCHES};
use odd_base::{Moment, Named, Wrong, json, languages as all_languages, name_pattern, passed_on, text as net};
use odd_tools::app_folders;
use serde::{Serialize, Serializer};

/// OddSnap's sound packs under their names there, without those that are made for taking pictures.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SoundChoice {
    #[default]
    Default,
    Soft,
    Retro,
    Chime,
    Pop,
    Click,
    Arcade,
    Off,
}

impl Named for SoundChoice {
    const ALL: &'static [Self] =
        &[Self::Default, Self::Soft, Self::Retro, Self::Chime, Self::Pop, Self::Click, Self::Arcade, Self::Off];

    fn name(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Soft => "Soft",
            Self::Retro => "Retro",
            Self::Chime => "Chime",
            Self::Pop => "Pop",
            Self::Click => "Click",
            Self::Arcade => "Arcade",
            Self::Off => "Off",
        }
    }
}

impl Serialize for SoundChoice {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.name())
    }
}

/// All settings as they are at one moment. [`Settings`](crate::Settings) keeps those of the app, and saves them.
/// The fields are in the order of the file.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    // What a new download starts with: the last thing that was chosen.
    pub audio_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_height: Option<i32>,
    pub any_codec: bool,
    pub video: VideoKind,
    pub audio: AudioKind,
    /// Kilobits per second, or None for the best.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_rate: Option<i32>,
    /// No video, only its words as files. The sound has none, so this only counts for a video.
    pub only_subtitles: bool,
    /// New downloads wait until then. Once it has passed, it counts no more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<Moment>,
    /// A link that comes in is downloaded at once, with the choices above.
    pub auto: bool,
    /// The page has a box for many links instead of one.
    pub many_links: bool,
    /// A link that is copied anywhere comes in by itself.
    pub notice_links: bool,
    /// One of those that [`SEARCHES`] has.
    pub search_site: String,
    pub presets: Vec<Preset>,
    /// Empty for the Downloads folder of the system.
    pub folder: String,
    pub list_folders: bool,
    pub details: bool,
    pub chapters: bool,
    pub cover: bool,
    pub subtitles: bool,
    pub subtitle_languages: String,
    pub subtitle_files: bool,
    pub auto_subtitles: bool,
    pub sponsors: SponsorParts,
    /// A short code such as "es", or empty for the original.
    pub sound_language: String,
    /// See [`name_pattern`].
    pub file_names: String,
    /// As they were typed. See [`passed_on`].
    pub yt_dlp_options: String,
    pub at_once: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_limit: Option<i64>,
    /// None until the person turns it on, and has read what it means.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_in_browser: Option<String>,
    pub daily_when_needed: bool,
    pub ui_scale: f64,
    pub no_animations: bool,
    pub keep_running: bool,
    pub tell_when_done: bool,
    pub sounds: SoundChoice,
    pub check_for_updates: bool,
    pub show_news: bool,
    pub last_news_seen: String,
    /// The first start was seen. Files from before there was one do not say so, and belong to somebody who knows the
    /// app.
    pub welcomed: bool,
    /// Somebody has said yes to the helpers. Until then nothing is loaded.
    pub get_helpers: bool,
    /// Whether "odddownloader" works in every terminal. None as long as nobody has decided: then setup turns it on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<bool>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            audio_only: false,
            max_height: None,
            any_codec: false,
            video: VideoKind::Mp4,
            audio: AudioKind::Mp3,
            audio_rate: None,
            only_subtitles: false,
            start_at: None,
            auto: true,
            many_links: false,
            notice_links: false,
            search_site: "youtube".to_owned(),
            presets: Vec::new(),
            folder: String::new(),
            list_folders: true,
            details: true,
            chapters: true,
            cover: true,
            subtitles: false,
            subtitle_languages: "en".to_owned(),
            subtitle_files: false,
            auto_subtitles: false,
            sponsors: SponsorParts::Keep,
            sound_language: String::new(),
            file_names: name_pattern::USUAL.to_owned(),
            yt_dlp_options: String::new(),
            at_once: 2,
            speed_limit: None,
            sign_in_browser: None,
            daily_when_needed: true,
            ui_scale: 1.0,
            no_animations: false,
            keep_running: true,
            tell_when_done: true,
            sounds: SoundChoice::Default,
            check_for_updates: true,
            show_news: true,
            last_news_seen: String::new(),
            welcomed: true,
            get_helpers: false,
            terminal: None,
        }
    }
}

impl Preferences {
    /// Reads a whole file. What is not in it has its usual value.
    pub fn from_json(text: &str) -> Result<Self, Wrong> {
        let mut read = Self::default();
        // "null" is a good file for .NET, with nothing in it.
        if text.trim_matches([' ', '\t', '\r', '\n']) == "null" {
            return Ok(read);
        }
        read.take_json(text)?;
        Ok(read)
    }

    /// Puts in what an object has, and leaves the rest as it is. `null` takes a choice away. When something can't be
    /// read, nothing changes.
    pub fn take_json(&mut self, text: &str) -> Result<(), Wrong> {
        if too_deep(text) {
            return Err(Wrong("The settings can't be read: too deep.".to_owned()));
        }
        let mut new = self.clone();
        object(text, |name, raw| new.take(name, raw))?;
        new.put_right();
        *self = new;
        Ok(())
    }

    /// Letter for letter what is in the file.
    pub fn to_json(&self) -> String {
        self.write().unwrap_or_default()
    }

    pub(crate) fn write(&self) -> serde_json::Result<String> {
        json::to_string_indented(self)
    }

    fn take(&mut self, name: &str, raw: &str) -> Result<(), Wrong> {
        // A text that is null becomes the usual one, as `put_right` has it in C#.
        let or = |usual: &str| text(raw).map(|text| text.unwrap_or_else(|| usual.to_owned()));
        match name {
            "audioOnly" => self.audio_only = flag(raw)?,
            "maxHeight" => self.max_height = maybe(raw, number)?,
            "anyCodec" => self.any_codec = flag(raw)?,
            "video" => self.video = at(named::<VideoKind>(raw)?),
            "audio" => self.audio = at(named::<AudioKind>(raw)?),
            "audioRate" => self.audio_rate = maybe(raw, number)?,
            "onlySubtitles" => self.only_subtitles = flag(raw)?,
            "startAt" => self.start_at = maybe(raw, moment)?,
            "auto" => self.auto = flag(raw)?,
            "manyLinks" => self.many_links = flag(raw)?,
            "noticeLinks" => self.notice_links = flag(raw)?,
            "searchSite" => self.search_site = or("youtube")?,
            "presets" => {
                let all = maybe(raw, list)?.unwrap_or_default();
                let read = all.into_iter().filter_map(|one| maybe(one, Preset::read).transpose());
                self.presets = read.collect::<Result<_, _>>()?;
            }
            "folder" => self.folder = or("")?,
            "listFolders" => self.list_folders = flag(raw)?,
            "details" => self.details = flag(raw)?,
            "chapters" => self.chapters = flag(raw)?,
            "cover" => self.cover = flag(raw)?,
            "subtitles" => self.subtitles = flag(raw)?,
            "subtitleLanguages" => self.subtitle_languages = or("en")?,
            "subtitleFiles" => self.subtitle_files = flag(raw)?,
            "autoSubtitles" => self.auto_subtitles = flag(raw)?,
            "sponsors" => self.sponsors = at(named::<SponsorParts>(raw)?),
            "soundLanguage" => self.sound_language = or("")?,
            "fileNames" => self.file_names = or(name_pattern::USUAL)?,
            "ytDlpOptions" => self.yt_dlp_options = or("")?,
            "atOnce" => self.at_once = number(raw)?,
            "speedLimit" => self.speed_limit = maybe(raw, number)?,
            "signInBrowser" => self.sign_in_browser = text(raw)?,
            "dailyWhenNeeded" => self.daily_when_needed = flag(raw)?,
            "uiScale" => self.ui_scale = number(raw)?,
            "noAnimations" => self.no_animations = flag(raw)?,
            "keepRunning" => self.keep_running = flag(raw)?,
            "tellWhenDone" => self.tell_when_done = flag(raw)?,
            "sounds" => self.sounds = at(named::<SoundChoice>(raw)?),
            "checkForUpdates" => self.check_for_updates = flag(raw)?,
            "showNews" => self.show_news = flag(raw)?,
            "lastNewsSeen" => self.last_news_seen = or("")?,
            "welcomed" => self.welcomed = flag(raw)?,
            "getHelpers" => self.get_helpers = flag(raw)?,
            "terminal" => self.terminal = maybe(raw, flag)?,
            _ => {}
        }
        Ok(())
    }

    /// A file that was edited by hand must not stop the app.
    pub(crate) fn put_right(&mut self) {
        self.at_once = self.at_once.clamp(1, 10);
        self.ui_scale = if self.ui_scale.is_finite() { self.ui_scale.clamp(0.8, 1.4) } else { 1.0 };
        self.speed_limit = self.speed_limit.filter(|limit| *limit > 0);
        self.max_height = self.max_height.filter(|height| *height > 0);
        self.audio_rate = self.audio_rate.filter(|rate| (32..=512).contains(rate));
        if !is_search(&self.search_site) {
            self.search_site = "youtube".to_owned();
        }
        let mut kept: Vec<Preset> = Vec::new();
        for one in std::mem::take(&mut self.presets) {
            if kept.len() < preset::MOST && !one.name.is_empty() && !kept.iter().any(|k| same_name(&k.name, &one.name))
            {
                kept.push(one);
            }
        }
        self.presets = kept;
        if !self.sound_language.is_empty() && languages(&self.sound_language) != [&*self.sound_language] {
            self.sound_language.clear();
        }
        if name_pattern::check(&self.file_names).is_some() {
            self.file_names = name_pattern::USUAL.to_owned();
        }
        self.sign_in_browser = self.sign_in_browser.take().filter(|browser| BROWSERS.contains(&&**browser));
        if !is_whole_path(&self.folder) {
            self.folder.clear();
        }
    }

    /// The folder that downloads go to, also when none was chosen.
    pub fn real_folder(&self) -> String {
        if self.folder.is_empty() {
            app_folders::downloads().to_string_lossy().into_owned()
        } else {
            self.folder.clone()
        }
    }

    pub fn to_options(&self) -> EngineOptions {
        EngineOptions {
            folder: self.real_folder(),
            at_once: self.at_once,
            speed_limit: self.speed_limit,
            details: self.details,
            chapters: self.chapters,
            cover: self.cover,
            subtitles: self.subtitles,
            subtitle_languages: languages(&self.subtitle_languages),
            subtitle_files: self.subtitle_files,
            auto_subtitles: self.auto_subtitles,
            sponsors: self.sponsors,
            sound_language: self.sound_language.clone(),
            more: passed_on::try_read(&self.yt_dlp_options).unwrap_or_default(),
            names: self.file_names.clone(),
            list_folders: self.list_folders,
            sign_in_browser: self.sign_in_browser.clone(),
            daily_when_needed: self.daily_when_needed,
        }
    }

    /// What a new download starts with.
    pub fn to_choice(&self) -> DownloadChoice {
        DownloadChoice {
            audio_only: self.audio_only,
            only_subtitles: self.only_subtitles && !self.audio_only,
            max_height: self.max_height,
            any_codec: self.max_height.is_none() && (self.any_codec || self.video != VideoKind::Mp4),
            video: self.video,
            audio: self.audio,
            audio_rate: self.audio_rate,
            ..Default::default()
        }
    }

    /// Keeps the choices of now under this name. One that has it already is replaced.
    pub fn save_preset(&mut self, name: &str) {
        let new = Preset::of(self, name);
        self.presets.retain(|one| !same_name(&one.name, name));
        self.presets.push(new);
    }

    pub fn find_preset(&self, name: &str) -> Option<&Preset> {
        self.presets.iter().find(|one| same_name(&one.name, name))
    }
}

pub(crate) fn is_search(site: &str) -> bool {
    SEARCHES.iter().any(|(name, _)| net::same(name, site))
}

/// "en, German" as a list of codes. Only what can be a language.
pub fn languages(text: &str) -> Vec<String> {
    let (codes, _) = all_languages::read_all(text);
    if codes.is_empty() { vec!["en".to_owned()] } else { codes }
}

/// `Path.IsPathFullyQualified`.
fn is_whole_path(path: &str) -> bool {
    if !cfg!(windows) {
        return path.starts_with('/');
    }
    let slash = |letter: u8| matches!(letter, b'\\' | b'/');
    match path.as_bytes() {
        [first, second, ..] if slash(*first) => *second == b'?' || slash(*second),
        [drive, b':', third, ..] => drive.is_ascii_alphabetic() && slash(*third),
        _ => false,
    }
}
