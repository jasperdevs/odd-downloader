//! What `--json` writes. These names are a promise: more may come, but none goes, changes, or means something else.
//! docs/COMMANDS.md lists them, and a test compares. The list of the window has its own, [`odd_queue::QueueRow`].

use odd_base::Moment;
use serde::Serialize;

/// One file, or one link that did not work.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GotRow {
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub already_there: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// What --dry-run would get.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanRow {
    pub link: String,
    pub title: String,
    pub folder: String,
    pub quality: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    pub already_there: bool,
}

/// What a link leads to.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoRow {
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub videos: Option<Vec<VideoRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualities: Option<Vec<QualityRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapters: Option<Vec<ChapterRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitles: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// One video of a playlist.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoRow {
    pub number: i32,
    pub title: String,
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
}

/// One size of a video.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames_per_second: Option<i32>,
    pub codec: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<i64>,
    pub plays_everywhere: bool,
}

/// One chapter of a video.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterRow {
    pub title: String,
    pub start: f64,
    pub end: f64,
}

/// One video that a search found.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundRow {
    pub number: i32,
    pub title: String,
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// One playlist or channel that is followed.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowRow {
    pub number: usize,
    pub title: String,
    pub link: String,
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub looked_at: Option<Moment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// One preset.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetRow {
    pub name: String,
    pub kind: &'static str,
    pub quality: String,
    pub format: String,
    pub folder: String,
}

/// One setting.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingRow {
    pub name: &'static str,
    pub value: String,
    pub title: &'static str,
    pub values: &'static str,
}

/// The app, or one helper.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartRow {
    pub name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_new: Option<bool>,
}
