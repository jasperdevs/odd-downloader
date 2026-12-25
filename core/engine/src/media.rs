//! What a link leads to, as yt-dlp describes it with `--dump-single-json`. Its answers are up to several MB for the
//! few KB that the app needs.

use crate::json::{Flag, List, Names, Number, Object, Text};
use odd_border::Answer;
use serde::Deserialize;

/// A video, or a list of them.
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct Media {
    #[serde(rename = "_type")]
    kind: Text,
    id: Text,
    title: Text,
    fulltitle: Text,
    playlist_title: Text,
    webpage_url: Text,
    original_url: Text,
    url: Text,
    extractor_key: Text,
    ie_key: Text,
    extractor: Text,
    uploader: Text,
    channel: Text,
    creator: Text,
    thumbnail: Text,
    thumbnails: List<Object<Picture>>,
    duration: Number,
    live_status: Text,
    is_live: Flag,
    formats: List<Object<Format>>,
    chapters: List<Object<Chapter>>,
    subtitles: Names,
    entries: List<Object<Media>>,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Picture {
    url: Text,
    width: Number,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Chapter {
    title: Text,
    start_time: Number,
    end_time: Number,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Format {
    format_id: Text,
    format_note: Text,
    ext: Text,
    vcodec: Text,
    acodec: Text,
    height: Number,
    width: Number,
    fps: Number,
    tbr: Number,
    vbr: Number,
    abr: Number,
    filesize: Number,
    filesize_approx: Number,
    language_preference: Number,
    dynamic_range: Text,
    has_drm: Flag,
}

/// The first one that says something.
fn first<'a>(texts: &[&'a Text]) -> &'a str {
    texts.iter().map(|text| text.0.as_str()).find(|text| !text.is_empty()).unwrap_or("")
}

fn positive(number: Number) -> Option<f64> {
    number.0.filter(|number| *number > 0.0)
}

fn maybe(to: Answer, number: Option<f64>) -> Answer {
    match number {
        Some(number) => to.yes(true).decimal(number),
        None => to.yes(false),
    }
}

impl Media {
    fn is_list(&self) -> bool {
        matches!(self.kind.0.as_str(), "playlist" | "multi_video")
    }

    fn link(&self) -> &str {
        first(&[&self.webpage_url, &self.original_url])
    }

    fn site(&self) -> &str {
        match first(&[&self.extractor_key, &self.ie_key, &self.extractor]) {
            "Generic" | "generic" => "",
            name => name,
        }
    }

    /// The numbers of LiveState in C#.
    fn live(&self) -> i64 {
        match self.live_status.0.as_str() {
            "is_live" => 1,
            "is_upcoming" => 2,
            "post_live" => 3,
            _ => self.is_live.0.into(),
        }
    }

