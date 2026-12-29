//! Builds the argument list for yt-dlp. Every value is its own argument, handed to the system as a list and never
//! through a shell, and the link always comes last, behind "--", so that nothing in it can be read as an option.

use crate::choices::{AudioKind, DownloadChoice, LEAST_GOOD, SponsorParts, VideoKind, has_rate};
use crate::text::{length, rounded, starts_with};
use crate::{Named, Wrong, links, passed_on, wrong};

/// Where the helpers are and how yt-dlp should behave, the same for every call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct YtDlpSetup {
    /// The folder with ffmpeg and ffprobe, or None to let yt-dlp look for them.
    pub ffmpeg_folder: Option<String>,
    /// The Deno program some sites need to work out where their files are.
    pub deno_path: Option<String>,
    /// yt-dlp keeps what it learned about a site here, so that the next link is faster.
    pub cache_folder: Option<String>,
    /// The browser whose sign-ins yt-dlp may read, or None. Only set when the person turned it on. One of [`BROWSERS`];
    /// anything else is ignored.
    pub cookies_from_browser: Option<String>,
}

pub const BROWSERS: [&str; 9] =
    ["brave", "chrome", "chromium", "edge", "firefox", "opera", "safari", "vivaldi", "whale"];

#[derive(Debug, Clone, PartialEq)]
pub struct DownloadRequest {
    pub link: String,
    pub work_folder: String,
    pub choice: DownloadChoice,
    /// What yt-dlp said about this link a moment ago, or None to ask the site.
    pub answer_file: Option<String>,
    /// A stream that is still running is recorded. Otherwise it is left alone, because it has no end to download to.
    pub live: bool,
    /// The place in a list, when the link is the list itself (a post with several videos).
    pub list_item: Option<i32>,
    pub embed_details: bool,
    pub embed_chapters: bool,
    pub embed_cover: bool,
    pub embed_subtitles: bool,
    pub subtitle_files: bool,
    pub auto_subtitles: bool,
    pub subtitle_languages: Vec<String>,
    /// Bytes per second, or None for no limit.
    pub speed_limit: Option<i64>,
}

impl Default for DownloadRequest {
    fn default() -> Self {
        Self {
            link: String::new(),
            work_folder: String::new(),
            choice: DownloadChoice::default(),
            answer_file: None,
            live: false,
            list_item: None,
            embed_details: true,
            embed_chapters: true,
            embed_cover: true,
            embed_subtitles: false,
            subtitle_files: false,
            auto_subtitles: false,
            subtitle_languages: Vec::new(),
            speed_limit: None,
        }
    }
}

pub const FILE_MARK: &str = "ODD-FILE";
pub const PROGRESS_MARK: &str = "ODD-LOAD";
pub const STEP_MARK: &str = "ODD-STEP";
const FROM_ANSWER: &str = "--load-info-json";

/// What yt-dlp writes for a field it does not have.
pub const MISSING: &str = "NA";

/// For a yt-dlp that is started ahead. It then reads the real options as text, as if they were in its file of settings.
pub const WAITING: [&str; 3] = ["--ignore-config", "--config-locations", "-"];

pub const VERSION: [&str; 2] = ["--ignore-config", "--version"];

/// The sites that can be searched, by what yt-dlp calls their search.
pub const SEARCHES: [(&str, &str); 2] = [("youtube", "ytsearch"), ("soundcloud", "scsearch")];

/// The same options for a yt-dlp that is waiting, or None when they are not for one.
pub fn as_text<T: AsRef<str>>(arguments: &[T]) -> Option<String> {
    let [first @ .., mark, end] = arguments else { return None };
    let (mark, end) = (mark.as_ref(), end.as_ref());
    // Only what ends with a link. In a file of settings "--" would also hide what comes behind it, and a link with http
    // in front is never an option.
    if first.is_empty() || !(mark == FROM_ANSWER || mark == "--" && starts_with(end, "http")) {
        return None;
    }
    let mut text = String::new();
    let mark = (mark != "--").then_some(mark);
    for argument in first.iter().map(AsRef::as_ref).chain(mark).chain([end]) {
        if argument.contains('\0') {
            return None;
        }
        // As Python's shlex.quote writes it: nothing means anything between single quotes.
        text.push('\'');
        text.push_str(&argument.replace('\'', "'\"'\"'"));
        text.push_str("'\n");
    }
    Some(text)
}

/// The list while it grows.
#[derive(Default)]
struct Args(Vec<String>);

impl Args {
    fn add<const N: usize>(&mut self, more: [&str; N]) {
        self.0.extend(more.map(str::to_owned));
    }

