//! Gives a file that is here another form, with FFmpeg. What fits into the new form is taken as it is, which takes a
//! moment and loses nothing. Only the rest is made anew.

use odd_base::choices::{AudioKind, DownloadChoice, VideoKind, name_of};
use odd_tools::{Error, Processor, Runner, Stop};
use serde::Serialize;
use serde_json::Value;
use std::io;
use std::path::Path;
use std::sync::LazyLock;

/// What ffprobe says is in a file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileParts {
    pub video: String,
    pub audio: String,
    pub size: Option<i32>,
    pub seconds: Option<f64>,
    /// The place of the cover among the pictures, or None.
    pub cover: Option<usize>,
    /// The place of the film among the pictures: a cover can come first.
    pub film: usize,
    /// The places of subtitles that are text. Those that are pictures fit into few files.
    pub subtitles: Vec<usize>,
}

impl FileParts {
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        let all: Value = serde_json::from_str(json)?;
        let text = |of: &Value, name: &str| of.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
        let mut parts = Self::default();
        let (mut pictures, mut subtitles) = (0, 0);
        for stream in all.get("streams").and_then(Value::as_array).into_iter().flatten() {
            let codec = text(stream, "codec_name");
            match &*text(stream, "codec_type") {
                "video" => {
                    let is_cover = stream["disposition"]["attached_pic"].as_f64() == Some(1.0);
                    if is_cover {
                        parts.cover = parts.cover.or(Some(pictures));
                    } else if parts.video.is_empty() {
                        let side =
                            |name: &str| stream[name].as_f64().filter(|side| *side > 0.0).map(|side| side as i32);
                        parts.video = codec;
                        parts.film = pictures;
                        parts.size = side("width").zip(side("height")).and_then(|(w, h)| name_of(Some(w), Some(h)));
                    }
                    pictures += 1;
                }
                "audio" if parts.audio.is_empty() => parts.audio = codec,
                "subtitle" => {
                    if matches!(&*codec, "subrip" | "ass" | "ssa" | "mov_text" | "webvtt" | "text") {
                        parts.subtitles.push(subtitles);
                    }
                    subtitles += 1;
                }
                _ => {}
            }
        }
        let length = text(&all["format"], "duration").trim().parse::<f64>().ok();
        parts.seconds = length.filter(|length| length.is_finite() && *length > 0.0);
        Ok(parts)
    }
}

pub const PROGRESS_MARK: &str = "out_time_us=";

/// A file that only says it is a video must not send FFmpeg to the web.
const ONLY_FILES: [&str; 2] = ["-protocol_whitelist", "file,pipe,crypto,data"];

/// The FFmpeg for Windows on ARM can't make VP9. AV1 fits into WebM as well.
pub fn has_vp9() -> bool {
    static HAS: LazyLock<bool> = LazyLock::new(|| !(cfg!(windows) && Processor::here() == Processor::Arm64));
    *HAS
}

struct Args(Vec<String>);

impl Args {
    fn add<const N: usize>(&mut self, more: [&str; N]) {
        self.0.extend(more.map(str::to_owned));
    }
}

pub fn probe(file: &str) -> Vec<String> {
    let mut args = Args(Vec::new());
    args.add(["-v", "error"]);
    args.add(ONLY_FILES);
    args.add([
        "-show_entries",
        "stream=codec_type,codec_name,width,height:stream_disposition=attached_pic:format=duration",
        "-of",
        "json",
        "-i",
        file,
    ]);
    args.0
}

/// `everywhere`: the new file has to play on old devices too. Else it only has to be of the right kind.
pub fn arguments(from: &str, to: &str, parts: &FileParts, choice: &DownloadChoice, everywhere: bool) -> Vec<String> {
    let mut args = Args(Vec::new());
    args.add(["-hide_banner", "-nostdin", "-y", "-v", "error", "-nostats", "-progress", "pipe:1"]);
    args.add(ONLY_FILES);
    args.add(["-i", from, "-map_metadata", "0", "-map_chapters", "0"]);
    if choice.audio_only {
        sound(&mut args, parts, choice)
    } else {
        film(&mut args, parts, choice, everywhere)
    }
    args.add([to]);
    args.0
}

fn sound(args: &mut Args, parts: &FileParts, choice: &DownloadChoice) {
    let kind = choice.audio;
    let rate = |usual: i32| format!("{}k", choice.audio_rate.unwrap_or(usual));
    args.add(["-map", "0:a:0"]);
    match (kind, &*parts.audio) {
        (AudioKind::Mp3, "mp3") | (AudioKind::M4a, "aac" | "alac") | (AudioKind::Opus, "opus") => {
            args.add(["-c:a", "copy"]);
        }
        (AudioKind::Mp3, _) if choice.audio_rate.is_some() => args.add(["-c:a", "libmp3lame", "-b:a", &rate(0)]),
        (AudioKind::Mp3, _) => args.add(["-c:a", "libmp3lame", "-q:a", "0"]),
        (AudioKind::M4a, _) => args.add(["-c:a", "aac", "-b:a", &rate(192)]),
        (AudioKind::Opus, _) => args.add(["-c:a", "libopus", "-b:a", &rate(160)]),
        (AudioKind::Flac, _) => args.add(["-c:a", "flac"]),
        (AudioKind::Wav, _) => args.add(["-c:a", "pcm_s16le"]),
        (AudioKind::Original, _) => args.add(["-c:a", "copy"]),
    }
    if let Some(cover) = parts.cover
        && matches!(kind, AudioKind::Mp3 | AudioKind::M4a | AudioKind::Flac)
    {
        args.add(["-map", &format!("0:v:{cover}"), "-c:v", "copy", "-disposition:v:0", "attached_pic"]);
    }
    if kind == AudioKind::Mp3 {
        args.add(["-id3v2_version", "3"]);
    }
}

