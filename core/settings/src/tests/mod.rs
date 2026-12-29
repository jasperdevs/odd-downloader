use crate::terminal_command::{InPath, PathKind, PathStore, Script, TerminalCommand, set_unless_off};
use crate::{
    Log, Preferences, Preset, Settings, as_command, clock, log, preferences, preset, same_name, setting_names,
};
use odd_base::choices::{AudioKind, DownloadChoice, PartChoice, SponsorParts, VideoKind};
use odd_base::job::Job;
use odd_base::{Moment, Wrong};
use odd_tools::made_up::TemporaryFolder;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// The time here at this moment, as "2026-12-25T12:00:00".
fn wall(moment: Moment) -> String {
    crate::local_time::here(moment).to_string()[..19].to_owned()
}

fn at_wall(text: &str) -> Moment {
    crate::local_time::at_wall(Moment::read(text).unwrap().ticks()).unwrap()
}

/// A PATH that is only in memory.
#[derive(Clone, Default)]
struct MadeUpPath(Arc<Mutex<Option<(String, PathKind)>>>);

impl PathStore for MadeUpPath {
    fn read(&self) -> io::Result<Option<(String, PathKind)>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn write(&self, path: &str, kind: PathKind) -> io::Result<()> {
        *self.0.lock().unwrap() = Some((path.to_owned(), kind));
        Ok(())
    }
}

fn script(folder: &Path, program: &str) -> Script {
    Script { program: Some(program.to_owned()), folder: folder.join("bin"), profile: folder.join(".zprofile") }
}

// NewPartsTests

#[test]
fn a_time_is_the_next_one() {
    let now = at_wall("2026-12-25T12:00:00");
    for (typed, expected) in [
        ("23:30", "2026-12-25T23:30:00"),
        ("7", "2026-12-26T07:00:00"),
        ("7:05 pm", "2026-12-25T19:05:00"),
        ("12 am", "2026-12-26T00:00:00"),
        ("12:00", "2026-12-26T12:00:00"),
        ("2130", "2026-12-25T21:30:00"),
        ("930 pm", "2026-12-25T21:30:00"),
    ] {
        assert_eq!(expected, wall(clock::next_after(typed, now).unwrap()), "{typed}");
    }
}

#[test]
fn what_is_no_time_is_none() {
    for typed in ["24:00", "7:5", "13 pm", "soon", "2460", "20261", ""] {
        assert_eq!(None, clock::next(typed), "{typed}");
    }
}

#[test]
fn languages_are_codes_or_names() {
    for (typed, codes) in [
        ("english", Some("en")),
        ("en, German, pt-BR", Some("en,de,pt-BR")),
        ("Français zh-Hans", Some("fr,zh-Hans")),
        ("klingon, 12,", None),
        ("en, nonsense", None),
        ("--exec", None),
        ("", None),
    ] {
        assert_eq!(codes, setting_names::codes(typed).as_deref(), "{typed}");
    }
}

#[test]
fn a_preset_takes_all_of_its_choices() {
    let folder = TemporaryFolder::new();
    let settings = Settings::load(folder.path());
    assert_eq!("", settings.get().to_options().sound_language);
    settings.change(|s| (s.audio_only, s.audio, s.audio_rate) = (true, AudioKind::Opus, Some(96)));
    settings.save_preset("Podcast");
    settings.change(|s| (s.audio_only, s.max_height) = (false, Some(720)));
    settings.save_preset("podcast");
    let again = Settings::load(folder.path());
    let presets = again.get().presets;
    assert_eq!((1, Some(720)), (presets.len(), presets[0].max_height));
    again.change(|s| s.max_height = None);
    preset::act(&again, preset::USE, "PODCAST");
    let now = again.get();
    assert_eq!((Some(720), false), (now.max_height, now.audio_only));
    // One for sound leaves the choices for videos alone, and the other way round.
    again.change(|s| (s.audio_only, s.audio) = (true, AudioKind::Flac));
    again.save_preset("Music");
    again.change(|s| (s.audio_only, s.max_height, s.video) = (false, Some(1440), VideoKind::Mkv));
    preset::act(&again, preset::USE, "Music");
    let now = again.get();
    assert_eq!((true, Some(1440), VideoKind::Mkv), (now.audio_only, now.max_height, now.video));
    assert_eq!(again.find_preset("Music"), Some(Preset::of(&now, "Music")));
    preset::act(&again, preset::USE, "Podcast");
    let now = again.get();
    assert_eq!((false, Some(720), AudioKind::Flac), (now.audio_only, now.max_height, now.audio));
}

