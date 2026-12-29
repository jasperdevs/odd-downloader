use odd_base::choices::{self, AudioKind, DownloadChoice, Offer, PartChoice};
use odd_base::media_info::{LiveState, MediaFormat, MediaInfo};
use odd_base::output::{self, LoadLine, ProgressMeter, Step};
use odd_base::yt_dlp_args::{self, DownloadRequest, YtDlpSetup};

fn recorded(name: &str) -> MediaInfo {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/OddDownloader.Tests/Recorded/");
    MediaInfo::parse(&std::fs::read_to_string(format!("{folder}{name}.json")).unwrap()).unwrap()
}

fn request(link: &str, choice: DownloadChoice) -> DownloadRequest {
    DownloadRequest { link: link.into(), work_folder: "/work".into(), choice, ..Default::default() }
}

fn download(choice: DownloadChoice) -> Vec<String> {
    yt_dlp_args::download(&request("https://example.com/v", choice), &YtDlpSetup::default()).unwrap()
}

fn after<'a>(args: &'a [String], option: &str) -> &'a str {
    &args[args.iter().position(|arg| arg == option).unwrap() + 1]
}

fn has(args: &[String], option: &str) -> bool {
    args.iter().any(|arg| arg == option)
}

fn heights(offers: &[Offer]) -> Vec<i32> {
    offers.iter().map(|offer| offer.height.unwrap()).collect()
}

#[test]
fn the_link_is_the_last_argument_and_cannot_be_an_option() {
    for link in ["https://example.com/?a=1&b=2\"%20--exec=calc", "https://example.com/$(id)`id`;id|id"] {
        let setup = YtDlpSetup::default();
        let downloads = yt_dlp_args::download(&request(link, DownloadChoice::default()), &setup).unwrap();
        for args in [downloads, yt_dlp_args::probe(link, &setup, true).unwrap()] {
            assert_eq!(args[args.len() - 2], "--");
            assert!(args[args.len() - 1].starts_with("https://example.com/"));
            assert_eq!(args.iter().filter(|arg| *arg == "--").count(), 1);
            assert!(has(&args, "--ignore-config"));
        }
    }
}

#[test]
fn anything_but_a_web_address_is_refused() {
    for link in ["--exec=calc", "ytsearch5:cats", "file:///etc/passwd"] {
        let request = request(link, DownloadChoice::default());
        assert!(yt_dlp_args::download(&request, &YtDlpSetup::default()).is_err(), "{link}");
    }
}

#[test]
fn asks_for_the_height_and_for_what_plays_everywhere() {
    let usual = DownloadChoice::default;
    let with_height = |height| DownloadChoice { max_height: Some(height), ..usual() };
    let sound = |audio| DownloadChoice { audio_only: true, audio, ..usual() };
    assert_eq!(after(&download(with_height(720)), "--format-sort"), "lang,res:720,fps,vcodec:h264,acodec:aac");
    assert_eq!(after(&download(usual()), "--format-sort"), "lang,res,fps,vcodec:h264,acodec:aac");
    // Without a size, H.264 first. With one, or when somebody wants the best, whatever is largest.
    assert!(after(&download(usual()), "--format").contains("h264"));
    assert!(!after(&download(DownloadChoice { any_codec: true, ..usual() }), "--format").contains("h264"));
    assert!(!after(&download(with_height(2160)), "--format").contains("h264"));
    assert_eq!(after(&download(sound(AudioKind::Mp3)), "--audio-format"), "mp3");
    assert!(!has(&download(sound(AudioKind::Original)), "--audio-format"));
}

#[test]
fn an_upright_video_is_called_by_its_shorter_side() {
    let format = |width: i32| MediaFormat {
        id: width.to_string(),
        width: Some(width),
        height: Some(width * 16 / 9),
        video_codec: "avc1.64".into(),
        audio_codec: "mp4a.40.2".into(),
        extension: "mp4".into(),
        bytes: Some(i64::from(width) * 1000),
        ..Default::default()
    };
    let info = MediaInfo { formats: [360, 720, 1080].map(format).into(), ..Default::default() };
    let offers = choices::video_offers(&info);
    assert_eq!(heights(&offers), [1080, 720, 360]);
    let choice = DownloadChoice { max_height: Some(720), ..Default::default() };
    assert_eq!(choices::expected(&offers, &choice).unwrap().bytes, Some(720_000));
}

