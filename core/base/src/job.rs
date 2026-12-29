//! The plain data of the queue that everything else uses.

use crate::Moment;
use crate::choices::{AudioKind, DownloadChoice, SponsorParts, VideoKind, has_rate, object, or_default};
use crate::failures::{FailureKind, Remedy};
use crate::named::{Named, named};
use crate::output::Step;
use crate::{name_pattern, text};
use serde::{Deserialize, Serialize};

/// What the person chose in the settings, as far as the engine cares.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineOptions {
    pub folder: String,
    pub at_once: i32,
    /// Bytes per second for each download, or None for no limit.
    pub speed_limit: Option<i64>,
    pub details: bool,
    pub chapters: bool,
    pub cover: bool,
    pub subtitles: bool,
    pub subtitle_languages: Vec<String>,
    /// A folder of its own for each list, with the videos numbered.
    pub list_folders: bool,
    /// Off until the person turns it on. The browser whose sign-ins yt-dlp may read.
    pub sign_in_browser: Option<String>,
    /// Try yt-dlp's daily build when a site has changed and the monthly one cannot cope yet.
    pub daily_when_needed: bool,
    /// Beside the video as files of their own, not in it.
    pub subtitle_files: bool,
    /// Also those that a computer wrote down.
    pub auto_subtitles: bool,
    /// What new downloads get, unless they say something else.
    pub sponsors: SponsorParts,
    /// See [`DownloadChoice::sound_language`].
    pub sound_language: String,
    /// More options for yt-dlp. Only those that `passed_on` lets through.
    pub more: Vec<String>,
    /// How files are named, see [`name_pattern`].
    pub names: String,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            folder: String::new(),
            at_once: 2,
            speed_limit: None,
            details: true,
            chapters: true,
            cover: true,
            subtitles: false,
            subtitle_languages: vec!["en".to_owned()],
            list_folders: true,
            sign_in_browser: None,
            daily_when_needed: true,
            subtitle_files: false,
            auto_subtitles: false,
            sponsors: SponsorParts::Keep,
            sound_language: String::new(),
            more: Vec::new(),
            names: name_pattern::USUAL.to_owned(),
        }
    }
}

named! {
    pub enum JobState { #[default] Waiting, Running, Paused, Done, Failed }
}

/// One download: what was asked for, and how far it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    #[serde(deserialize_with = "or_default")]
    pub id: String,
    #[serde(deserialize_with = "or_default")]
    pub link: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_item: Option<i32>,
    #[serde(default, deserialize_with = "or_default")]
    pub media_id: String,
    #[serde(default, deserialize_with = "or_default")]
    pub site: String,
    #[serde(default, deserialize_with = "or_default")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(deserialize_with = "object")]
    pub choice: DownloadChoice,
    /// A file that is here already, and only gets another form. Nothing is downloaded then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Not before this time, or None for as soon as there is room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<Moment>,
    /// A stream that was live when the link was given. It is recorded until it is over, or until somebody ends it.
    #[serde(default)]
    pub live: bool,
    /// The recording was ended. What is there becomes the file.
    #[serde(default)]
    pub stopped: bool,
    /// How far a paused one had come, from 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub came: Option<f64>,
    /// The size of the picture that it has, or will have as far as anybody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
    /// What was left out so that the rest works, as a sentence, or empty.
    #[serde(default, deserialize_with = "or_default")]
    pub note: String,
    /// The height to ask for when it is not the one of the choice: a wide film that is called 1080p has 800.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_bytes: Option<i64>,
    /// The list it came from, for the folder and the number in the name.
    #[serde(default, deserialize_with = "or_default")]
    pub list_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_number: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_count: Option<i32>,
    #[serde(deserialize_with = "or_default")]
    pub folder: String,
    #[serde(default)]
    pub state: JobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<FailureKind>,
    #[serde(default)]
    pub remedy: Remedy,
    #[serde(default, deserialize_with = "or_default")]
    pub failure_detail: String,
    #[serde(default, deserialize_with = "or_default")]
    pub files: Vec<String>,
    #[serde(default)]
    pub added_at: Moment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Moment>,
}

impl Job {
    /// The same video in the same form. "Already there" means that this one's file still exists.
    pub fn key(&self) -> String {
        make_key(&self.site, &self.media_id, &self.link, self.list_item, &self.choice)
    }
}

pub fn make_key(site: &str, media_id: &str, link: &str, list_item: Option<i32>, choice: &DownloadChoice) -> String {
    let number = |value: Option<f64>| value.map(text::number).unwrap_or_default();
    // For a file that is just somewhere on the web the id is its name, and "master" or "video" is everywhere.
    let is_own_id = !media_id.is_empty() && !site.is_empty() && site != "HTML5MediaEmbed";
    let what = if is_own_id {
        format!("{}:{media_id}", text::lower(site))
    } else {
        format!("{link}#{}", list_item.map(|item| item.to_string()).unwrap_or_default())
    };
    let mut form = if choice.audio_only {
        let rate = choice.audio_rate.filter(|_| has_rate(choice.audio)).map(|rate| format!("-{rate}"));
        format!("audio-{}{}", AudioKind::name(choice.audio).to_ascii_lowercase(), rate.unwrap_or_default())
    } else {
        let plain = if choice.any_codec { "best" } else { "plain" };
        let height = choice.max_height.map_or(plain.to_owned(), |height| height.to_string());
        let kind = match choice.video {
            VideoKind::Mp4 => String::new(),
            other => format!("-{}", other.name().to_ascii_lowercase()),
        };
        format!("video-{height}{kind}")
    };
    match choice.sponsors {
        SponsorParts::Remove => form.push_str("-no-sponsors"),
        SponsorParts::More => form.push_str("-no-sponsors-or-more"),
        SponsorParts::Keep | SponsorParts::Mark => {}
    }
    if !choice.sound_language.is_empty() {
        form += &format!("-in-{}", text::lower(&choice.sound_language));
    }
    if choice.only_subtitles {
        form = "subtitles".to_owned();
    }
    if !choice.more.is_empty() {
        form += &format!("|{}", choice.more.join(" "));
    }
    if let Some(part) = choice.part.as_ref().filter(|part| !part.is_empty()) {
        form += &format!("|{}-{}{}", number(part.start), number(part.end), part.chapters.join("/"));
    }
    format!("{what}|{form}")
}

/// How a running download is doing. Not saved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JobProgress {
    pub step: Step,
    pub share: Option<f64>,
    pub bytes: i64,
    pub bytes_per_second: Option<f64>,
    pub seconds_left: Option<f64>,
    pub note: String,
    /// How long a stream has been recorded.
    pub recorded: Option<f64>,
}

/// What came of a download, beside its files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    pub files: Vec<String>,
    pub height: Option<i32>,
    pub note: String,
}