#[test]
fn a_copied_command_has_the_new_choices_too() {
    let job = Job {
        id: "x".into(),
        link: "https://a.example/1".into(),
        folder: "/f".into(),
        choice: DownloadChoice {
            any_codec: true,
            video: VideoKind::Mkv,
            sponsors: SponsorParts::Remove,
            more: vec!["--retries".into(), "20".into()],
            ..Default::default()
        },
        ..Default::default()
    };
    let expected = "https://a.example/1 --quality best --format mkv --sponsors remove -- --retries 20";
    assert_eq!(expected, as_command::words(&job, "/f").join(" "));
    let choice =
        DownloadChoice { audio_only: true, audio: AudioKind::Opus, audio_rate: Some(96), ..Default::default() };
    let file = Job { source: Some("/f/a.mkv".into()), choice, ..job };
    assert_eq!("convert /f/a.mkv --to opus --audio-quality 96", as_command::words(&file, "/f").join(" "));
}

// CommandLineTests

/// Here without the command line around it, which has the same test again.
#[test]
fn every_setting_can_be_read_and_changed() {
    let folder = TemporaryFolder::new();
    let terminal = InPath::new(folder.path().join("command"), MadeUpPath::default());
    Settings::load(folder.path()).change(|_| {});
    let new = folder.path().join("new").to_string_lossy().into_owned();
    let others = [
        ("folder", &*new),
        ("at-once", "4"),
        ("speed-limit", "2000000"),
        ("subtitle-languages", "de,pt-BR"),
        ("sign-in", "firefox"),
        ("scale", "110"),
        ("kind", "audio"),
        ("quality", "720"),
        ("format", "webm"),
        ("audio-quality", "192"),
        ("audio-format", "flac"),
        ("search-site", "soundcloud"),
        ("file-names", "{author} - {title}"),
        ("sponsor-parts", "more"),
        ("sound-language", "es"),
        ("yt-dlp-options", "-N 8"),
        ("sounds", "chime"),
    ];
    for setting in setting_names::all().iter().filter(|one| one.name != setting_names::TERMINAL) {
        let get = || setting.get(&Settings::load(folder.path()).get(), &terminal);
        let before = get();
        let other = others.iter().find(|(name, _)| *name == setting.name).map(|(_, value)| *value);
        let wanted = other.unwrap_or(if before == "on" { "off" } else { "on" });
        assert_ne!(before, wanted, "{}", setting.name);
        let value = setting.read(wanted).unwrap();
        Settings::load(folder.path()).change(|s| setting.put(s, &value));
        assert_eq!(wanted, get(), "{}", setting.name);
    }
    assert_eq!(
        "at-once can be a number from 1 to 10, not \"11\".",
        setting_names::find("AT-ONCE").unwrap().mistake("11")
    );
    assert!(setting_names::find("nothing").is_none());
    assert!(
        setting_names::no_such("nothing").starts_with("There is no setting \"nothing\". There are: kind, quality,")
    );
}

