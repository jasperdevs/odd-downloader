//! What is written about the commands is made from them, or compared with them.

use odd_base::failures::FailureKind;
use odd_base::{Moment, Named, failure_words, passed_on};
use odd_command::rows::{GotRow, InfoRow, PartRow, PlanRow, SettingRow};
use odd_command::{World, commands};
use odd_commands::{CommandLine, json, markdown};
use odd_queue::QueueRow;
use odd_settings::setting_names;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(file: &str) -> String {
    fs::read_to_string(root().join(file)).unwrap().replace('\r', "")
}

/// Asking what the commands are touches nothing.
fn program() -> CommandLine {
    commands(&World::real(), Vec::new())
}

/// The names of the fields, in their order, from a row that has all of them.
fn keys(row: &impl serde::Serialize) -> Vec<String> {
    let row = json::line(row).unwrap();
    let row: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&row).unwrap();
    row.keys().cloned().collect()
}

fn table(real: Vec<String>, title: &str, fields: &[(&str, &str)]) -> String {
    assert_eq!(real, fields.iter().map(|(name, _)| *name).collect::<Vec<_>>(), "{title}");
    let mut text = format!("\n### {title}\n\n| Field | |\n|---|---|\n");
    for (name, about) in fields {
        writeln!(text, "| `{name}` | {about} |").unwrap();
    }
    text
}

fn json_tables() -> String {
    let s = String::new;
    let t = || Some(String::new());
    [
        table(
            keys(&GotRow {
                link: s(),
                title: t(),
                output: t(),
                bytes: Some(1),
                seconds: Some(1.0),
                already_there: Some(true),
                error: t(),
                message: t(),
                detail: t(),
            }),
            "`get`: one line for each file, and one for each link that did not work",
            &[
                ("link", "The page it came from"),
                ("title", "Its title"),
                ("output", "The whole path of the file"),
                ("bytes", "Its size"),
                ("seconds", "How long the video is"),
                ("alreadyThere", "`true` when you had it, and nothing was downloaded"),
                ("error", "A short word, only when it did not work"),
                ("message", "The same as a sentence. It can change"),
                ("detail", "What yt-dlp said"),
            ],
        ),
        table(
            keys(&PlanRow { bytes: Some(1), seconds: Some(1.0), ..PlanRow::default() }),
            "`get --dry-run`: one line for each video",
            &[
                ("link", "The page"),
                ("title", "Its title"),
                ("folder", "Where it would go"),
                ("quality", "What would be downloaded"),
                ("bytes", "About how large it is, when the site says so"),
                ("seconds", "How long the video is"),
                ("alreadyThere", "`true` when you have it"),
            ],
        ),
        table(
            keys(&InfoRow {
                link: s(),
                title: t(),
                site: t(),
                by: t(),
                seconds: Some(1.0),
                live: t(),
                videos: Some(vec![]),
                qualities: Some(vec![]),
                chapters: Some(vec![]),
                subtitles: Some(vec![]),
                error: t(),
                message: t(),
                detail: t(),
            }),
            "`info`: one line for each link",
            &[
                ("link", "The page"),
                ("title", "The title of the video or the playlist"),
                ("site", "The site"),
                ("by", "Who made it"),
                ("seconds", "How long it is"),
                ("live", "`no`, `live-now`, `not-started`, or `just-ended`"),
                ("videos", "For a playlist: `number`, `title`, `link`, `seconds`"),
                ("qualities", "`height`, `framesPerSecond`, `codec`, `bytes`, `playsEverywhere`"),
                ("chapters", "`title`, `start`, `end`"),
                ("subtitles", "Codes of the languages"),
                ("error", "A short word, only when it did not work"),
                ("message", "The same as a sentence"),
                ("detail", "What yt-dlp said"),
            ],
        ),
        table(
            keys(&QueueRow {
                starts_at: Some(Moment::now()),
                progress: Some(0.5),
                bytes_per_second: Some(1.0),
                seconds_left: Some(1.0),
                files: Some(vec![]),
                error: t(),
                message: t(),
                ..QueueRow::default()
            }),
            "`queue`, `add`, `pause`, `resume`, `first`, `remove`, `clear`: one line for each download",
            &[
                ("number", "Its place in the list"),
                ("id", "Its name, which stays the same when others go. Every command takes it instead of the number"),
                ("state", "`waiting`, `running`, `paused`, `done`, or `problem`"),
                ("title", "The title"),
                ("link", "The page"),
                ("folder", "Where it goes"),
                ("startsAt", "Only while it waits for a time"),
                ("progress", "From 0 to 1, while it runs"),
                ("bytesPerSecond", "How fast it is"),
                ("secondsLeft", "How long it still takes"),
                ("files", "The whole paths, when it is done"),
                ("error", "A short word"),
                ("message", "The same as a sentence"),
            ],
        ),
        table(
            keys(&SettingRow::default()),
            "`settings`: one line for each setting",
            &[
                ("name", "What you type"),
                ("value", "What it is now"),
                ("title", "What the window calls it"),
                ("values", "What it can be"),
            ],
        ),
        table(
            keys(&PartRow { version: t(), before: t(), newest: t(), is_new: Some(true), ..PartRow::default() }),
            "`update`, `helpers`, `go-back`: one line for the app and each helper",
            &[
                ("name", "`OddDownloader`, `yt-dlp`, `FFmpeg`, or `Deno`"),
                ("version", "The one that is here"),
                ("before", "The one before it"),
                ("newest", "The newest there is"),
                ("isNew", "`true` when it was just updated"),
            ],
        ),
    ]
    .concat()
}

