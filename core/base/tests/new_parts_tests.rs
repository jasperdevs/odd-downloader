//! Names by a pattern, sizes as people call them, and options.

use odd_base::choices::{self, DownloadChoice, SponsorParts};
use odd_base::media_info::{MediaFormat, MediaInfo};
use odd_base::name_pattern::{self, NameParts};
use odd_base::yt_dlp_args::{self, DownloadRequest, YtDlpSetup};
use odd_base::{languages, passed_on};

fn parts() -> NameParts {
    NameParts {
        title: "Elephants Dream".into(),
        author: "Blender: Studio".into(),
        date: "20060324".into(),
        site: "YouTube".into(),
        id: "x1".into(),
        quality: "1080p".into(),
        ..Default::default()
    }
}

#[test]
fn a_name_is_made_of_its_parts() {
    for (pattern, expected) in [
        ("{title}", "Elephants Dream"),
        ("{author} - {title}", "Blender - Studio - Elephants Dream"),
        ("{number} - {title}", "Elephants Dream"),
        ("{title} ({playlist})", "Elephants Dream"),
        ("{title} [{id}]", "Elephants Dream [x1]"),
        ("{date} {title}", "2006-03-24 Elephants Dream"),
        ("nothing", "Elephants Dream"),
    ] {
        assert_eq!(name_pattern::make(pattern, &parts()).1, expected, "{pattern}");
    }
}

#[test]
fn a_pattern_stays_in_its_folder() {
    let parts = NameParts { author: "..".into(), title: "..\\..\\a".into(), ..parts() };
    for pattern in ["../../{title}", "C:\\Windows\\{title}", "/etc/{title}", "{author}/../{title}"] {
        let (folders, name) = name_pattern::make(pattern, &parts);
        for part in folders.iter().chain([&name]) {
            assert!(!["", ".", ".."].contains(&part.as_str()), "{pattern}");
            assert!(!part.contains(['/', '\\', ':']), "{pattern}");
        }
    }
}

#[test]
fn a_wrong_pattern_says_why() {
    for (pattern, good) in [("", false), ("{titel}", false), ("{author}", false), ("{title", false), ("{Title}", true)]
    {
        assert_eq!(name_pattern::check(pattern).is_none(), good, "{pattern}");
    }
}

#[test]
fn a_size_is_called_as_people_call_it() {
    for (width, height, name) in [
        (1920, 1080, 1080),
        (1920, 800, 1080),
        (1280, 536, 720),
        (1080, 1920, 1080),
        (1440, 1080, 1080),
        (854, 480, 480),
        (500, 500, 500),
    ] {
        assert_eq!(choices::name_of(Some(width), Some(height)), Some(name), "{width} x {height}");
    }
}

#[test]
fn a_wide_film_is_taken_in_the_size_that_was_asked_for() {
    let format = |(width, height): (i32, i32)| MediaFormat {
        id: width.to_string(),
        width: Some(width),
        height: Some(height),
        video_codec: "avc1.64".into(),
        audio_codec: "mp4a.40.2".into(),
        extension: "mp4".into(),
        ..Default::default()
    };
    let formats = [(2560, 1066), (1920, 800), (1280, 534)].map(format).into();
    let offers = choices::video_offers(&MediaInfo { formats, ..Default::default() });
    let choice = DownloadChoice { max_height: Some(1080), ..Default::default() };
    assert_eq!(choices::expected(&offers, &choice).unwrap().height, Some(800));
}

#[test]
fn options_are_read_as_in_a_terminal() {
    for (typed, expected) in [
        ("-N 8 --retries 20", Some("--concurrent-fragments|8|--retries|20")),
        ("--format \"b[height<=720] / b\"", Some("--format|b[height<=720] / b")),
        ("  ", Some("")),
        ("--exec calc", None),
        ("--format \"b", None),
    ] {
        match passed_on::try_read(typed) {
            Ok(options) => assert_eq!(Some(options.join("|").as_str()), expected, "{typed}"),
            Err(problem) => assert!(expected.is_none() && !problem.0.is_empty(), "{typed}: {problem}"),
        }
    }
}

/// The half of it that is here: None where something was no language, or nothing was one.
#[test]
fn languages_are_codes_or_names() {
    for (typed, expected) in [
        ("english", Some("en")),
        ("en, German, pt-BR", Some("en,de,pt-BR")),
        ("Français zh-Hans", Some("fr,zh-Hans")),
        ("klingon, 12,", None),
        ("en, nonsense", None),
        ("--exec", None),
        ("", None),
    ] {
        let (codes, unknown) = languages::read_all(typed);
        let codes = (unknown.is_empty() && !codes.is_empty()).then(|| codes.join(","));
        assert_eq!(codes.as_deref(), expected, "{typed}");
    }
}

#[test]
fn a_language_comes_before_the_original() {
    let args = |choice| {
        let link = "https://a.example/1".into();
        let request = DownloadRequest { link, work_folder: "/w".into(), choice, ..Default::default() };
        yt_dlp_args::download(&request, &YtDlpSetup::default()).unwrap()
    };
    let format = |choice| {
        let args: Vec<String> = args(choice);
        args[args.iter().position(|arg| arg == "--format").unwrap() + 1].clone()
    };
    let sound =
        |language: &str| DownloadChoice { audio_only: true, sound_language: language.into(), ..Default::default() };
    let video = format(DownloadChoice { audio_only: false, max_height: Some(720), ..sound("es") });
    let start = "bv*[format_id!$=-sr]+ba[language^=es]/b[format_id!$=-sr][language^=es]/";
    assert!(video.starts_with(start) && video.ends_with("/bv*+ba/b"), "{video}");
    assert_eq!(format(sound("pt-BR")), "ba[language^=pt-BR]/b[language^=pt-BR]/ba/b");
    assert_eq!(format(sound("es]/worst")), "ba/b");
    let sponsors = args(DownloadChoice { sponsors: SponsorParts::More, ..Default::default() });
    assert!(sponsors.iter().any(|arg| arg == "sponsor,selfpromo,interaction,intro,outro"));
}