#[test]
fn a_copied_command_gets_the_same_again() {
    let part = PartChoice { start: Some(80.0), end: Some(125.5), ..Default::default() };
    let job = Job {
        id: "x".into(),
        link: "https://a.example/watch?v=1&t=2".into(),
        folder: "/my films".into(),
        choice: DownloadChoice { max_height: Some(720), part: Some(part), ..Default::default() },
        list_item: Some(3),
        ..Default::default()
    };
    let expected = [
        "https://a.example/watch?v=1&t=2",
        "--items",
        "3",
        "--quality",
        "720",
        "--from",
        "1:20",
        "--to",
        "125.5",
        "--output",
        "/my films",
    ];
    assert_eq!(expected, *as_command::words(&job, "/"));
    assert_eq!(
        "odddownloader 'https://a.example/watch?v=1&t=2' --items 3 --quality 720 --from 1:20 --to 125.5",
        as_command::line(&job, "/my films")
    );
    let part = PartChoice { chapters: vec!["It's over".into()], ..Default::default() };
    let choice = DownloadChoice { audio_only: true, audio: AudioKind::M4a, part: Some(part), ..Default::default() };
    let song = Job { list_item: None, choice, ..job };
    let expected = ["https://a.example/watch?v=1&t=2", "--audio", "m4a", "--chapter", "It's over"];
    assert_eq!(expected, *as_command::words(&song, "/my films"));
}

// DocsTests

fn docs(name: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs").join(name);
    fs::read_to_string(file).unwrap().replace('\r', "")
}

/// Only the part about settings. The rest belongs to the command line.
#[test]
fn the_list_of_commands_is_current() {
    let mut table = "\n## Settings\n\n| Name | In the window | It can be |\n|---|---|---|\n".to_owned();
    for one in setting_names::all() {
        table += &format!("| `{}` | {} | {} |\n", one.name, one.title, one.values);
    }
    assert!(docs("COMMANDS.md").contains(&(table + "\n")));
}

/// Only the part about settings, as above.
#[test]
fn everything_in_the_window_has_a_command() {
    let table = docs("FEATURES.md");
    for one in setting_names::all() {
        assert!(table.contains(&format!("odddownloader settings {} ", one.name)), "{}", one.name);
    }
}

// AppTests

#[test]
fn settings_come_back() {
    let folder = TemporaryFolder::new();
    let settings = Settings::load(folder.path());
    assert!(settings.is_new_here());
    settings.change(|s| {
        (s.at_once, s.audio, s.sign_in_browser, s.speed_limit) = (99, AudioKind::M4a, Some("firefox".into()), Some(-5));
    });
    let again = Settings::load(folder.path());
    assert!(!again.is_new_here());
    let now = again.get();
    assert_eq!((10, AudioKind::M4a, None), (now.at_once, now.audio, now.speed_limit));
    assert_eq!(Some("firefox"), now.sign_in_browser.as_deref());
}

/// Once, for somebody who is new here. Not after an update, and still the next time when a link came first.
#[test]
fn only_new_people_are_welcomed() {
    let folder = TemporaryFolder::new();
    let settings = Settings::load(folder.path());
    let welcomed = || Settings::load(folder.path()).get().welcomed;
    assert!(!settings.get().welcomed);
    settings.change(|s| s.at_once = 3);
    assert!(!welcomed());
    settings.change(|s| s.welcomed = true);
    assert!(welcomed());
    fs::write(folder.path().join("settings.json"), "{}").unwrap();
    assert!(welcomed());
}

#[test]
fn the_command_is_a_script_that_can_be_taken_away() {
    let folder = TemporaryFolder::new();
    let terminal = script(folder.path(), "/home/a b/Odd's.AppImage");
    let file = terminal.folder.join("odddownloader");
    terminal.set(true).unwrap();
    assert!(terminal.is_on());
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.ends_with("exec '/home/a b/Odd'\\''s.AppImage' cli \"$@\"\n"));

    // The line in the profile comes once, and only it goes again.
    fs::write(&terminal.profile, "export EDITOR=vi").unwrap();
    terminal.add_to_profile().unwrap();
    terminal.add_to_profile().unwrap();
    assert_eq!(2, fs::read_to_string(&terminal.profile).unwrap().lines().count());
    terminal.set(false).unwrap();
    assert_eq!(0, fs::read_dir(&terminal.folder).unwrap().count());
    assert_eq!("export EDITOR=vi\n", fs::read_to_string(&terminal.profile).unwrap());

    // Somebody else's program with this name stays.
    fs::write(&file, "#!/bin/sh\necho mine\n").unwrap();
    assert!(terminal.set(true).unwrap_err().to_string().ends_with(" is something else already."));
    terminal.set(false).unwrap();
    assert!(fs::read_to_string(&file).unwrap().contains("mine"));
}