    fn end(&mut self, link: &str) -> Result<(), Wrong> {
        let Some(clean) = links::try_clean(link) else { return wrong("Not a web address.") };
        self.add(["--", &clean]);
        Ok(())
    }

    /// The last ones of a download: what somebody passed on, and what it is about.
    fn finish(mut self, request: &DownloadRequest) -> Result<Vec<String>, Wrong> {
        self.0.extend(passed_on::read(&request.choice.more)?);
        match &request.answer_file {
            Some(answer) => self.add([FROM_ANSWER, answer]),
            None => self.end(&request.link)?,
        }
        Ok(self.0)
    }
}

/// Asks what a link leads to. A list comes back with its entries only, which is fast.
pub fn probe(link: &str, setup: &YtDlpSetup, whole_list: bool) -> Result<Vec<String>, Wrong> {
    let mut args = common(setup);
    args.add(["--dump-single-json", "--flat-playlist", "--no-warnings"]);
    args.add([if whole_list { "--yes-playlist" } else { "--no-playlist" }]);
    args.end(link)?;
    Ok(args.0)
}

/// Looks for words on a site. Only a site of [`SEARCHES`], and the words can't end the search or begin an option.
pub fn search(words: &str, site: &str, most: i32, setup: &YtDlpSetup) -> Result<Vec<String>, Wrong> {
    let words: Vec<&str> = words.split(|c: char| c.is_control() || c == ' ').filter(|word| !word.is_empty()).collect();
    let mut plain = words.join(" ");
    let search = SEARCHES.iter().find(|(name, _)| name.eq_ignore_ascii_case(site));
    let (false, Some((_, search))) = (plain.is_empty(), search) else { return wrong("Nothing to look for.") };
    let mut used = 0;
    let end = plain.char_indices().find(|(_, letter)| {
        used += letter.len_utf16();
        used > 300
    });
    if let Some((end, _)) = end {
        plain.truncate(end);
    }
    let mut args = common(setup);
    args.add(["--dump-single-json", "--flat-playlist", "--no-warnings", "--"]);
    args.add([&format!("{search}{}:{plain}", most.clamp(1, 100))]);
    Ok(args.0)
}

/// "%(name)j" for each: as JSON, so that any title survives any console.
fn printed(names: &[&str]) -> String {
    names.iter().map(|name| format!("\t%({name})j")).collect()
}