#[test]
fn asks_for_a_part() {
    let part = |part| download(DownloadChoice { part: Some(part), ..Default::default() });
    let args = part(PartChoice { start: Some(80.0), end: Some(3725.5), ..Default::default() });
    assert_eq!(after(&args, "--download-sections"), "*0:01:20-1:02:05.5");
    assert!(has(&args, "--force-keyframes-at-cuts"));
    let open = part(PartChoice { start: Some(80.0), ..Default::default() });
    assert_eq!(after(&open, "--download-sections"), "*0:01:20-inf");
    // A title is a title and not a pattern, and one that looks like a time range is still a title.
    let chapter = part(PartChoice { chapters: vec!["*Part 1 (of 2).*".into()], ..Default::default() });
    assert_eq!(after(&chapter, "--download-sections"), r"^\*Part\ 1\ \(of\ 2\)\.\*$");
}

#[test]
fn reads_sign_ins_only_from_a_known_browser() {
    let probe = |browser: Option<&str>| {
        let setup = YtDlpSetup { cookies_from_browser: browser.map(Into::into), ..Default::default() };
        yt_dlp_args::probe("https://a.example/", &setup, false).unwrap()
    };
    assert!(!has(&probe(None), "--cookies-from-browser"));
    assert!(!has(&probe(Some("firefox:C:/other")), "--cookies-from-browser"));
    assert!(has(&probe(Some("firefox")), "firefox"));
}

#[test]
fn subtitle_languages_cannot_smuggle_anything_in() {
    let request = DownloadRequest {
        embed_subtitles: true,
        subtitle_languages: ["en", "de-AT", "--exec", ".*", "x y"].map(Into::into).into(),
        ..request("https://a.example/", DownloadChoice::default())
    };
    let args = yt_dlp_args::download(&request, &YtDlpSetup::default()).unwrap();
    assert_eq!(after(&args, "--sub-langs"), "en,en-.*,de-AT,de-AT-.*");
}

#[test]
fn recorded_you_tube() {
    let info = recorded("youtube");
    assert_eq!((info.title.as_str(), info.site.as_str(), info.is_list), ("Big Buck Bunny", "Youtube", false));
    let offers = choices::video_offers(&info);
    // 1080 is only there as a picture the site made bigger itself.
    assert_eq!(heights(&offers), [720, 480, 360, 240, 144]);
    assert!(offers.iter().all(|offer| offer.plays_everywhere && offer.bytes > Some(0)));
    assert_eq!(choices::suggested(&offers, None, false).unwrap().height, Some(720));
    assert_eq!(choices::suggested(&offers, Some(500), false).unwrap().height, Some(480));
    assert_eq!(choices::audio_offers(&info).len(), 6);
}

#[test]
fn recorded_site_that_says_nothing() {
    let offers = choices::video_offers(&recorded("direct"));
    assert_eq!(offers.len(), 1);
    assert_eq!((offers[0].height, offers[0].bytes, offers[0].plays_everywhere), (None, None, true));
}

#[test]
fn recorded_stream_has_all_heights() {
    let offers = choices::video_offers(&recorded("hls"));
    assert_eq!(heights(&offers), [1080, 720, 480, 288, 184]);
    assert!((480_000_000..=500_000_000).contains(&offers[0].bytes.unwrap()));
    assert!(offers.iter().all(|offer| offer.size_is_guess));
}

#[test]
fn recorded_commons_leaves_out_what_has_no_sound_or_no_size() {
    let offers = choices::video_offers(&recorded("commons"));
    assert_eq!(heights(&offers), [2250, 1080, 480, 240]);
    assert!(offers.iter().all(|offer| !offer.plays_everywhere && offer.bytes > Some(0)));
}

#[test]
fn recorded_post_with_several_videos_asks_for_them_by_place() {
    let info = recorded("archive");
    assert!(info.is_list);
    assert_eq!(info.entries.iter().map(|entry| entry.list_item).collect::<Vec<_>>(), [Some(1), Some(2)]);
    assert!(info.entries.iter().all(|entry| entry.link.is_empty()));
}