#[test]
fn who_turned_the_command_off_keeps_it_off() {
    let (data, fresh) = (TemporaryFolder::new(), TemporaryFolder::new());
    let terminal = script(data.path(), "/app");
    Settings::load(data.path()).change(|s| s.terminal = Some(false));
    set_unless_off(&terminal, data.path());
    assert!(!terminal.is_on());
    set_unless_off(&terminal, fresh.path());
    assert!(terminal.is_on());
}

#[test]
fn a_broken_file_of_settings_does_not_stop_the_app() {
    for content in [
        "",
        "{",
        "null",
        r#"{"atOnce":"many"}"#,
        r#"{"folder":"not/a/full/path","signInBrowser":"--exec","uiScale":1e300,"audio":"Mp3","subtitleLanguages":null}"#,
    ] {
        let folder = TemporaryFolder::new();
        fs::write(folder.path().join("settings.json"), content).unwrap();
        let settings = Settings::load(folder.path()).get();
        assert_eq!(None, settings.sign_in_browser);
        assert_eq!("", settings.folder);
        assert!((0.8..=1.4).contains(&settings.ui_scale));
        assert!(!settings.to_options().subtitle_languages.is_empty());
        // Only what can't be read is kept beside it.
        let is_broken = folder.path().join("settings.json.broken").exists();
        assert_eq!(!content.ends_with('}') && content != "null" || content.contains("many"), is_broken, "{content}");
    }
}

#[test]
fn only_languages_are_languages() {
    for (text, expected) in [("en, de;pt-BR", "en|de|pt-BR"), ("--exec=x, ../a, en", "en"), ("", "en")] {
        assert_eq!(expected, preferences::languages(text).join("|"));
    }
}

// TerminalCommandTests

