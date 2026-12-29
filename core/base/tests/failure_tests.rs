use odd_base::Named;
use odd_base::failure_words;
use odd_base::failures::{self, FailureKind};

#[test]
fn says_why() {
    for (line, expected) in [
        (
            "ERROR: [youtube] a: Private video. Sign in if you've been granted access to this video. Use --cookies-from-browser or --cookies for the authentication.",
            FailureKind::Private,
        ),
        (
            "ERROR: [youtube] a: Sign in to confirm you’re not a bot. Use --cookies-from-browser or --cookies for the authentication.",
            FailureKind::NeedsSignIn,
        ),
        (
            "ERROR: [youtube] a: Sign in to confirm your age. This video may be inappropriate for some users.",
            FailureKind::NeedsSignIn,
        ),
        (
            "ERROR: [youtube] a: Join this channel to get access to members-only content like this video, and other exclusive perks.",
            FailureKind::NeedsSignIn,
        ),
        ("ERROR: [youtube] a: Video unavailable", FailureKind::Removed),
        (
            "ERROR: [youtube] a: Video unavailable. The uploader has not made this video available in your country",
            FailureKind::NotInCountry,
        ),
        (
            "ERROR: [x] a: This video is not available from your location due to geo restriction",
            FailureKind::NotInCountry,
        ),
        ("ERROR: [x] a: This video is DRM protected", FailureKind::Protected),
        ("ERROR: Unsupported URL: https://example.com/", FailureKind::NotSupported),
        ("ERROR: \r[download] Got error: Did not get any data blocks", FailureKind::NothingThere),
        (
            "ERROR: [x] a: No video formats found!; please report this issue on  https://github.com/yt-dlp/yt-dlp/issues",
            FailureKind::NothingThere,
        ),
        (
            "ERROR: [x] a: Unable to extract title; please report this issue on  https://github.com/yt-dlp/yt-dlp/issues",
            FailureKind::SiteChanged,
        ),
        (
            "ERROR: [generic] nothing: Unable to download webpage: HTTP Error 404: Not Found (caused by <HTTPError 404: Not Found>)",
            FailureKind::Removed,
        ),
        (
            "ERROR: [x] a: Unable to download webpage: HTTP Error 429: Too Many Requests (caused by <HTTPError 429: Too Many Requests>)",
            FailureKind::TooManyRequests,
        ),
        ("ERROR: unable to download video data: HTTP Error 403: Forbidden", FailureKind::Refused),
        (
            "ERROR: [x] a: Unable to download webpage: [Errno 11001] getaddrinfo failed (caused by TransportError('[Errno 11001] getaddrinfo failed'))",
            FailureKind::NoNetwork,
        ),
        ("ERROR: unable to write data: [Errno 28] No space left on device", FailureKind::DiskFull),
        ("ERROR: unable to open for writing: [Errno 13] Permission denied: 'x'", FailureKind::CannotWrite),
        (
            "ERROR: ffmpeg not found. Please install or provide the path using --ffmpeg-location",
            FailureKind::HelperMissing,
        ),
        (
            "ERROR: [x] a: Requested format is not available. Use --list-formats for a list of available formats",
            FailureKind::FormatGone,
        ),
        ("ERROR: [youtube] a: This live event will begin in 3 hours.", FailureKind::NotStarted),
        (
            "ERROR: Could not copy Chrome cookie database. See  https://github.com/yt-dlp/yt-dlp/issues/7271  for more info",
            FailureKind::BrowserLocked,
        ),
        (
            "ERROR: Failed to decrypt with DPAPI. See  https://github.com/yt-dlp/yt-dlp/issues/10927  for more info",
            FailureKind::BrowserLocked,
        ),
        ("ERROR: something new", FailureKind::Unknown),
        ("", FailureKind::Unknown),
    ] {
        assert_eq!(failures::read(&[line]).kind, expected, "{line}");
    }
}

#[test]
fn an_error_explains_more_than_a_warning() {
    let failure = failures::read(&[
        "WARNING: [youtube] a: Signature solving failed: Some (or all) formats may be missing.",
        "ERROR: [youtube] a: Private video",
    ]);
    assert_eq!(failure.kind, FailureKind::Private);
    assert!(failure.detail.starts_with("ERROR"));
}

#[test]
fn every_reason_has_words() {
    for kind in FailureKind::ALL {
        let (title, help) = failure_words::say(*kind);
        assert!(!title.is_empty());
        assert!(!format!("{title}{help}").contains('—'));
    }
}