#[test]
fn reads_a_channel_with_tabs_and_holes() {
    let info = MediaInfo::parse(
        r#"{"_type":"playlist","id":"c","title":"Somebody","entries":[null,
          {"_type":"url","url":"https://www.youtube.com/@x/videos","ie_key":"YoutubeTab","title":"Videos"},
          {"_type":"playlist","title":"Shorts","entries":[{"_type":"url","url":"https://a.example/1","ie_key":"A","id":"1","title":null,"duration":3}]},
          {"_type":"url","url":"--exec=calc","ie_key":"A","id":"bad"}]}"#,
    )
    .unwrap();
    assert_eq!(info.entries.len(), 3);
    assert!(info.entries[0].is_list);
    assert_eq!(info.entries[1].title, "1");
    // Not a link, so it is asked for by its place in the list.
    assert_eq!((info.entries[2].link.as_str(), info.entries[2].list_item), ("", Some(4)));
}

#[test]
fn protected_videos_are_not_offered() {
    let json = r#"{"id":"1","title":"x","formats":[{"format_id":"1","ext":"mp4","height":720,"has_drm":true}]}"#;
    let info = MediaInfo::parse(json).unwrap();
    assert!(info.only_protected);
    assert!(choices::video_offers(&info).is_empty());
}

#[test]
fn knows_what_is_live() {
    for (json, expected) in [
        (r#"{"id":"1","title":"x","live_status":"is_live"}"#, LiveState::LiveNow),
        (r#"{"id":"1","title":"x","is_live":true}"#, LiveState::LiveNow),
        (r#"{"id":"1","title":"x","live_status":"is_upcoming"}"#, LiveState::NotStarted),
        (r#"{"id":"1","title":"x","live_status":"was_live"}"#, LiveState::No),
    ] {
        assert_eq!(MediaInfo::parse(json).unwrap().live, expected, "{json}");
    }
}

#[test]
fn half_an_emoji_does_not_spoil_the_answer() {
    for (written, title) in [
        (r"Cut \ud83d", "Cut \u{FFFD}"),
        (r"\ude42 \ud83d\ude42 \ud83d\n!", "\u{FFFD} 🙂 \u{FFFD}\n!"),
        (r"\\ud83d \ud83d\ud83d\ude42", "\\ud83d \u{FFFD}🙂"),
    ] {
        let json = format!(r#"{{"id":"1","title":"{written}"}}"#);
        assert_eq!(MediaInfo::parse(&json).unwrap().title, title);
    }
}

#[test]
fn reads_what_is_done() {
    let line = "ODD-FILE\t\"C:\\\\w\\\\00001-0-x.mp4\"\t\"Tab\\tand \\ud83c\\udfac\"\tNA\tNA\tNA\t\"x\"\tNA";
    let file = output::try_file(line).unwrap();
    assert_eq!(file.path, r"C:\w\00001-0-x.mp4");
    assert_eq!(file.title, "Tab\tand 🎬");
    assert_eq!(file.section_start, None);
    let load = LoadLine {
        finished: false,
        bytes: 1024,
        total: Some(4096),
        bytes_per_second: Some(512.25),
        seconds_left: Some(6.0),
        piece: Some(1),
        pieces: Some(4),
    };
    assert_eq!(output::try_load("ODD-LOAD\tdownloading\t1024\tNA\t4096.5\t512.25\t6\t1\t4"), Some(load));
    assert_eq!(output::try_load("[download] 10 %"), None);
    assert_eq!(output::try_step("ODD-STEP\tMerger\tstarted"), Some((Step::Joining, true)));
}

#[test]
fn progress_only_moves_forward() {
    let mut meter = ProgressMeter::new(Some(1000));
    let mut last = 0.0;
    let mut add = |finished, bytes, total| {
        meter.add(LoadLine {
            finished,
            bytes,
            total: Some(total),
            bytes_per_second: Some(100.0),
            seconds_left: Some(1.0),
            ..Default::default()
        });
        let share = meter.share().unwrap();
        assert!(share >= last);
        last = share;
        (share, meter.bytes())
    };
    add(false, 100, 800);
    add(false, 800, 800);
    assert!((add(true, 800, 800).0 - 0.8).abs() < 0.0005);
    add(false, 0, 200);
    add(false, 100, 200);
    assert_eq!(add(true, 200, 200), (0.99, 1000));
}

/// As WaitingProgramTests has it: one option in each line, in quotes, and without the "--".
#[test]
fn the_one_that_waits_gets_the_options() {
    let options = ["--format", "b[x!='y']", "--", "https://a.example/?a=1&b=%20"];
    let expected = ["'--format'", r#"'b[x!='"'"'y'"'"']'"#, "'https://a.example/?a=1&b=%20'"];
    assert_eq!(yt_dlp_args::as_text(&options).unwrap().lines().collect::<Vec<_>>(), expected);
}
