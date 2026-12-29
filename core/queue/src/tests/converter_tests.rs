use crate::converter::{FileParts, arguments, has_vp9, is_slow};
use odd_base::choices::{AudioKind, DownloadChoice, PartChoice, SponsorParts, VideoKind};
use odd_base::yt_dlp_args::{self, DownloadRequest, YtDlpSetup};
use odd_tools::{ProgramRunner, Runner, Stop};
use std::path::Path;

const PROBE: &str = r#"{"streams":[{"index":0,"codec_type":"video","codec_name":"VP","width":1920,"height":1080,"pix_fmt":"yuv420p","disposition":{"attached_pic":0}},{"index":1,"codec_type":"audio","codec_name":"AU","disposition":{"attached_pic":0}}],"format":{"duration":"12.5"}}"#;

#[test]
fn what_fits_is_copied() {
    for (video, audio, from, kind, end, slow) in [
        ("h264", "aac", "a.mkv", VideoKind::Mp4, ".mp4", false),
        ("vp9", "opus", "a.webm", VideoKind::Mp4, ".mp4", true),
        ("vp9", "opus", "a.mkv", VideoKind::WebM, ".webm", false),
        ("h264", "aac", "a.mp4", VideoKind::WebM, ".webm", true),
        ("vp9", "opus", "a.webm", VideoKind::Mkv, ".mkv", false),
    ] {
        let parts = FileParts::parse(&PROBE.replace("VP", video).replace("AU", audio)).unwrap();
        assert_eq!((Some(12.5), Some(1080)), (parts.seconds, parts.size));
        let to = format!("b{end}");
        let args = arguments(from, &to, &parts, &DownloadChoice { video: kind, ..DownloadChoice::default() }, true);
        assert_eq!(slow, is_slow(&args), "{from} to {to}");
        // Windows on ARM has no VP9 to write.
        assert!(!args.iter().any(|arg| arg == if has_vp9() { "libsvtav1" } else { "libvpx-vp9" }));
        assert_eq!(Some(&to), args.last());
    }
}

/// With a real yt-dlp in ODDDOWNLOADER_YTDLP, which reads all options before it says that there is no link.
#[test]
fn the_real_yt_dlp_knows_all_our_options() {
    let Some(program) = std::env::var_os("ODDDOWNLOADER_YTDLP") else { return };
    let usual = DownloadChoice::default;
    let videos = [VideoKind::Mp4, VideoKind::WebM, VideoKind::Mkv].map(|video| DownloadChoice {
        video,
        sponsors: SponsorParts::More,
        sound_language: "es".into(),
        ..usual()
    });
    use AudioKind::{Flac, M4a, Mp3, Opus, Original, Wav};
    let sounds = [Mp3, M4a, Opus, Flac, Wav, Original].map(|audio| DownloadChoice {
        audio_only: true,
        audio,
        audio_rate: Some(128),
        sponsors: SponsorParts::Mark,
        part: Some(PartChoice { start: Some(1.0), end: Some(2.0), ..PartChoice::default() }),
        ..usual()
    });
    let chapter = PartChoice { chapters: vec!["A (b)".into()], ..PartChoice::default() };
    let others = [
        DownloadChoice { only_subtitles: true, ..usual() },
        DownloadChoice {
            max_height: Some(720),
            part: Some(chapter),
            more: vec!["--retries".into(), "20".into()],
            ..usual()
        },
    ];
    for choice in videos.into_iter().chain(sounds).chain(others) {
        let request = DownloadRequest {
            link: "https://a.example/1".into(),
            work_folder: ".".into(),
            choice,
            embed_subtitles: true,
            subtitle_files: true,
            auto_subtitles: true,
            subtitle_languages: vec!["en".into()],
            speed_limit: Some(1_000_000),
            ..DownloadRequest::default()
        };
        let mut args = yt_dlp_args::download(&request, &YtDlpSetup::default()).unwrap();
        args.truncate(args.len() - 2);
        let result = ProgramRunner::new().run(Path::new(&program), &args, None, &Stop::new(), true).unwrap();
        let is_right = result.errors.iter().any(|line| line.contains("You must provide at least one URL"));
        assert!(is_right, "{:?}: {:?}", request.choice, result.errors);
    }
}
