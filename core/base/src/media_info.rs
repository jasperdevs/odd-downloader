//! What a link leads to, as yt-dlp describes it with `--dump-single-json`.

use crate::json::{self, Flag, HasAny, List, Names, Number, Object, Text, fields};
use crate::named::named;
use crate::{Wrong, links, text, wrong};
use std::borrow::Cow;

/// A video with its formats, or a list with its entries.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaInfo {
    pub id: String,
    pub title: String,
    pub link: String,
    pub site: String,
    pub uploader: String,
    pub picture: Option<String>,
    pub seconds: Option<f64>,
    pub live: LiveState,
    pub is_list: bool,
    pub list_title: String,
    pub entries: Vec<MediaEntry>,
    pub formats: Vec<MediaFormat>,
    pub chapters: Vec<Chapter>,
    pub subtitle_languages: Vec<String>,
    /// Whether the site has some that a computer has heard.
    pub has_automatic_subtitles: bool,
    /// True when every format is protected. OddDownloader does not get around that.
    pub only_protected: bool,
}

named! {
    pub enum LiveState { #[default] No, LiveNow, NotStarted, JustEnded }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
    pub end: f64,
}

/// One video of a playlist, channel, thread or post.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaEntry {
    pub number: i32,
    /// Its place in the list, for a video that has no link of its own: one of several in a post.
    pub list_item: Option<i32>,
    /// True for a list inside a list, such as the Shorts of a channel.
    pub is_list: bool,
    pub id: String,
    pub title: String,
    pub link: String,
    pub site: String,
    pub uploader: String,
    pub picture: Option<String>,
    pub seconds: Option<f64>,
    pub live: LiveState,
}

/// One of the files a site offers for a video.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaFormat {
    pub id: String,
    pub extension: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub height: Option<i32>,
    pub width: Option<i32>,
    pub frames_per_second: Option<f64>,
    pub bitrate: Option<f64>,
    pub bytes: Option<i64>,
    pub size_is_guess: bool,
    pub hdr: bool,
    /// How much yt-dlp prefers this language: the original one before a dubbed one.
    pub language: i32,
}

impl Default for MediaFormat {
    fn default() -> Self {
        Self {
            id: String::new(),
            extension: String::new(),
            video_codec: String::new(),
            audio_codec: String::new(),
            height: None,
            width: None,
            frames_per_second: None,
            bitrate: None,
            bytes: None,
            size_is_guess: false,
            hdr: false,
            language: -1,
        }
    }
}

impl MediaFormat {
    /// The shorter side, which is what "1080p" means, also for a video that stands upright.
    pub fn size(&self) -> Option<i32> {
        match (self.width, self.height) {
            (Some(width @ 1..), Some(height @ 1..)) => Some(width.min(height)),
            _ => self.height,
        }
    }

    pub fn has_video(&self) -> bool {
        !self.video_codec.is_empty()
    }

    pub fn has_audio(&self) -> bool {
        !self.audio_codec.is_empty()
    }

    /// H.264 plays on every phone, television and editor of the last fifteen years.
    pub fn plays_everywhere(&self) -> bool {
        text::starts_with(&self.video_codec, "avc") || text::starts_with(&self.video_codec, "h264")
    }

    pub fn video_codec_name(&self) -> &'static str {
        const NAMES: [(&str, &str); 10] = [
            ("avc", "H.264"),
            ("h264", "H.264"),
            ("av01", "AV1"),
            ("av1", "AV1"),
            ("vp09", "VP9"),
            ("vp9", "VP9"),
            ("hev", "H.265"),
            ("hvc", "H.265"),
            ("h265", "H.265"),
            ("vp8", "VP8"),
        ];
        NAMES.iter().find(|(start, _)| text::starts_with(&self.video_codec, start)).map_or("", |(_, name)| name)
    }
}

// A list of lists of lists: more than this is never looked at, see `Media::read_entries`.
const DEEPEST_LIST: usize = 4;

fields! {
    struct Media {
        kind = "_type": Text<'a>,
        id: Text<'a>,
        title: Text<'a>,
        fulltitle: Text<'a>,
        playlist_title: Text<'a>,
        webpage_url: Text<'a>,
        original_url: Text<'a>,
        url: Text<'a>,
        extractor_key: Text<'a>,
        ie_key: Text<'a>,
        extractor: Text<'a>,
        uploader: Text<'a>,
        channel: Text<'a>,
        creator: Text<'a>,
        thumbnail: Text<'a>,
        thumbnails: List<Object<Picture<'a>>>,
        duration: Number,
        live_status: Text<'a>,
        is_live: Flag,
        formats: List<Object<Format<'a>>>,
        chapters: List<Object<Mark<'a>>>,
        subtitles: Names<'a>,
        automatic_captions: HasAny,
        entries: Entries<'a>,
    }
}