fn film(args: &mut Args, parts: &FileParts, choice: &DownloadChoice, everywhere: bool) {
    args.add(["-map", &format!("0:v:{}", parts.film), "-map", "0:a:0?"]);
    match (choice.video, &*parts.video) {
        (VideoKind::Mkv, _) | (VideoKind::WebM, "vp8" | "vp9" | "av1") | (VideoKind::Mp4, "h264") => {
            args.add(["-c:v:0", "copy"]);
        }
        (VideoKind::Mp4, "hevc" | "av1" | "vp9") if !everywhere => args.add(["-c:v:0", "copy"]),
        (VideoKind::WebM, _) if has_vp9() => {
            args.add(["-c:v:0", "libvpx-vp9", "-crf", "31", "-b:v", "0", "-row-mt", "1", "-deadline", "good"]);
            args.add(["-cpu-used", "4", "-pix_fmt", "yuv420p"]);
        }
        (VideoKind::WebM, _) => {
            args.add(["-c:v:0", "libsvtav1", "-crf", "32", "-preset", "8", "-pix_fmt", "yuv420p"]);
        }
        (VideoKind::Mp4, _) => {
            args.add(["-c:v:0", "libx264", "-crf", "20", "-preset", "fast", "-pix_fmt", "yuv420p"]);
            args.add(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"]);
        }
    }
    match (choice.video, &*parts.audio) {
        (VideoKind::Mkv, _) | (VideoKind::WebM, "opus" | "vorbis" | "") | (VideoKind::Mp4, "aac" | "mp3" | "") => {
            args.add(["-c:a", "copy"]);
        }
        (VideoKind::Mp4, "opus" | "ac3" | "eac3" | "alac" | "flac") if !everywhere => args.add(["-c:a", "copy"]),
        (VideoKind::WebM, _) => args.add(["-c:a", "libopus", "-b:a", "160k"]),
        (VideoKind::Mp4, _) => args.add(["-c:a", "aac", "-b:a", "192k"]),
    }
    for subtitle in &parts.subtitles {
        args.add(["-map", &format!("0:s:{subtitle}")]);
    }
    if !parts.subtitles.is_empty() {
        let kind = match choice.video {
            VideoKind::Mkv => "srt",
            VideoKind::WebM => "webvtt",
            VideoKind::Mp4 => "mov_text",
        };
        args.add(["-c:s", kind]);
    }
    if choice.video == VideoKind::Mp4 {
        if let Some(cover) = parts.cover {
            args.add(["-map", &format!("0:v:{cover}"), "-c:v:1", "copy", "-disposition:v:1", "attached_pic"]);
        }
        args.add(["-movflags", "+faststart"]);
    }
}

/// True when the film itself has to be made anew, which takes long.
pub fn is_slow(arguments: &[String]) -> bool {
    arguments.iter().any(|argument| matches!(&**argument, "libx264" | "libvpx-vp9" | "libsvtav1"))
}

/// How many seconds of the film are done, from one line that FFmpeg writes, or None.
pub fn done(line: &str) -> Option<f64> {
    let microseconds: i64 = line.strip_prefix(PROGRESS_MARK)?.parse().ok()?;
    (microseconds >= 0).then_some(microseconds as f64 / 1e6)
}

fn trouble<T>(what: &str) -> Result<T, Error> {
    Err(Error::Io(io::Error::other(what)))
}

/// What is in a file. An [`Error::Io`] when it is not a video or a sound.
pub fn look(runner: &dyn Runner, ffmpeg: &Path, file: &str, stop: &Stop) -> Result<FileParts, Error> {
    const NOTHING: &str = "This is not a video or a sound.";
    let program = ffmpeg.with_file_name(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" });
    let known = runner.run(&program, &probe(file), None, stop, true)?;
    if known.exit_code != 0 {
        return trouble(known.errors.last().map_or(NOTHING, |line| line));
    }
    FileParts::parse(&known.output.join("\n")).or_else(|_| trouble(NOTHING))
}

/// Makes the new file, or gives an [`Error::Io`] with what FFmpeg said when that did not work.
///
/// ffprobe is beside `ffmpeg`. `report` gets how much is done, from 0 to 1, or None when nobody knows.
#[expect(clippy::too_many_arguments, reason = "each of them is something else")]
pub fn run(
    runner: &dyn Runner,
    ffmpeg: &Path,
    from: &str,
    to: &str,
    choice: &DownloadChoice,
    everywhere: bool,
    report: &dyn Fn(Option<f64>),
    stop: &Stop,
) -> Result<FileParts, Error> {
    let parts = look(runner, ffmpeg, from, stop)?;
    if choice.audio_only && parts.audio.is_empty() {
        return trouble("There is no sound in this file.");
    }
    if !choice.audio_only && parts.video.is_empty() {
        return trouble("There is no picture in this file.");
    }

    report(None);
    let tell = |line: &str| {
        if let Some((done, all)) = done(line).zip(parts.seconds) {
            report(Some((done / all).clamp(0.0, 0.99)));
        }
    };
    let made = runner.run(ffmpeg, &arguments(from, to, &parts, choice, everywhere), Some(&tell), stop, false)?;
    if made.exit_code == 0 && crate::paths::is_file(to) {
        return Ok(parts);
    }
    let last = made.errors.iter().rfind(|line| !line.trim().is_empty());
    trouble(last.map_or("FFmpeg ended without a file.", |line| line))
}