fn commands_page() -> String {
    let mut text = markdown(&program(), "Commands");
    text += "\n## Settings\n\n| Name | In the window | It can be |\n|---|---|---|\n";
    for one in setting_names::all() {
        writeln!(text, "| `{}` | {} | {} |", one.name, one.title, one.values).unwrap();
    }
    let known: BTreeSet<_> = passed_on::KNOWN.iter().map(|(name, _)| *name).collect();
    text += "\n## Options for yt-dlp\n\nEverything behind `--` goes on to yt-dlp, and wins over what OddDownloader would do:\n\n```\nodddownloader LINK -- --sponsorblock-remove sponsor\n```\n\nThese can be passed on: ";
    text += &known.into_iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
    text += ".\n\nOthers are left out: OddDownloader names and moves the files itself, never starts other programs for a link, takes no passwords, and does not hide who is downloading.\n";
    text += "\n## JSON\n\nWith `--json` every result is one object on a line of its own. These names stay as they are. New ones may come. What is not known is left out.\n";
    text += &json_tables();
    text += "\n### The words in `error`\n\n| Word | |\n|---|---|\n";
    for kind in FailureKind::ALL.iter().copied().filter(|kind| *kind != FailureKind::Stopped) {
        writeln!(text, "| `{}` | {} |", failure_words::name(kind), failure_words::say(kind).0).unwrap();
    }
    text += "| `no-such-item` | The playlist has no video with this number |\n| `no-such-chapter` | The video has no chapter with this name |\n";
    text
}

#[test]
fn the_list_of_commands_is_current() {
    let page = commands_page();
    if std::env::var("UPDATE_COMMANDS").is_ok_and(|update| update == "1") {
        fs::write(root().join("docs/COMMANDS.md"), &page).unwrap();
    }
    assert!(read("docs/COMMANDS.md") == page, "Run this test once with UPDATE_COMMANDS=1.");
}