    fn picture(&self) -> &str {
        fn is_web(url: &str) -> bool {
            let starts = |with: &str| url.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with));
            starts("https://") || starts("http://")
        }
        if is_web(&self.thumbnail.0) {
            return &self.thumbnail.0;
        }
        let (mut best, mut most) = ("", -1.0);
        for picture in self.thumbnails.0.iter().filter_map(|picture| picture.0.as_ref()) {
            if !is_web(&picture.url.0) {
                continue;
            }
            let width = picture.width.0.unwrap_or(0.0);
            // Big enough to look sharp in the list, not so big that it takes long to load.
            let score = if (320.0..=1280.0).contains(&width) { width + 10000.0 } else { width };
            if score >= most {
                (best, most) = (&picture.url.0, score);
            }
        }
        best
    }

    /// Puts everything into one block, in the order in which MediaInfo.cs reads it.
    pub fn answer(&self) -> Answer {
        let to = Answer::new().yes(self.is_list()).text(&self.id.0).text(self.link()).text(self.site());
        if self.is_list() {
            let mut entries = Vec::new();
            self.entries(&mut entries, 0);
            return to
                .text(first(&[&self.title, &self.playlist_title, &self.id]))
                .text(first(&[&self.uploader, &self.channel]))
                .text(self.picture())
                .list(entries.iter(), |to, (entry, place, depth)| entry.as_entry(to, *place, *depth));
        }

        let is_free = |format: &&Format| !format.has_drm.0;
        let all: Vec<_> = self.formats.0.iter().filter_map(|format| format.0.as_ref()).collect();
        let formats: Vec<_> = all.iter().copied().filter(is_free).filter(|format| format.is_wanted()).collect();
        let only_protected = formats.is_empty() && all.iter().any(|format| format.has_drm.0);
        let chapters: Vec<_> = self.chapters.0.iter().filter_map(|chapter| chapter.0.as_ref()?.checked()).collect();
        let languages: Vec<_> = self.subtitles.0.iter().filter(|name| *name != "live_chat").collect();
        let to = to
            .text(first(&[&self.title, &self.fulltitle, &self.id]))
            .text(first(&[&self.uploader, &self.channel, &self.creator]))
            .text(self.picture());
        maybe(to, self.duration.0)
            .number(self.live())
            .yes(only_protected)
            .list(formats.iter(), |to, format| format.answer(to))
            .list(chapters.iter(), |to, (title, start, end)| to.text(title).decimal(*start).decimal(*end))
            .list(languages.iter(), |to, name| to.text(name))
    }

    /// A list holds links to videos, or whole videos (a post with several), or lists again (the tabs of a channel).
    fn entries<'a>(&'a self, to: &mut Vec<(&'a Media, i64, i64)>, depth: i64) {
        for (place, entry) in self.entries.0.iter().enumerate() {
            // yt-dlp leaves a null where a video of the list could not be read.
            let Some(entry) = &entry.0 else { continue };
            if !entry.is_list() {
                to.push((entry, place as i64 + 1, depth));
            } else if depth < 4 {
                entry.entries(to, depth + 1);
            }
        }
    }

    fn as_entry(&self, to: Answer, place: i64, depth: i64) -> Answer {
        let is_link = matches!(self.kind.0.as_str(), "url" | "url_transparent");
        let link = if is_link { first(&[&self.url, &self.webpage_url]) } else { "" };
        let key = first(&[&self.ie_key, &self.extractor_key]);
        let is_list = is_link && ["Tab", "Playlist", "Channel", "User"].iter().any(|end| key.ends_with(end));
        let to = to
            .number(place)
            .number(depth)
            .text(&self.id.0)
            .text(first(&[&self.title, &self.id]))
            .text(link)
            .yes(is_list)
            .text(self.picture())
            .text(first(&[&self.uploader, &self.channel]))
            .text(self.site())
            .number(self.live());
        maybe(to, self.duration.0)
    }
}

impl Chapter {
    fn checked(&self) -> Option<(&str, f64, f64)> {
        let (start, end) = (self.start_time.0?, self.end_time.0?);
        (end > start && !self.title.0.is_empty()).then_some((&self.title.0, start, end))
    }
}

impl Format {
    fn extension(&self) -> String {
        self.ext.0.to_lowercase()
    }

    /// "none" means that there is none. Nothing at all means that yt-dlp does not know.
    fn codecs(&self) -> (&str, &str) {
        const SOUND: [&str; 9] = ["mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav", "weba"];
        let video = match self.vcodec.0.as_str() {
            "" if SOUND.contains(&self.extension().as_str()) => "",
            "" => "unknown",
            "none" => "",
            codec => codec,
        };
        let audio = match self.acodec.0.as_str() {
            "" => "unknown",
            "none" => "",
            codec => codec,
        };
        (video, audio)
    }

    fn is_wanted(&self) -> bool {
        // Preview pictures and tables of contents are listed as formats too.
        !matches!(self.extension().as_str(), "mhtml" | "mpd" | "m3u8")
            && !self.format_note.0.to_ascii_lowercase().contains("storyboard")
            // Made bigger by the site itself: there is nothing in it that the smaller one does not have.
            && !self.format_id.0.ends_with("-sr")
            && self.codecs() != ("", "")
    }

    fn answer(&self, to: Answer) -> Answer {
        let whole = |number: Number| number.0.filter(|n| *n > 0.0 && *n < 100000.0).map(f64::trunc);
        let (video, audio) = self.codecs();
        let (exact, guess) = (positive(self.filesize), positive(self.filesize_approx));
        let sum = (self.vbr.0.is_some() || self.abr.0.is_some())
            .then(|| self.vbr.0.unwrap_or(0.0) + self.abr.0.unwrap_or(0.0));
        let range = &self.dynamic_range.0;
        let to = to.text(&self.format_id.0).text(&self.extension()).text(video).text(audio);
        let to = maybe(maybe(maybe(to, whole(self.height)), whole(self.width)), self.fps.0);
        maybe(maybe(to, positive(self.tbr).or(sum)), exact.or(guess))
            .yes(exact.is_none())
            .yes(!range.is_empty() && !range.eq_ignore_ascii_case("SDR"))
            .number(self.language_preference.0.unwrap_or(-1.0).clamp(-1000.0, 1000.0) as i64)
    }
}