/// The videos of a list, as long as it is not too deep in others.
#[derive(Debug, Default)]
struct Entries<'a>(Vec<Object<Media<'a>>>);

impl<'a> json::Field<'a> for Entries<'a> {
    fn read(from: &mut json::Reader<'a>) -> Result<Self, Wrong> {
        // The first object is at 1, and each list in a list is two further in.
        if from.depth() > 1 + 2 * DEEPEST_LIST {
            return from.skip().map(|()| Self::default());
        }
        List::read(from).map(|list| Self(list.0))
    }
}

fields! {
    struct Picture { url: Text<'a>, width: Number }
}

fields! {
    struct Mark { title: Text<'a>, start_time: Number, end_time: Number }
}

fields! {
    struct Format {
        format_id: Text<'a>,
        format_note: Text<'a>,
        ext: Text<'a>,
        vcodec: Text<'a>,
        acodec: Text<'a>,
        height: Number,
        width: Number,
        fps: Number,
        tbr: Number,
        vbr: Number,
        abr: Number,
        filesize: Number,
        filesize_approx: Number,
        language_preference: Number,
        dynamic_range: Text<'a>,
        has_drm: Flag,
    }
}

/// The first one that says something.
fn first(texts: &[&Text]) -> String {
    texts.iter().map(|text| &*text.0).find(|text| !text.is_empty()).unwrap_or("").to_owned()
}

fn is_list(kind: &Text) -> bool {
    matches!(&*kind.0, "playlist" | "multi_video")
}

fn is_web_picture(url: &str) -> bool {
    text::starts_with(url, "https://") || text::starts_with(url, "http://")
}

impl MediaInfo {
    pub fn parse(json: &str) -> Result<Self, Wrong> {
        match json::read::<Object<Media>>(json, 256)?.0 {
            Some(media) => Ok(media.into_info()),
            None => wrong("Not an object."),
        }
    }
}

impl Media<'_> {
    fn into_info(self) -> MediaInfo {
        if is_list(&self.kind) {
            let mut entries = Vec::new();
            self.read_entries(&mut entries, 0);
            let title = first(&[&self.title, &self.playlist_title, &self.id]);
            return MediaInfo {
                list_title: title.clone(),
                title,
                link: first(&[&self.webpage_url, &self.original_url]),
                site: self.site(),
                uploader: first(&[&self.uploader, &self.channel]),
                picture: self.picture(),
                is_list: true,
                entries,
                id: self.id.0.into_owned(),
                ..MediaInfo::default()
            };
        }

        let formats = self.formats.0.iter().filter_map(|format| format.0.as_ref());
        let saw_protected = formats.clone().any(|format| format.has_drm.0);
        let formats: Vec<_> = formats.filter(|format| !format.has_drm.0).filter_map(Format::read).collect();
        let languages = self.subtitles.0.iter().filter(|name| *name != "live_chat");
        MediaInfo {
            title: first(&[&self.title, &self.fulltitle, &self.id]),
            link: first(&[&self.webpage_url, &self.original_url]),
            site: self.site(),
            uploader: first(&[&self.uploader, &self.channel, &self.creator]),
            picture: self.picture(),
            seconds: self.duration.0,
            live: self.live(),
            only_protected: saw_protected && formats.is_empty(),
            formats,
            chapters: self.chapters.0.iter().filter_map(|mark| mark.0.as_ref()?.read()).collect(),
            subtitle_languages: languages.map(|name| name.clone().into_owned()).collect(),
            has_automatic_subtitles: self.automatic_captions.0,
            id: self.id.0.into_owned(),
            ..MediaInfo::default()
        }
    }

    /// A list holds links to videos, or whole videos (a post with several), or lists again (the tabs of a channel).
    fn read_entries(&self, to: &mut Vec<MediaEntry>, depth: usize) {
        for (place, entry) in self.entries.0.iter().enumerate() {
            // yt-dlp leaves a null where a video of the list could not be read.
            let Some(entry) = &entry.0 else { continue };
            if is_list(&entry.kind) {
                if depth < DEEPEST_LIST {
                    entry.read_entries(to, depth + 1);
                }
                continue;
            }

            let is_link = matches!(&*entry.kind.0, "url" | "url_transparent");
            let link = if is_link { links::try_clean(&first(&[&entry.url, &entry.webpage_url])) } else { None };
            // A video without a link of its own can only be asked for by its place, and only in the list itself.
            if link.is_none() && depth > 0 {
                continue;
            }

            let key = first(&[&entry.ie_key, &entry.extractor_key]);
            to.push(MediaEntry {
                number: to.len() as i32 + 1,
                list_item: link.is_none().then_some(place as i32 + 1),
                id: entry.id.0.clone().into_owned(),
                title: first(&[&entry.title, &entry.id]),
                link: link.unwrap_or_default(),
                is_list: is_link && ["Tab", "Playlist", "Channel", "User"].iter().any(|end| key.ends_with(end)),
                seconds: entry.duration.0,
                picture: entry.picture(),
                uploader: first(&[&entry.uploader, &entry.channel]),
                site: entry.site(),
                live: entry.live(),
            });
        }
    }

    fn live(&self) -> LiveState {
        match &*self.live_status.0 {
            "is_live" => LiveState::LiveNow,
            "is_upcoming" => LiveState::NotStarted,
            "post_live" => LiveState::JustEnded,
            _ if self.is_live.0 => LiveState::LiveNow,
            _ => LiveState::No,
        }
    }

    fn site(&self) -> String {
        let name = first(&[&self.extractor_key, &self.ie_key, &self.extractor]);
        if matches!(&*name, "Generic" | "generic") { String::new() } else { name }
    }

    fn picture(&self) -> Option<String> {
        if is_web_picture(&self.thumbnail.0) {
            return Some(self.thumbnail.0.clone().into_owned());
        }
        let (mut best, mut most) = (None, -1.0);
        for picture in self.thumbnails.0.iter().filter_map(|picture| picture.0.as_ref()) {
            if !is_web_picture(&picture.url.0) {
                continue;
            }
            let width = picture.width.0.unwrap_or(0.0);
            // Big enough to look sharp in the list, not so big that it takes long to load.
            let score = if (320.0..=1280.0).contains(&width) { width + 10000.0 } else { width };
            if score >= most {
                (best, most) = (Some(&picture.url.0), score);
            }
        }
        best.map(|url| url.clone().into_owned())
    }
}

impl Mark<'_> {
    fn read(&self) -> Option<Chapter> {
        let (start, end) = (self.start_time.0?, self.end_time.0?);
        (end > start && !self.title.0.is_empty()).then(|| Chapter { title: self.title.0.clone().into(), start, end })
    }
}