pub fn download(request: &DownloadRequest, setup: &YtDlpSetup) -> Result<Vec<String>, Wrong> {
    let mut args = common(setup);
    let choice = &request.choice;

    args.add(["--newline", "--progress", "--no-simulate", "--progress-delta", "0.25"]);
    let progress = [
        "status",
        "downloaded_bytes",
        "total_bytes",
        "total_bytes_estimate",
        "speed",
        "eta",
        "fragment_index",
        "fragment_count",
    ];
    let progress: String = progress.iter().map(|name| format!("\t%(progress.{name})s")).collect();
    args.add(["--progress-template", &format!("download:{PROGRESS_MARK}{progress}")]);
    let step = format!("postprocess:{STEP_MARK}\t%(progress.postprocessor)s\t%(progress.status)s");
    args.add(["--progress-template", &step]);
    // Without a video there is no path. Then the place only says that the rest of the line is there.
    let (when, path) =
        if choice.only_subtitles { ("before_dl", "\"subtitles\"") } else { ("after_move", "%(filepath)j") };
    let details = printed(&[
        "title",
        "section_title",
        "section_start",
        "section_end",
        "id",
        "playlist_index",
        "uploader,channel,creator",
        "upload_date",
        "extractor_key",
        "width",
        "height",
    ]);
    args.add(["--print", &format!("{when}:{FILE_MARK}\t{path}{details}")]);

    // In the work folder the names are short and plain. The real name is given when the file is moved into place.
    args.add(["--paths", &request.work_folder]);
    args.add(["--output", "%(autonumber)s-%(section_number|0)s-%(id).60B.%(ext)s"]);
    args.add(["--restrict-filenames", "--windows-filenames", "--no-mtime", "--continue", "--part"]);
    args.add([
        "--retries",
        "10",
        "--fragment-retries",
        "10",
        "--retry-sleep",
        "exp=1:5",
        "--concurrent-fragments",
        "4",
    ]);

    // FFmpeg writes a stream in a form that can be cut off at any time. It would keep 256 KB for itself first, which is
    // half a minute of sound.
    if request.live {
        args.add(["--downloader-args", "ffmpeg:-nostats -flush_packets 1"]);
    } else {
        args.add(["--match-filters", "!is_live"]);
    }

    match request.list_item {
        Some(item @ 1..) => args.add(["--yes-playlist", "--playlist-items", &item.to_string()]),
        // A link that turns out to be a list must not fetch all of it: which ones is chosen before.
        _ => args.add(["--no-playlist", "--playlist-items", "1"]),
    }

    if choice.only_subtitles {
        args.add(["--skip-download", "--write-subs", "--write-auto-subs", "--convert-subs", "srt", "--sub-langs"]);
        let wanted = subtitle_list(&request.subtitle_languages, true);
        args.add([if wanted.is_empty() { "en,en-.*" } else { &wanted }]);
        return args.finish(request);
    }

    if choice.audio_only {
        add_sound(&mut args, choice)
    } else {
        add_picture(&mut args, choice)
    }

    if request.embed_details {
        args.add(["--embed-metadata"]);
    }
    if request.embed_chapters {
        args.add(["--embed-chapters"]);
    }
    // These two have no room for a picture.
    let has_room = if choice.audio_only { choice.audio != AudioKind::Wav } else { choice.video != VideoKind::WebM };
    if request.embed_cover && has_room {
        args.add(["--embed-thumbnail"]);
        // Music players show a square. One that is a JPG already would not be made again, and so not be cut.
        if choice.audio_only {
            args.add(["--convert-thumbnails", "jpg>png/jpeg>png/jpg", "--postprocessor-args"]);
            args.add([r#"ThumbnailsConvertor+ffmpeg_o:-q:v 2 -vf "crop=min(iw\,ih):min(iw\,ih)""#]);
        }
    }
    if (request.embed_subtitles || request.subtitle_files) && !choice.audio_only {
        let languages = subtitle_list(&request.subtitle_languages, request.auto_subtitles);
        if !languages.is_empty() {
            if request.subtitle_files {
                args.add(["--write-subs", "--convert-subs", "srt"]);
            }
            if request.embed_subtitles {
                args.add(["--embed-subs"]);
            }
            if request.auto_subtitles {
                args.add(["--write-auto-subs"]);
            }
            args.add(["--sub-langs", &languages]);
        }
    }
    match choice.sponsors {
        SponsorParts::Keep => {}
        SponsorParts::Mark => args.add(["--sponsorblock-mark", "sponsor"]),
        SponsorParts::Remove => args.add(["--sponsorblock-remove", "sponsor"]),
        SponsorParts::More => args.add(["--sponsorblock-remove", "sponsor,selfpromo,interaction,intro,outro"]),
    }

    if let Some(part) = choice.part.as_ref().filter(|part| !part.is_empty()) {
        for chapter in &part.chapters {
            args.add(["--download-sections", &format!("^{}$", escape_for_python(chapter))]);
        }
        if part.chapters.is_empty() {
            let to = part.end.map_or("inf".to_owned(), clock);
            args.add(["--download-sections", &format!("*{}-{to}", clock(part.start.unwrap_or(0.0)))]);
            // Without this the cut lands on the nearest full picture, seconds away from what was asked for.
            args.add(["--force-keyframes-at-cuts"]);
        }
    }

    if let Some(limit @ 1..) = request.speed_limit {
        args.add(["--limit-rate", &limit.to_string()]);
    }
    args.finish(request)
}

/// What limits a format to the language that was asked for, or nothing.
fn spoken(choice: &DownloadChoice) -> String {
    let code = &choice.sound_language;
    let good = code.len() <= 12
        && code.starts_with(|c: char| c.is_ascii_alphabetic())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if good { format!("[language^={code}]") } else { String::new() }
}

fn add_sound(args: &mut Args, choice: &DownloadChoice) {
    let spoken = spoken(choice);
    let first = if spoken.is_empty() { String::new() } else { format!("ba{spoken}/b{spoken}/") };
    let format = match choice.audio {
        AudioKind::M4a => "ba[ext=m4a]/ba[acodec^=mp4a]/ba/b",
        AudioKind::Opus => "ba[acodec=opus]/ba/b",
        _ => "ba/b",
    };
    args.add(["--format", &format!("{first}{format}"), "--extract-audio"]);
    if choice.audio != AudioKind::Original {
        args.add(["--audio-format", &choice.audio.name().to_ascii_lowercase()]);
    }
    if has_rate(choice.audio) {
        args.add(["--audio-quality", &choice.audio_rate.map_or("0".to_owned(), |rate| format!("{rate}K"))]);
        // What is in the right form already is not made again, so the size has to be right from the start.
        if let (Some(most), AudioKind::M4a | AudioKind::Opus) = (choice.audio_rate, choice.audio) {
            args.add(["--format-sort", &format!("lang,abr:{most}")]);
        }
    }
}

fn add_picture(args: &mut Args, choice: &DownloadChoice) {
    // "-sr" is a picture the site made bigger itself. It is only taken when there is nothing else.
    let mut formats = "bv*[format_id!$=-sr]+ba/b[format_id!$=-sr]/bv*+ba/b".to_owned();
    // When nobody asked for a size, the largest that plays everywhere, unless that one is small.
    if choice.max_height.is_none() && !choice.any_codec && choice.video != VideoKind::WebM {
        let plain = format!("[format_id!$=-sr][vcodec~='^(avc|h264)'][height>={LEAST_GOOD}][width>={LEAST_GOOD}]");
        formats = format!("bv*{plain}+ba/b{plain}/{formats}");
    }
    // First all of these in the language that was asked for, then as the site has them.
    let spoken = spoken(choice);
    if !spoken.is_empty() {
        let first: String = formats.split('/').map(|format| format!("{format}{spoken}/")).collect();
        formats = first + &formats;
    }
    args.add(["--format", &formats]);
    // The original language before a dubbed one. The largest picture up to the one asked for ("res" is its shorter
    // side); then smooth before choppy; then H.264 and AAC, which play everywhere, before codecs that only newer
    // devices know.
    let height = choice.max_height.filter(|most| *most > 0).map_or("res".to_owned(), |most| format!("res:{most}"));
    if choice.video == VideoKind::WebM {
        args.add(["--prefer-free-formats", "--format-sort", &format!("lang,{height},fps,ext")]);
        args.add(["--merge-output-format", "webm/mkv", "--remux-video", "webm>webm/mkv"]);
        return;
    }
    args.add(["--format-sort", &format!("lang,{height},fps,vcodec:h264,acodec:aac")]);
    if choice.video == VideoKind::Mkv {
        args.add(["--merge-output-format", "mkv", "--remux-video", "mkv"]);
    } else {
        // Whatever is not an MP4 gets room for the cover first, and becomes an MP4 at the end. See Fetcher.
        args.add(["--merge-output-format", "mp4/mkv", "--remux-video", "mp4>mp4/mov>mov/mkv"]);
    }
}

fn common(setup: &YtDlpSetup) -> Args {
    // The person's own yt-dlp settings and plugins stay out of it: the app has to behave the same for everyone.
    let mut args = Args::default();
    args.add(["--ignore-config", "--no-plugin-dirs", "--encoding", "utf-8", "--color", "never"]);
    args.add(["--socket-timeout", "20"]);
    fn set(value: &Option<String>) -> Option<&str> {
        value.as_deref().filter(|value| !value.is_empty())
    }
    if let Some(folder) = set(&setup.cache_folder) {
        args.add(["--cache-dir", folder]);
    }
    if let Some(folder) = set(&setup.ffmpeg_folder) {
        args.add(["--ffmpeg-location", folder]);
    }
    if let Some(path) = set(&setup.deno_path) {
        args.add(["--js-runtimes", &format!("deno:{path}")]);
    }
    if let Some(browser) = set(&setup.cookies_from_browser).filter(|browser| BROWSERS.contains(browser)) {
        args.add(["--cookies-from-browser", browser]);
    }
    args
}

/// "en" also takes "en-US" and "en-GB". With those of a computer not "en-de": every one of them is there in a hundred
/// languages.
fn subtitle_list(languages: &[String], automatic: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for code in languages.iter().map(|language| language.trim()) {
        let good = length(code) <= 12
            && code.starts_with(|c: char| c.is_ascii_alphabetic())
            && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !good {
            continue;
        }
        let near = if automatic { "-(orig|[A-Z][A-Z])" } else { "-.*" };
        for part in [code.to_owned(), format!("{code}{near}")] {
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
    }
    parts.join(",")
}

/// 1:02:03.5 for yt-dlp's time ranges.
pub(crate) fn clock(seconds: f64) -> String {
    let seconds = if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
    let whole = seconds.floor() as i64;
    let rest = seconds - whole as f64;
    let mut text = format!("{}:{:02}:{:02}", whole / 3600, whole / 60 % 60, whole % 60);
    if rest >= 0.001 {
        // .NET's ".###": without the zero in front, and without those at the end.
        text.push_str(rounded(rest, 3).trim_start_matches('0').trim_end_matches('0').trim_end_matches('.'));
    }
    text
}

/// A chapter title as a pattern that matches only itself, the way Python's re.escape writes it.
pub(crate) fn escape_for_python(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 8);
    for letter in text.chars() {
        if letter.is_ascii() && !letter.is_ascii_alphanumeric() && letter != '_' {
            escaped.push('\\');
        }
        escaped.push(letter);
    }
    escaped
}