#[test]
fn adds_its_folder_and_takes_only_that_away() {
    const OTHERS: &str = r"%USERPROFILE%\bin;C:\Tools";
    let path = MadeUpPath::default();
    path.write(OTHERS, PathKind::Expands).unwrap();
    let terminal = InPath::new(r"C:\Apps\Odd", path.clone());
    let now = || path.read().unwrap().unwrap();

    assert!(!terminal.is_on());
    terminal.set(true).unwrap();
    terminal.set(true).unwrap();
    assert!(terminal.is_on());
    assert_eq!((format!(r"{OTHERS};C:\Apps\Odd"), PathKind::Expands), now());
    terminal.set(false).unwrap();
    assert_eq!((OTHERS.to_owned(), PathKind::Expands), now());

    // However somebody has written it.
    path.write(r#"C:\A;; "c:\apps\ODD\" "#, PathKind::Plain).unwrap();
    assert!(terminal.is_on());
    terminal.set(false).unwrap();
    assert_eq!((r"C:\A".to_owned(), PathKind::Plain), now());
}

#[test]
fn the_log_says_where_and_not_what() {
    let secret = r"C:\Users\me\My private title.mp4";
    let inner = fs::File::open(Path::new("not there").join(secret)).unwrap_err();
    let error = odd_tools::Error::Io(inner);
    let text = log::describe(&error);
    assert!(text.contains("io::Error NotFound"));
    assert!(text.contains("mod.rs:"));
    let others: [Box<dyn std::error::Error>; 3] = [
        Box::new(Wrong(secret.into())),
        Box::new(io::Error::other(secret)),
        Box::new(odd_tools::Error::Tool { message: secret.into(), inner: Some(secret.into()) }),
    ];
    for text in others.iter().map(|error| log::describe(&**error)).chain([text]) {
        assert!(!text.contains("private") && !text.contains("me\\"), "{text}");
    }
}

// Only here

/// The part that talks to Windows, in a registry of its own that is a file in a temporary folder.
#[cfg(windows)]
#[test]
fn a_path_in_the_registry_stays_as_it_was_written() {
    use crate::terminal_command::RegistryPath;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{KEY_ALL_ACCESS, RegCloseKey, RegLoadAppKeyW};
    let folder = TemporaryFolder::new();
    let file: Vec<u16> = folder.path().join("hive").as_os_str().encode_wide().chain([0]).collect();
    let mut root = std::ptr::null_mut();
    // SAFETY: the name ends with a zero, and both live through the call.
    assert_eq!(0, unsafe { RegLoadAppKeyW(file.as_ptr(), &mut root, KEY_ALL_ACCESS, 0, 0) });
    {
        let path = || RegistryPath::below(root, "Environment");
        assert_eq!(None, path().read().unwrap());
        let long = format!(r"%USERPROFILE%\bin;C:\é😀;{}", "x".repeat(5000));
        for (text, kind) in [("", PathKind::Plain), (&*long, PathKind::Plain), (r"%A%;b", PathKind::Expands)] {
            path().write(text, kind).unwrap();
            assert_eq!(Some((text.to_owned(), kind)), path().read().unwrap());
        }
        let terminal = InPath::new(r"C:\Apps\Odd", path());
        terminal.set(true).unwrap();
        assert!(terminal.is_on());
        assert_eq!(Some((r"%A%;b;C:\Apps\Odd".to_owned(), PathKind::Expands)), path().read().unwrap());
    }
    // SAFETY: it was opened above, and is not used any more.
    unsafe { RegCloseKey(root) };
}

#[test]
fn the_window_reads_and_changes_all_of_it_as_json() {
    let folder = TemporaryFolder::new();
    let settings = Settings::load(folder.path());
    settings.change_json(r#"{"maxHeight":720,"sounds":"Pop","presets":[{"name":"a"}],"notKnown":1}"#).unwrap();
    let now = settings.get();
    assert_eq!((Some(720), 2, 1), (now.max_height, now.at_once, now.presets.len()));
    settings.change_json(r#"{"maxHeight":null}"#).unwrap();
    assert_eq!((None, 1), (settings.get().max_height, settings.get().presets.len()));
    // All or nothing.
    let before = settings.to_json();
    for bad in [r#"{"atOnce":5,"auto":3}"#, "[]", "null", r#"{"atOnce":5"#] {
        assert!(settings.change_json(bad).is_err(), "{bad}");
    }
    assert_eq!(before, settings.to_json());
    assert_eq!(before, fs::read_to_string(settings.path()).unwrap());
    assert_eq!(settings.get(), Preferences::from_json(&before).unwrap());
}

#[test]
fn who_listens_hears_of_every_change_until_forgotten() {
    let folder = TemporaryFolder::new();
    let settings = Arc::new(Settings::load(folder.path()));
    let heard = Arc::new(AtomicUsize::new(0));
    let (inside, count): (Weak<Settings>, _) = (Arc::downgrade(&settings), heard.clone());
    let listener = settings.on_changed(move || {
        count.fetch_add(1, Ordering::SeqCst);
        // It can ask and change, too.
        let settings = inside.upgrade().unwrap();
        if settings.get().at_once == 3 {
            settings.change(|s| s.at_once = 4);
        }
    });
    settings.change(|s| s.at_once = 3);
    assert_eq!((2, 4), (heard.load(Ordering::SeqCst), settings.get().at_once));
    settings.forget(listener);
    settings.change(|s| s.at_once = 5);
    assert_eq!(2, heard.load(Ordering::SeqCst));
}

#[test]
fn many_threads_lose_nothing() {
    let folder = TemporaryFolder::new();
    let settings = Settings::load(folder.path());
    std::thread::scope(|all| {
        for thread in 0..4 {
            let settings = &settings;
            all.spawn(move || (0..5).for_each(|i| settings.save_preset(&format!("{thread} {i}"))));
        }
    });
    assert_eq!(20, settings.get().presets.len());
    assert_eq!(settings.get(), Settings::load(folder.path()).get());
}

/// The file is not looked at again, so the last one to save wins. That is why a command asks the window.
#[test]
fn the_last_one_to_save_wins() {
    let folder = TemporaryFolder::new();
    let (one, other) = (Settings::load(folder.path()), Settings::load(folder.path()));
    one.change(|s| s.at_once = 7);
    other.change(|s| s.many_links = true);
    let now = Settings::load(folder.path()).get();
    assert_eq!((2, true), (now.at_once, now.many_links));
}

#[test]
fn what_is_odd_in_a_preset_stays_in_the_file() {
    let odd = r#"{"presets":[{"name":"a","video":99,"audio":"Opus"}]}"#;
    let settings = Preferences::from_json(odd).unwrap();
    assert_eq!(VideoKind::Mp4, settings.presets[0].video);
    let json = settings.to_json();
    assert!(json.contains("\"video\": 99,"));
    // C# leaves out what was not there, and only that.
    let presets = &json[json.find("\"presets\"").unwrap()..json.find(']').unwrap()];
    assert!(!presets.contains("ytDlpOptions") && !presets.contains("\"folder\""));
}

#[test]
fn names_of_presets_are_the_same_for_a_person() {
    for (a, b) in [("Podcast", "PODCAST"), ("ﬁn", "FIN"), ("é", "E\u{301}"), ("a\u{200B}", "A"), ("ς", "Σ")] {
        assert!(same_name(a, b), "{a} {b}");
    }
    for (a, b) in [("a", "b"), ("e", "é"), ("a ", "a"), ("a", "ａ"), ("a-b", "ab"), ("ß", "ss")] {
        assert!(!same_name(a, b), "{a} {b}");
    }
}

#[test]
fn a_time_is_written_as_the_country_does() {
    for (language, expected) in
        [("en_US.UTF-8", "11:05 PM"), ("de_DE.UTF-8", "23:05"), ("C.UTF-8", "23:05"), ("", "23:05"), ("fr_CA", "23:05")]
    {
        assert_eq!(expected, clock::write_in(language, 23, 5));
    }
    assert_eq!("12:00 AM", clock::write_in("en_US", 0, 0));
    assert!(clock::next(clock::late()).is_some());
}

#[test]
fn a_mac_has_the_command_only_where_the_app_stays() {
    use crate::terminal_command::is_installed_on_mac;
    assert!(is_installed_on_mac("/Applications/OddDownloader.app/Contents/MacOS/OddDownloader"));
    assert!(!is_installed_on_mac("/Volumes/OddDownloader/OddDownloader.app/Contents/MacOS/OddDownloader"));
    assert!(!is_installed_on_mac("/private/var/AppTranslocation/1/d/OddDownloader.app/Contents/MacOS/OddDownloader"));
    assert!(!is_installed_on_mac("/usr/bin/odddownloader"));
}

#[test]
fn a_log_that_is_full_starts_again() {
    let folder = TemporaryFolder::new();
    let log = Log::new(folder.path());
    fs::write(log.file(), vec![b'x'; 512 * 1024]).unwrap();
    log.write("WARN", "a", "One.", None);
    assert!(fs::metadata(log.file()).unwrap().len() > 512 * 1024);
    log.write("WARN", "a", "Two.", None);
    let text = fs::read_to_string(log.file()).unwrap();
    assert_eq!(" WARN a: Two.", text[20..].trim_end());
    assert_eq!("Z", &text[19..20]);
    assert!(folder.path().join("log.txt.old").exists());
}

/// Another program, such as one that looks for viruses, can have the file for a moment.
#[cfg(windows)]
#[test]
fn a_file_that_is_in_use_loses_no_settings() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = TemporaryFolder::new();
    Settings::load(folder.path()).change(|s| s.at_once = 7);
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(folder.path().join("settings.json")).unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        drop(held);
    });
    assert_eq!(7, Settings::load(folder.path()).get().at_once);
    other.join().unwrap();
}