fn whole(number: Number) -> Option<i32> {
    number.0.filter(|number| *number > 0.0 && *number < 100000.0).map(|number| number as i32)
}

fn positive(number: Number) -> Option<f64> {
    number.0.filter(|number| *number > 0.0)
}

impl Format<'_> {
    fn read(&self) -> Option<MediaFormat> {
        const SOUND: [&str; 9] = ["mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav", "weba"];
        let extension = text::lower(&self.ext.0);
        // Preview pictures and tables of contents are listed as formats too.
        if matches!(&*extension, "mhtml" | "mpd" | "m3u8") || text::contains(&self.format_note.0, "storyboard") {
            return None;
        }
        // Made bigger by the site itself: there is nothing in it that the smaller one does not have.
        if self.format_id.0.ends_with("-sr") {
            return None;
        }

        // "none" means that there is none. Nothing at all means that yt-dlp does not know.
        let known = |codec: &Cow<str>, or: &str| match &**codec {
            "" => or.to_owned(),
            "none" => String::new(),
            codec => codec.to_owned(),
        };
        let video = known(&self.vcodec.0, if SOUND.contains(&&*extension) { "" } else { "unknown" });
        let audio = known(&self.acodec.0, "unknown");
        if video.is_empty() && audio.is_empty() {
            return None;
        }

        let (exact, guess) = (positive(self.filesize), positive(self.filesize_approx));
        let sum = (self.vbr.0.is_some() || self.abr.0.is_some())
            .then(|| self.vbr.0.unwrap_or(0.0) + self.abr.0.unwrap_or(0.0));
        let range = &*self.dynamic_range.0;
        Some(MediaFormat {
            id: self.format_id.0.clone().into(),
            extension,
            video_codec: video,
            audio_codec: audio,
            height: whole(self.height),
            width: whole(self.width),
            frames_per_second: self.fps.0,
            bitrate: positive(self.tbr).or(sum),
            bytes: exact.or(guess).map(|bytes| bytes as i64),
            size_is_guess: exact.is_none(),
            language: self.language_preference.0.unwrap_or(-1.0).clamp(-1000.0, 1000.0) as i32,
            hdr: !range.is_empty() && !range.eq_ignore_ascii_case("SDR"),
        })
    }
}
