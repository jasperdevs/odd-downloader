//! Reads the lines OddDownloader asked yt-dlp to write. See [`crate::yt_dlp_args::download`].

use crate::choices::name_of;
use crate::json::printed;
use crate::named::named;
use crate::text::read_number;
use crate::yt_dlp_args::{FILE_MARK, MISSING, PROGRESS_MARK, STEP_MARK};

named! {
    pub enum Step { #[default] Loading, Joining, MakingAudio, WritingDetails, Cutting, Converting, Finishing, Recording }
}

/// One line of progress from yt-dlp.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LoadLine {
    pub finished: bool,
    pub bytes: i64,
    pub total: Option<i64>,
    pub bytes_per_second: Option<f64>,
    pub seconds_left: Option<f64>,
    pub piece: Option<i32>,
    pub pieces: Option<i32>,
}

/// A finished file, as yt-dlp named it in the work folder, and what the real name is made of.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FinishedFile {
    pub path: String,
    pub title: String,
    pub section_title: String,
    pub section_start: Option<f64>,
    pub section_end: Option<f64>,
    pub id: String,
    pub list_number: Option<i32>,
    pub author: String,
    /// The day it was put on the site, as 20261224, or empty.
    pub date: String,
    pub site: String,
    /// The shorter side of the picture, which is what "1080p" means.
    pub size: Option<i32>,
}

/// The fields behind a mark, when there are at least so many.
fn fields<'a>(line: &'a str, mark: &str, least: usize) -> Option<Vec<&'a str>> {
    let fields: Vec<_> = line.strip_prefix(mark)?.strip_prefix('\t')?.split('\t').collect();
    (fields.len() >= least).then_some(fields)
}

pub fn try_load(line: &str) -> Option<LoadLine> {
    let fields = fields(line, PROGRESS_MARK, 8)?;
    Some(LoadLine {
        finished: fields[0] == "finished",
        bytes: whole(fields[1]).unwrap_or(0),
        total: whole(fields[2]).or_else(|| whole(fields[3])).filter(|total| *total > 0),
        bytes_per_second: number(fields[4]).filter(|speed| *speed > 0.0),
        seconds_left: number(fields[5]).filter(|left| *left >= 0.0),
        piece: whole(fields[6]).map(|piece| piece as i32),
        pieces: whole(fields[7]).map(|pieces| pieces as i32),
    })
}

/// The step, and whether it begins now.
pub fn try_step(line: &str) -> Option<(Step, bool)> {
    let fields = fields(line, STEP_MARK, 2)?;
    let step = match fields[0] {
        "Merger" => Step::Joining,
        "ExtractAudio" | "FFmpegExtractAudio" => Step::MakingAudio,
        "VideoConvertor" | "VideoRemuxer" => Step::Converting,
        "Metadata"
        | "EmbedThumbnail"
        | "EmbedSubtitle"
        | "FFmpegMetadata"
        | "FFmpegEmbedSubtitle"
        | "ThumbnailsConvertor" => Step::WritingDetails,
        "ModifyChapters" | "SplitChapters" => Step::Cutting,
        _ => Step::Finishing,
    };
    Some((step, fields[1] == "started"))
}

pub fn try_file(line: &str) -> Option<FinishedFile> {
    let fields = fields(line, FILE_MARK, 7)?;
    let path = text(fields[0])?;
    if path.is_empty() {
        return None;
    }
    let mut file = FinishedFile {
        path,
        title: text(fields[1])?,
        section_title: text(fields[2])?,
        section_start: read_number(fields[3]),
        section_end: read_number(fields[4]),
        id: text(fields[5])?,
        list_number: read_number(fields[6]).map(|number| number as i32),
        ..FinishedFile::default()
    };
    // Those of an older version end here.
    if fields.len() >= 12 {
        file.author = text(fields[7])?;
        file.date = text(fields[8])?;
        file.site = text(fields[9])?;
        let side = |at: usize| read_number(fields[at]).filter(|side| *side > 0.0).map(|side| side as i32);
        file.size = side(10).zip(side(11)).and_then(|(width, height)| name_of(Some(width), Some(height)));
    }
    Some(file)
}

/// The fields were written as JSON, so that any title survives any console: only plain letters are used.
fn text(json: &str) -> Option<String> {
    if json == MISSING || json == "null" { Some(String::new()) } else { printed(json) }
}

fn number(text: &str) -> Option<f64> {
    if text == MISSING { None } else { read_number(text) }
}

fn whole(text: &str) -> Option<i64> {
    number(text).filter(|number| (0.0..1e18).contains(number)).map(|number| number as i64)
}

/// Turns the progress of several files (picture, then sound) into one bar that only moves forward.
#[derive(Debug, Clone, Default)]
pub struct ProgressMeter {
    expected_bytes: Option<i64>,
    done: i64,
    current: i64,
    current_total: Option<i64>,
    shown: f64,
    bytes_per_second: Option<f64>,
    seconds_left: Option<f64>,
    share: Option<f64>,
}

impl ProgressMeter {
    pub fn new(expected_bytes: Option<i64>) -> Self {
        Self { expected_bytes, ..Self::default() }
    }

    pub fn bytes(&self) -> i64 {
        self.done.wrapping_add(self.current)
    }

    pub fn bytes_per_second(&self) -> Option<f64> {
        self.bytes_per_second
    }

    pub fn seconds_left(&self) -> Option<f64> {
        self.seconds_left
    }

    /// From 0 to 1, or None when nobody knows how much there is.
    pub fn share(&self) -> Option<f64> {
        self.share
    }

    pub fn add(&mut self, line: LoadLine) {
        // The count starts again: the next file has begun.
        if line.bytes < self.current && !line.finished {
            self.done = self.done.wrapping_add(self.current.max(self.current_total.unwrap_or(0)));
        }

        self.current = line.bytes;
        self.current_total = line.total;
        self.bytes_per_second = line.bytes_per_second.filter(|_| !line.finished);

        if line.finished {
            self.done = self.done.wrapping_add(self.current.max(0));
            self.current = 0;
            self.current_total = None;
        }

        let known = self.done.wrapping_add(self.current_total.unwrap_or(self.current));
        let total = match (self.expected_bytes, self.current_total) {
            (Some(expected @ 1..), _) => Some(expected.max(known)),
            (_, Some(1..)) => Some(known),
            _ => None,
        };
        let Some(total) = total.filter(|total| *total > 0) else {
            self.share = None;
            self.seconds_left = None;
            return;
        };
        // Just under full until the file is really in place.
        self.shown = self.shown.max((self.bytes() as f64 / total as f64).min(0.99));
        self.share = Some(self.shown);
        let left = total.wrapping_sub(self.bytes());
        self.seconds_left = match self.bytes_per_second.filter(|speed| *speed > 0.0 && left > 0) {
            Some(speed) => Some(left as f64 / speed),
            None => line.seconds_left.filter(|_| !line.finished),
        };
    }
}