/// What stands in the quotes that begin at `at`, when it is the label of something in the window.
fn label(source: &str, at: usize) -> Option<&str> {
    let before = &source[..at];
    let is_text = || {
        let before = before.strip_suffix("T(").unwrap_or(before);
        ["Do(", "Answer(", "Head(", "Row(", "Named(", "MenuLine("].iter().any(|start| before.ends_with(start))
    };
    // Setting("name", "Label"
    let is_setting = || {
        let name = before.strip_suffix("\", ").and_then(|before| before.rsplit_once('"'));
        name.is_some_and(|(before, _)| before.ends_with("Setting("))
    };
    // Icon(name, T("Label"
    let is_icon = || {
        let name = before.strip_suffix(", T(").and_then(|before| before.rsplit_once("Icon("));
        name.is_some_and(|(_, name)| !name.is_empty() && !name.contains([',', '(', ')']))
    };
    let text = source[at + 1..].split('"').next().filter(|text| !text.is_empty())?;
    (is_text() || is_setting() || is_icon()).then_some(text)
}

#[test]
fn everything_in_the_window_has_a_command() {
    let table = read("docs/FEATURES.md");
    let (mut labels, mut missing) = (0, BTreeSet::new());
    for entry in fs::read_dir(root().join("src/OddDownloader/UI")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|end| end != "cs") {
            continue;
        }
        let source = fs::read_to_string(path).unwrap();
        for text in source.match_indices('"').filter_map(|(at, _)| label(&source, at)) {
            labels += 1;
            if !table.contains(&format!("\"{text}\"")) {
                missing.insert(text.to_owned());
            }
        }
    }
    assert!(labels > 50, "Only {labels} labels were found.");
    assert_eq!(missing, BTreeSet::new());
    // All settings, not only those with a card that can be found this way.
    for one in setting_names::all() {
        assert!(table.contains(&format!("odddownloader settings {} ", one.name)), "{}", one.name);
    }
}

#[test]
fn what_is_written_about_commands_is_true() {
    let program = program();
    for file in ["docs/FEATURES.md", "README.md", "site/src/data/commands.json"] {
        let text = read(file).replace("\\\"", "'");
        let mut count = 0;
        for (at, name) in text.match_indices("odddownloader ") {
            if !(at == 0 || text[..at].ends_with(['\n', '`', '"'])) {
                continue;
            }
            let line = text[at + name.len()..].split(['`', '"', '\n', '|']).next().unwrap_or_default();
            let words: Vec<_> = line.split(" -- ").next().unwrap_or_default().split_whitespace().collect();
            let Some(first) = words.first() else { continue };
            let command = program.commands().iter().find(|command| command.name() == *first);
            let command = command.or(program.usual_command()).unwrap();
            for option in words.iter().filter(|word| word.starts_with("--")) {
                let option = option.split('=').next().unwrap_or_default();
                let is_there = command.options.iter().any(|one| one.name == option);
                assert!(is_there, "{file}: {} has no {option}: {line}", command.name());
            }
            count += 1;
        }
        assert!(count > 0, "{file} has no commands.");
    }
}

#[test]
fn what_can_be_passed_on_is_read_whole() {
    assert_eq!(
        passed_on::read(&["-f", "b", "--replace-in-metadata", "title", "a", "b", "-4"]).unwrap(),
        ["--format", "b", "--replace-in-metadata", "title", "a", "b", "--force-ipv4"]
    );
    for name in [
        "--exec",
        "--config-locations",
        "--cookies",
        "--cookies-from-browser",
        "--username",
        "--netrc",
        "--proxy",
        "--geo-bypass",
        "--xff",
        "--impersonate",
        "--user-agent",
        "--source-address",
        "--allow-unplayable-formats",
        "--plugin-dirs",
        "--downloader",
        "--paths",
        "--output",
        "--update",
        "-o",
        "-u",
        "https://a.example/",
    ] {
        assert!(passed_on::read(&[name, "x"]).is_err(), "{name}");
    }
}

/// The version is in one place for C# and in one for Rust, as long as there are both.
#[test]
fn the_version_is_that_of_the_app() {
    let version = format!("<Version>{}</Version>", program().version);
    assert!(read("Directory.Build.props").contains(&version), "Directory.Build.props has no {version}");
}
