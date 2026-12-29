use odd_base::file_names::{self, LONGEST_BYTES};

#[test]
fn makes_a_name() {
    for (title, expected) in [
        ("A normal title", "A normal title"),
        ("What? 1/2: \"Yes\" <b> | *", "What 1-2 - 'Yes' (b)"),
        ("..\\..\\Windows\\evil", "Windows-evil"),
        ("../../etc/passwd", "etc-passwd"),
        ("line one\nline two\t end. ", "line one line two end"),
        ("CON", "_CON"),
        ("nul.mp4", "_nul.mp4"),
        ("", "abc123"),
        ("???", "abc123"),
        ("...", "abc123"),
        ("exe.\u{202E}gpj", "exe.gpj"),
        ("日本語のタイトル 🎬", "日本語のタイトル 🎬"),
        ("%TEMP% $HOME `x` & del", "%TEMP% $HOME `x` & del"),
        ("-rf", "rf"),
        ("Live 2026-12-25 05:44", "Live 2026-12-25 05.44"),
    ] {
        assert_eq!(file_names::from(title, "abc123"), expected, "{title}");
    }
}

#[test]
fn long_titles_fit_everywhere_and_characters_stay_whole() {
    let folder = std::env::temp_dir().join(format!("odd-base-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for letter in ["a", "é", "日", "👨‍👩‍👧‍👦"] {
        let name = file_names::from(&letter.repeat(500), "");
        assert!((100..=LONGEST_BYTES).contains(&name.len()), "{name}");
        assert_eq!(name.trim_end_matches('…').replace(letter, ""), "");
        assert!(file_names::with_number(&name, 2).ends_with(" (2)"));
        std::fs::File::create(folder.join(file_names::with_number(&name, 9999) + ".mp4")).unwrap();
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// A text can't hold half a character here. It comes from the answer of yt-dlp, and is a "\u{FFFD}" after that.
#[test]
fn a_half_character_does_not_break_it() {
    let info = odd_base::media_info::MediaInfo::parse(r#"{"id":"1","title":"a\ud83db"}"#).unwrap();
    assert_eq!(file_names::from(&info.title, ""), "a\u{FFFD}b");
}

/// .NET has no rule for these yet that keeps "क्क" together.
#[test]
fn letters_are_cut_where_dot_net_cuts_them() {
    let name = file_names::from_with(&"क्".repeat(40), "", 20);
    assert_eq!(name, format!("{}…", "क्".repeat(2)));
}
