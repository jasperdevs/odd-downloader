//! Why a link did not work. Reads yt-dlp's error lines. The texts are yt-dlp's own, checked against its source and
//! recorded output.

use crate::choices::or_default;
use crate::named::named;
use serde::{Deserialize, Serialize};

named! {
    /// Why a link did not work, in the terms a person thinks in.
    pub enum FailureKind {
    #[default]
    Unknown,
    Private,
    Removed,
    NeedsSignIn,
    NotInCountry,
    Protected,
    NotSupported,
    NothingThere,
    SiteChanged,
    TooManyRequests,
    Refused,
    NoNetwork,
    DiskFull,
    CannotWrite,
    HelperMissing,
    HelperBroken,
    LiveNow,

    /// A recording was ended before anything of the stream had come in.
    NothingRecorded,
    NotStarted,
    FormatGone,
    BrowserLocked,
    BadLink,
    Stopped,

    /// The file that was to be converted.
    FileGone,
    CannotConvert,
    NoSubtitles,
    }
}

named! {
    /// What might help, so that the window can offer it as a button.
    pub enum Remedy {
        #[default]
        None, TryAgain, TryLater, UpdateHelpers, TurnOnSignIn, CloseBrowser, FreeSpace, ChooseFolder, WaitUntilOver
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Failure {
    pub kind: FailureKind,
    pub remedy: Remedy,
    #[serde(deserialize_with = "or_default")]
    pub detail: String,
}

impl Failure {
    /// True when trying again by itself has a chance.
    pub fn worth_retrying(&self) -> bool {
        matches!(self.kind, FailureKind::NoNetwork | FailureKind::Unknown | FailureKind::Refused)
    }

    /// True when a newer yt-dlp is the likely cure.
    pub fn update_may_help(&self) -> bool {
        matches!(self.kind, FailureKind::SiteChanged | FailureKind::Refused | FailureKind::FormatGone)
    }
}

pub fn read<T: AsRef<str>>(error_lines: &[T]) -> Failure {
    let mut best: Option<Failure> = None;
    let mut last = "";
    for line in error_lines.iter().map(|line| line.as_ref().trim()).filter(|line| !line.is_empty()) {
        let is_error = line.starts_with("ERROR:");
        if is_error || last.is_empty() && !line.starts_with("WARNING:") {
            last = line;
        }
        // The first clear reason on an ERROR line wins; a warning only counts when nothing else explains it.
        if best.as_ref().is_some_and(|best| !is_error || best.detail.starts_with("ERROR:")) {
            continue;
        }
        if let Some((kind, remedy)) = classify(line) {
            best = Some(Failure { kind, remedy, detail: line.to_owned() });
        }
    }
    best.unwrap_or_else(|| Failure { kind: FailureKind::Unknown, remedy: Remedy::TryAgain, detail: last.to_owned() })
}

fn classify(line: &str) -> Option<(FailureKind, Remedy)> {
    // What is looked for is written small here, so that the line has to be made small only once.
    let small = line.to_ascii_lowercase();
    let has = |part: &str| small.contains(part);

    if has("does not pass filter (!is_live)") {
        return Some((FailureKind::LiveNow, Remedy::WaitUntilOver));
    }
    // Only that warning explains a failure which has no ERROR line of its own.
    if line.starts_with("WARNING:") {
        return None;
    }
    if has("no space left on device")
        || has("[errno 28]")
        || has("not enough space on the disk")
        || has("disk quota exceeded")
    {
        return Some((FailureKind::DiskFull, Remedy::FreeSpace));
    }

    if has("drm") || has("widevine") {
        return Some((FailureKind::Protected, Remedy::None));
    }

    if has("could not copy") && has("cookie")
        || has("database is locked")
        || has("failed to decrypt with dpapi")
        || has("could not find") && has("cookies database")
        || has("unsupported browser")
    {
        return Some((FailureKind::BrowserLocked, Remedy::CloseBrowser));
    }

    if has("this live event will begin")
        || has("premieres in")
        || has("this live event has not started")
        || has("is not currently live")
        || has("the channel is not currently live")
        || has("is offline")
    {
        return Some((FailureKind::NotStarted, Remedy::TryLater));
    }

    if has("private video")
        || has("video is private")
        || has("this video is private")
        || has("is private")
        || has("private account")
        || has("protected tweets")
        || has("this account is private")
    {
        return Some((FailureKind::Private, Remedy::TurnOnSignIn));
    }

    if has("in your country")
        || has("not available from your location")
        || has("geo restrict")
        || has("geo-restrict")
        || has("geo restriction")
        || has("georestricted")
        || has("geoblocked")
        || has("geo-blocked")
        || has("not available in your region")
        || has("is not available in your location")
        || has("available in your territory")
        || has("only available in")
    {
        return Some((FailureKind::NotInCountry, Remedy::None));
    }

    if has("sign in to confirm")
        || has("age-restricted")
        || has("age restricted")
        || has("confirm your age")
        || has("--cookies-from-browser")
        || has("--cookies ")
        || has("login required")
        || has("login required")
        || has("requires authentication")
        || has("members-only")
        || has("members only")
        || has("join this channel")
        || has("only available for registered users")
        || has("you need to log in")
        || has("requires login")
        || has("is only available to subscribers")
        || has("account credentials")
        || has("nsfw tweet")
        || has("premium") && has("only")
        || has("requires payment")
        || has("purchase")
        || has("rental")
    {
        return Some((FailureKind::NeedsSignIn, Remedy::TurnOnSignIn));
    }

    if has("http error 429") || has("too many requests") || has("rate-limit") || has("rate limit") {
        return Some((FailureKind::TooManyRequests, Remedy::TryLater));
    }

    if has("ffmpeg not found")
        || has("ffprobe and ffmpeg not found")
        || has("ffmpeg is not installed")
        || has("you have requested merging of multiple formats but ffmpeg is not installed")
        || has("ffprobe not found")
    {
        return Some((FailureKind::HelperMissing, Remedy::UpdateHelpers));
    }

    if has("video unavailable")
        || has("has been removed")
        || has("was removed")
        || has("been deleted")
        || has("no longer available")
        || has("has been terminated")
        || has("account associated with this video has been")
        || has("http error 404")
        || has("http error 410")
        || has("does not exist")
        || has("video not found")
        || has("this video is unavailable")
        || has("this video is not available")
        || has("copyright claim")
        || has("the uploader has not made this video available")
        || has("not found")
    {
        return Some((FailureKind::Removed, Remedy::None));
    }

    if has("unsupported url") {
        return Some((FailureKind::NotSupported, Remedy::UpdateHelpers));
    }

    if has("no video formats found")
        || has("no video could be found")
        || has("there is no video in this")
        || has("did not get any data blocks")
        || has("the downloaded file is empty")
        || has("there's no video in this")
        || has("no media found")
        || has("no formats found")
    {
        return Some((FailureKind::NothingThere, Remedy::None));
    }

    if has("is not a valid url") || has("invalid url") {
        return Some((FailureKind::BadLink, Remedy::None));
    }

    if has("requested format is not available") {
        return Some((FailureKind::FormatGone, Remedy::UpdateHelpers));
    }

    if has("postprocessing:") || has("conversion failed") || has("ffmpeg exited with code") {
        return Some((FailureKind::HelperBroken, Remedy::TryAgain));
    }

    if has("permission denied")
        || has("[errno 13]")
        || has("access is denied")
        || has("read-only file system")
        || has("[winerror 5]")
        || has("[winerror 32]")
        || has("unable to open for writing")
    {
        return Some((FailureKind::CannotWrite, Remedy::ChooseFolder));
    }

    if has("getaddrinfo failed")
        || has("name or service not known")
        || has("temporary failure in name resolution")
        || has("nodename nor servname")
        || has("network is unreachable")
        || has("no route to host")
        || has("connection refused")
        || has("timed out")
        || has("connection reset")
        || has("failed to resolve")
        || has("[errno 11001]")
        || has("[winerror 10060]")
        || has("[winerror 10061]")
        || has("[winerror 10054]")
        || has("unable to connect")
        || has("transporterror")
        || has("remote end closed connection")
        || has("ssl:")
        || has("incompleteread")
        || has("the read operation timed out")
    {
        return Some((FailureKind::NoNetwork, Remedy::TryAgain));
    }

    if has("unable to extract")
        || has("please report this issue")
        || has("nsig extraction failed")
        || has("signature extraction failed")
        || has("failed to parse json")
        || has("failed to extract")
        || has("confirm you are on the latest version")
        || has("an extractor error has occurred")
        || has("challenge solving failed")
        || has("no supported javascript runtime")
        || has("keyerror")
        || has("only images are available")
        || has("n challenge")
    {
        return Some((FailureKind::SiteChanged, Remedy::UpdateHelpers));
    }

    if has("http error 403")
        || has("http error 401")
        || has("forbidden")
        || has("http error 5")
        || has("blocked")
        || has("captcha")
        || has("cloudflare")
    {
        return Some((FailureKind::Refused, Remedy::UpdateHelpers));
    }

    None
}
