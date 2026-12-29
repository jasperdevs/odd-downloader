//! Every command as somebody types it, with a yt-dlp that is played.

use odd_base::choices::{AudioKind, DownloadChoice, PartChoice};
use odd_base::job::{EngineOptions, Job, JobState};
use odd_base::times;
use odd_command::{World, answer, commands, run_in};
use odd_commands::Terminal;
use odd_queue::{DownloadQueue, Fetcher, OwnList, WindowLine, queue_control};
use odd_settings::{Settings, TerminalCommand, as_command, setting_names};
use odd_tools::made_up::{FakeRunner, FakeWeb, TemporaryFolder};
use odd_tools::{Error, RunResult, Runner, Stop, ToolSources, ToolStore};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FILM: &str = "https://a.example/film";
const LIST: &str = "https://a.example/list";
const GONE: &str = "https://a.example/gone";

/// A PATH that is played.
#[derive(Default)]
struct PlayedPath(AtomicBool);

impl TerminalCommand for PlayedPath {
    fn is_possible(&self) -> bool {
        true
    }
    fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    fn set(&self, on: bool) -> std::io::Result<()> {
        self.0.store(on, Ordering::Relaxed);
        Ok(())
    }
    fn needs_profile(&self) -> bool {
        false
    }
    fn add_to_profile(&self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Stage {
    folder: TemporaryFolder,
    /// What yt-dlp got for the last download.
    args: Arc<Mutex<Vec<String>>>,
    runner: Arc<dyn Runner>,
    world: Arc<World>,
}

impl Stage {
    fn new() -> Self {
        let folder = TemporaryFolder::new();
        let (data, out) = (folder.path().join("data"), folder.path().join("out"));
        fs::create_dir_all(&out).unwrap();
        let end = std::env::consts::EXE_SUFFIX;
        let yt_dlp = if cfg!(windows) {
            "yt-dlp.exe"
        } else if cfg!(target_os = "macos") {
            "yt-dlp_macos"
        } else {
            "yt-dlp_linux"
        };
        for (tool, version, file) in [
            ("ytdlp", "2026.12.12", yt_dlp.to_owned()),
            ("ffmpeg", "8.0.1", format!("ffmpeg{end}")),
            ("deno", "2.6.1", format!("deno{end}")),
        ] {
            let place = data.join("tools").join(tool);
            fs::create_dir_all(place.join(version)).unwrap();
            fs::write(place.join(version).join(file), "").unwrap();
            fs::write(place.join("state.json"), json!({ "current": version, "proven": true }).to_string()).unwrap();
        }
        Settings::load(&data).change(|s| s.folder = out.to_string_lossy().into_owned());
        let args = Arc::<Mutex<Vec<String>>>::default();
        let of_runner = args.clone();
        let runner: Arc<dyn Runner> =
            Arc::new(FakeRunner::new(move |_, args, say, stop| play(&of_runner, args, say, stop)));
        let terminal = Box::new(PlayedPath::default());
        let world = World::made(&data, Arc::new(FakeWeb::new()), runner.clone(), terminal);
        Self { folder, args, runner, world }
    }

    fn data(&self) -> PathBuf {
        self.folder.path().join("data")
    }

    fn out(&self) -> PathBuf {
        self.folder.path().join("out")
    }

    fn out_file(&self, name: &str) -> String {
        self.out().join(name).to_string_lossy().into_owned()
    }

    fn args(&self) -> String {
        self.args.lock().unwrap().join(" ")
    }

    /// In a pipe.
    fn run(&self, typed: &[&str]) -> (u8, String, String) {
        self.run_with(typed, None, "")
    }

    /// With `answers` in a terminal.
    fn run_with(&self, typed: &[&str], answers: Option<&str>, input: &str) -> (u8, String, String) {
        let (terminal, written) = Terminal::made(answers, input, false);
        let code = self.run_on(typed, &terminal);
        (code, written.out(), written.error())
    }

    fn run_on(&self, typed: &[&str], terminal: &Terminal) -> u8 {
        run_in(&self.world, &typed.iter().map(|&word| word.to_owned()).collect::<Vec<_>>(), terminal)
    }

    fn is_work_empty(&self) -> bool {
        is_empty(&self.data().join("work"))
    }
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().next().is_none()
}

fn json_of(link: &str) -> String {
    if link == LIST {
        let entry = |id: &str, title: &str| json!({ "_type": "url", "ie_key": "T", "id": id, "url": format!("https://a.example/{id}"), "title": title });
        return json!({ "_type": "playlist", "id": "l", "title": "Films", "extractor_key": "T", "webpage_url": LIST, "entries": [entry("1", "One"), entry("2", "Two"), entry("3", "Three")] }).to_string();
    }
    let name = link.rsplit('/').next().unwrap();
    json!({
        "_type": "video", "id": &link[link.len() - 1..], "title": format!("Film {name}"), "duration": 60, "extractor_key": "T", "webpage_url": link,
        "chapters": [{ "title": "End", "start_time": 50, "end_time": 60 }],
        "formats": [{ "format_id": "1", "ext": "mp4", "height": 720, "width": 1280, "vcodec": "avc1.64", "acodec": "mp4a.40.2", "filesize": 1000, "protocol": "https" }],
    })
    .to_string()
}

fn play(
    seen: &Mutex<Vec<String>>,
    args: &[String],
    say: Option<&dyn Fn(&str)>,
    stop: &Stop,
) -> Result<RunResult, Error> {
    // It gets the link, or what it said about it a moment ago.
    let [.., before, last] = args else { panic!("yt-dlp without a link") };
    let link = if before == "--load-info-json" {
        let info: Value = serde_json::from_slice(&fs::read(last)?).unwrap();
        info["webpage_url"].as_str().unwrap().to_owned()
    } else {
        last.clone()
    };
    if link == GONE {
        return Ok(FakeRunner::bad(&[
            "ERROR: [T] gone: Video unavailable. This video has been removed by the uploader",
        ]));
    }
    let Some(paths) = args.iter().position(|arg| arg == "--paths") else {
        return Ok(FakeRunner::good(&[&json_of(&link)]));
    };
    *seen.lock().unwrap() = args.to_vec();
    if link.ends_with("slow") {
        while !stop.wait(Duration::from_secs(60)) {}
        return Err(Error::Stopped);
    }
    let end = if args.iter().any(|arg| arg == "mp3") { ".mp3" } else { ".mp4" };
    let path = Path::new(&args[paths + 1]).join(format!("00001-0-x{end}"));
    fs::write(&path, format!("content of {link}"))?;
    if let Some(say) = say {
        say(&format!("ODD-FILE\t{}\t\"T\"\tNA\tNA\tNA\t\"x\"\tNA", json!(path)));
    }
    Ok(FakeRunner::good(&[]))
}

fn lines(text: &str) -> Vec<Value> {
    text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn answered(code: u8, out: impl Into<String>, error: impl Into<String>) -> (u8, String, String) {
    (code, out.into(), error.into())
}

#[test]
fn a_link_is_enough() {
    let stage = Stage::new();
    let file = stage.out_file("Film film.mp4");
    assert_eq!(stage.run(&[FILM]), answered(0, format!("{file}\n"), ""));
    // The second time it is there, and in another folder it is not.
    assert_eq!(stage.run(&["get", FILM]), answered(0, format!("{file}\n"), "Already there:\n"));
    let other = stage.out().join("other");
    let there = other.join("Film film.mp4");
    assert_eq!(stage.run(&[FILM, "-o", other.to_str().unwrap()]).1, format!("{}\n", there.display()));
    assert_eq!(stage.run(&[FILM, "--again"]).1, format!("{}\n", stage.out_file("Film film (2).mp4")));
    assert!(stage.is_work_empty());
}

#[test]
fn a_mistake_says_what_to_change() {
    let all: &[(&str, &[&str])] = &[
        ("\"not\" is not a link, and no command.", &["not", "a", "link"]),
        ("There is no option --exec.", &[FILM, "--exec", "x"]),
        ("--quality can be a height such as 720, or best, not \"big\".", &[FILM, "--quality", "big"]),
        ("--quality is for a video, and this is only the sound.", &[FILM, "--quality", "720", "--audio", "mp3"]),
        ("--audio can be mp3, m4a, opus, flac, wav or original, not \"ogg\".", &[FILM, "--audio", "ogg"]),
        (
            "--format is for a video, and this is only the sound. Use --audio.",
            &[FILM, "--format", "mkv", "--audio", "mp3"],
        ),
        ("--format mkv does not make a .webm file.", &[FILM, "--format", "mkv", "-o", "a.webm"]),
        ("--audio-quality is for --audio mp3, m4a, or opus.", &[FILM, "--audio", "flac", "--audio-quality", "192"]),
        ("--at needs a time of the day such as 23:30, not \"25:00\".", &[FILM, "--at", "25:00"]),
        ("--audio-language needs a short code such as es, not \"!!\".", &[FILM, "--audio-language", "!!"]),
        ("--only-subtitles is for the whole video", &[FILM, "--only-subtitles", "--audio", "mp3"]),
        ("--names: There is no {artist}.", &[FILM, "--names", "{artist}"]),
        ("There are no presets yet.", &[FILM, "--preset", "Podcast"]),
        ("There is no preset \"x\".", &["presets", "x"]),
        ("--to is missing: mp4,", &["convert", "a.mkv"]),
        ("--audio-quality is for mp3, m4a, and opus.", &["convert", "a.mkv", "--to", "wav", "--audio-quality", "128"]),
        ("--audio m4a does not make a .mp3 file.", &[FILM, "--audio", "m4a", "-o", "a.mp3"]),
        (
            "A file can end in .mp4, .mkv, .webm, .mp3, .m4a, .opus, .flac, or .wav, not in .avi.",
            &[FILM, "-o", "a.avi"],
        ),
        ("--to has to be later than --from.", &[FILM, "--from", "2:00", "--to", "1:00"]),
        ("--from needs a time such as 1:20, not \"early\".", &[FILM, "--from", "early"]),
        ("Use either times or chapters, not both.", &[FILM, "--from", "0:01", "--chapter", "End"]),
        ("\"5-2\" is not a list of numbers such as 1-5,8.", &[FILM, "--items", "5-2"]),
        ("--sign-in can be brave,", &[FILM, "--sign-in", "netscape"]),
        ("--at-once needs a number from 1 to 10, not \"99\".", &[FILM, "--at-once", "99"]),
        ("--exec can't be passed on to yt-dlp.", &[FILM, "--", "--exec", "calc"]),
        ("--cookies can't be passed on to yt-dlp.", &[FILM, "--", "--cookies=a.txt"]),
        ("--proxy can't be passed on to yt-dlp.", &[FILM, "--", "--sponsorblock-remove", "sponsor", "--proxy", "x"]),
        ("--format needs something after it.", &[FILM, "--", "-f"]),
        (
            "One name is for one video, and these are 2 links. Use a folder.",
            &[FILM, "https://a.example/2", "--name", "x"],
        ),
        ("Use either -o - or --json. Both write to the same place.", &[FILM, "-o", "-", "--json"]),
        ("There is no setting \"colour\".", &["settings", "colour"]),
        ("at-once can be a number from 1 to 10, not \"many\".", &["settings", "at-once", "many"]),
        ("There is no helper \"vlc\". There are yt-dlp, ffmpeg, and deno.", &["go-back", "vlc"]),
        ("The list of the window needs a folder, not a file.", &["add", FILM, "-o", "a.mp4"]),
    ];
    let stage = Stage::new();
    for (message, typed) in all {
        let (code, text, error) = stage.run(typed);
        assert_eq!((code, &*text), (2, ""), "{typed:?}");
        assert!(error.starts_with(&format!("odddownloader: {message}")), "{typed:?}: {error}");
        assert!(is_empty(&stage.out()));
    }
}

#[test]
fn options_reach_yt_dlp() {
    let stage = Stage::new();
    let args = |typed: &[&str]| {
        stage.run(&[&[FILM], typed].concat());
        stage.args()
    };
    let has = |args: &str, part: &str| assert!(args.contains(part), "{part} is not in {args}");
    let first = args(&[
        "--quality",
        "720p",
        "--from",
        "0:10",
        "--to",
        "20",
        "--speed",
        "2MB",
        "--",
        "-N",
        "8",
        "--sponsorblock-remove=sponsor",
    ]);
    has(&first, "res:720");
    has(&first, "*0:00:10-0:00:20");
    has(&first, "--limit-rate 2000000");
    has(&first, "--concurrent-fragments 8 --sponsorblock-remove sponsor --load-info-json ");
    let second = args(&["--again", "--subtitles", "en,de", "--sponsors", "remove", "--format", "mkv"]);
    has(&second, "--embed-subs --sub-langs en,en-.*,de,de-.*");
    has(&second, "--sponsorblock-remove sponsor");
    has(&args(&["--audio", "opus", "--audio-quality", "128"]), "--audio-format opus");
    let plain = args(&["--plain", "--chapter", "End"]);
    assert!(!plain.contains("--embed"));
    has(&plain, "^End$");
}

#[test]
fn the_end_of_the_name_says_what_it_is() {
    let stage = Stage::new();
    let song = stage.out_file("My song.mp3");
    assert_eq!(stage.run(&[FILM, "-o", &song]), answered(0, format!("{song}\n"), ""));
    assert!(stage.args().contains("--audio-format mp3"));

    // The same again is there. Another one asks first, and in a script changes nothing.
    assert_eq!(stage.run(&[FILM, "-o", &song]), answered(0, format!("{song}\n"), "Already there:\n"));
    let other = ["https://a.example/2", "-o", &song];
    let refused = format!("odddownloader: Replace {song}? Add --yes if you want that. Nothing was changed.\n");
    assert_eq!(stage.run(&other), answered(3, "", refused));
    assert_eq!(fs::read_to_string(&song).unwrap(), format!("content of {FILM}"));
    assert_eq!(stage.run_with(&other, Some("\n"), "").0, 3);
    let (code, text, _) = stage.run(&[&other[..], &["--yes"]].concat());
    assert_eq!((code, text), (0, format!("{song}\n")));
    assert_eq!(fs::read_to_string(&song).unwrap(), "content of https://a.example/2");
    assert_eq!(fs::read_dir(stage.out()).unwrap().count(), 1);
}

#[test]
fn pipes_give_links_and_take_the_file() {
    let stage = Stage::new();
    let input = format!("{FILM}\r\nsome text\n\n{GONE}\nhttps://a.example/2\n");
    let (code, text, _) = stage.run_with(&["-", "--json"], None, &input);
    assert_eq!(code, 1);
    let rows = lines(&text);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.iter().filter_map(|row| row["error"].as_str()).collect::<Vec<_>>(), ["removed"]);
    let files: Vec<_> = rows.iter().filter_map(|row| row["output"].as_str()).collect();
    assert!(files.len() == 2 && files.iter().all(|file| Path::new(file).is_file()));

    let list = stage.out_file("links.txt");
    fs::write(&list, FILM).unwrap();
    assert_eq!(stage.run(&["--files-from", &list, "--quiet"]).0, 0);
    assert_eq!(stage.run_with(&["-"], None, "nothing").0, 2);

    let (terminal, written) = Terminal::made(None, "", true);
    assert_eq!(stage.run_on(&[FILM, "-o", "-"], &terminal), 0);
    assert_eq!((written.out(), written.error()), (String::new(), String::new()));
    assert_eq!(String::from_utf8(written.result()).unwrap(), format!("content of {FILM}"));
    assert!(stage.is_work_empty());
    // Into a terminal it would be noise.
    assert_eq!(stage.run_with(&[FILM, "-o", "-"], Some(""), "").0, 2);
}

#[test]
fn playlists_come_whole_or_in_part() {
    let stage = Stage::new();
    let (code, text, _) = stage.run(&[LIST, "--items", "1,3"]);
    assert_eq!(code, 0);
    let mut files: Vec<_> = text.lines().map(Path::new).collect();
    files.sort();
    let names: Vec<_> = files.iter().map(|file| file.file_name().unwrap()).collect();
    assert_eq!(names, ["1 One.mp4", "3 Three.mp4"]);
    assert_eq!(files[0].parent().unwrap().file_name().unwrap(), "Films");
    assert!(stage.run(&[LIST, "--items", "9"]).2.contains("There is no video 9 in this list. It has 3."));
    assert!(stage.run(&[FILM, "--chapter", "Start"]).2.contains("There is no chapter \"Start\". There are: End."));
}

#[test]
fn a_dry_run_downloads_nothing() {
    let stage = Stage::new();
    let (code, text, _) = stage.run(&[FILM, "--dry-run", "--json"]);
    let row = &lines(&text)[0];
    assert_eq!((code, row["title"].as_str(), row["bytes"].as_i64()), (0, Some("Film film"), Some(1000)));
    let said = stage.run(&[FILM, "--dry-run"]).1;
    assert!(said.starts_with("Would get: Film film, plays everywhere, about"), "{said}");
    assert!(is_empty(&stage.out()));
    assert_eq!(stage.args(), "");
}

#[test]
fn stopping_leaves_nothing_half_made() {
    let stage = Stage::new();
    let (terminal, written) = Terminal::made(None, "", false);
    let code = std::thread::scope(|scope| {
        let going = scope.spawn(|| stage.run_on(&["https://a.example/slow"], &terminal));
        while stage.args().is_empty() && !going.is_finished() {
            std::thread::sleep(Duration::from_millis(10));
        }
        terminal.stop().stop();
        going.join().unwrap()
    });
    assert_eq!((code, written.out(), written.error()), answered(130, "", "odddownloader: Stopped.\n"));
    assert!(is_empty(&stage.out()));
    assert!(stage.is_work_empty());
}

#[test]
fn info_shows_what_there_is() {
    let stage = Stage::new();
    let (code, text, _) = stage.run(&["info", FILM, LIST, GONE, "--json"]);
    let rows = lines(&text);
    assert_eq!((code, rows.len()), (1, 3));
    assert_eq!(rows[0]["qualities"][0]["height"], 720);
    assert_eq!(rows[1]["videos"][1]["title"], "Two");
    assert_eq!(rows[2]["error"], "removed");
    assert!(stage.run(&["info", FILM]).1.contains("720p"));
}

#[test]
fn the_list_of_the_window_can_be_changed_without_it() {
    let stage = Stage::new();
    let run = |typed: &[&str]| stage.run(typed);
    assert!(run(&["queue"]).2.contains("The list is empty."));
    assert_eq!(run(&["add", LIST, "--audio", "mp3"]).0, 0);
    assert!(run(&["add", LIST, "--audio", "mp3"]).2.contains("--again adds it anyway"));
    let rows = lines(&run(&["queue", "--json"]).1);
    assert_eq!(rows.iter().map(|row| row["state"].as_str().unwrap()).collect::<Vec<_>>(), ["waiting"; 3]);

    assert!(run(&["pause", "2"]).1.contains("paused    Two"));
    assert!(run(&["first", "3"]).1.contains("  1  waiting   Three"));
    let (code, _, error) = run(&["pause", "9", "1"]);
    let unknown = "odddownloader: 9: That is not in the list. \"odddownloader queue\" shows it.\n";
    assert_eq!((code, &*error), (1, unknown));
    assert_eq!(run(&["resume"]).1.lines().count(), 2);

    assert_eq!(run(&["remove", "1"]).0, 3);
    assert!(run(&["remove", "1", "--dry-run"]).1.contains("Three"));
    assert_eq!(run(&["remove", rows[0]["id"].as_str().unwrap(), "3", "--yes"]).0, 0);
    assert_eq!(lines(&run(&["queue", "--json"]).1).len(), 1);
    assert!(run(&["clear"]).2.contains("nothing to change"));
    // Nothing of that has downloaded anything.
    assert_eq!(stage.args(), "");
}

#[test]
fn an_open_window_changes_its_list_itself() {
    let stage = Stage::new();
    let web = Arc::new(FakeWeb::new());
    let tools = ToolStore::new(stage.data().join("tools"), ToolSources::new(web.clone()), web, stage.runner.clone());
    let fetcher = Arc::new(Fetcher::new(Arc::new(tools), stage.runner.clone(), stage.data()));
    let options = EngineOptions { folder: stage.out().to_string_lossy().into_owned(), ..EngineOptions::default() };
    let window = DownloadQueue::only_list(fetcher, &stage.data(), options);
    let line = WindowLine::new(&stage.data());
    let _open = line.open().unwrap().unwrap();
    let stop = Stop::new();
    /// Also when something below is wrong. Otherwise the thread would listen for ever.
    struct AtLast<'a>(&'a Stop);
    impl Drop for AtLast<'_> {
        fn drop(&mut self) {
            self.0.stop();
        }
    }
    std::thread::scope(|scope| {
        let _at_last = AtLast(&stop);
        scope.spawn(|| line.listen(&|request| queue_control::answer(&window, request), &|_| {}, &stop));
        assert_eq!(stage.run(&["add", LIST]).0, 0);
        assert_eq!(window.jobs().len(), 3);
        assert_eq!(stage.run(&["pause"]).0, 0);
        assert!(window.jobs().iter().all(|job| job.state == JobState::Paused));
        assert_eq!(lines(&stage.run(&["queue", "--json"]).1).len(), 3);
        // One right after the other, as a script does it.
        for number in 0..200 {
            let (code, _, error) = stage.run(&["queue"]);
            assert_eq!(code, 0, "Number {number}: {error}");
        }
    });
}

#[test]
fn an_updater_that_goes_on_does_not_hold_up_the_command() {
    // It says its line, starts something that keeps the output open for 20 seconds, and ends.
    #[cfg(windows)]
    let mut start = {
        use std::os::windows::process::CommandExt;
        let mut start = Command::new("cmd.exe");
        start.raw_arg("/d /c \"echo Installed: 0.0.1& echo Installing: 0.1.0& start /b ping -n 21 127.0.0.1\"");
        start.creation_flags(0x0800_0000);
        start
    };
    #[cfg(unix)]
    let mut start = {
        let mut start = Command::new("/bin/sh");
        start.args(["-c", "echo Installed: 0.0.1; echo Installing: 0.1.0; sleep 20 &"]);
        start
    };
    let app = start.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let begin = Instant::now();
    assert_eq!(answer(app, &Stop::new()).unwrap(), ["Installed: 0.0.1", "Installing: 0.1.0"]);
    assert!(begin.elapsed() < Duration::from_secs(10));
}

#[test]
fn forgetting_makes_it_come_again() {
    let stage = Stage::new();
    stage.run(&[FILM]);
    assert_eq!(stage.run(&["forget"]), answered(0, "", "Forgotten. The files are still there.\n"));
    assert!(stage.run(&[FILM]).1.ends_with("Film film (2).mp4\n"));
}

#[test]
fn every_setting_can_be_read_and_changed() {
    let stage = Stage::new();
    let all = lines(&stage.run(&["settings", "--json"]).1);
    let names: Vec<_> = setting_names::all().iter().map(|one| one.name).collect();
    assert_eq!(all.iter().map(|row| row["name"].as_str().unwrap()).collect::<Vec<_>>(), names);
    let folder = stage.out_file("new");
    let others = HashMap::from([
        ("folder", &*folder),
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
    ]);
    // Unlike in C# also "terminal", because its PATH is played here.
    for name in names {
        let before = stage.run(&["settings", name]).1;
        let wanted = others.get(name).copied().unwrap_or(if before.trim() == "on" { "off" } else { "on" });
        assert_ne!(before.trim(), wanted, "{name}");
        let (code, text, error) = stage.run(&["settings", name, wanted, "--yes"]);
        assert_eq!((code, text), (0, format!("{wanted}\n")), "{name}: {error}");
        assert_eq!(stage.run(&["settings", name]).1, format!("{wanted}\n"));
    }
    assert_eq!(stage.run(&["settings", "speed-limit", "off"]).1, "off\n");
    // What it means is said before it is on, and in a script nobody would read that.
    stage.run(&["settings", "sign-in", "off"]);
    let (refused, _, why) = stage.run(&["settings", "sign-in", "firefox"]);
    assert_eq!(refused, 3);
    assert!(why.contains("Some sites close accounts"));
    assert_eq!(Settings::load(&stage.data()).get().sign_in_browser, None);
}

#[test]
fn the_rest_answers_too() {
    let stage = Stage::new();
    let helpers = "yt-dlp  2026.12.12\nFFmpeg  8.0.1\nDeno    2.6.1\n";
    assert_eq!(stage.run(&["helpers"]), answered(0, helpers, ""));
    assert!(stage.run(&["go-back"]).2.contains("There is no earlier version"));
    assert_eq!(stage.run(&["log"]).0, 0);
    let version = stage.run(&["--version"]).1;
    let numbers = version.trim_end().strip_prefix("odddownloader ").unwrap();
    assert_eq!(numbers.split('.').filter(|number| number.parse::<u32>().is_ok()).count(), 3, "{version}");
    for shell in ["powershell", "bash", "zsh", "fish"] {
        assert!(stage.run(&["completions", shell]).1.contains("audio"));
    }
    for command in commands(&stage.world, Vec::new()).commands() {
        let help = stage.run(&["help", command.name()]).1;
        // The example for bash comes from the shared kit, and this name is too long for it.
        if command.name() != "completions" {
            assert!(help.lines().all(|line| line.chars().count() <= 80), "{help}");
        }
        assert_eq!(stage.run(&[command.name(), "--help"]).1, help);
    }
}

#[test]
fn a_copied_command_gets_the_same_again() {
    let mut job = Job {
        id: "x".into(),
        link: "https://a.example/watch?v=1&t=2".into(),
        folder: "/my films".into(),
        list_item: Some(3),
        ..Job::default()
    };
    job.choice.max_height = Some(720);
    job.choice.part = Some(PartChoice { start: Some(80.0), end: Some(125.5), chapters: vec![] });
    assert_eq!(
        as_command::words(&job, "/"),
        [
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
            "/my films"
        ]
    );
    assert_eq!(
        as_command::line(&job, "/my films"),
        "odddownloader 'https://a.example/watch?v=1&t=2' --items 3 --quality 720 --from 1:20 --to 125.5"
    );
    let part = PartChoice { chapters: vec!["It's over".into()], ..PartChoice::default() };
    let choice =
        DownloadChoice { audio_only: true, audio: AudioKind::M4a, part: Some(part), ..DownloadChoice::default() };
    let song = Job { list_item: None, choice, ..job };
    assert_eq!(
        as_command::words(&song, "/my films"),
        ["https://a.example/watch?v=1&t=2", "--audio", "m4a", "--chapter", "It's over"]
    );
}

#[test]
fn two_at_once_do_not_share_a_folder() {
    let folder = TemporaryFolder::new();
    let one = OwnList::start(folder.path()).unwrap();
    let two = OwnList::start(folder.path()).unwrap();
    let first = one.folder().to_owned();
    assert_ne!(first, two.folder());
    drop((one, two));
    assert_eq!(OwnList::start(folder.path()).unwrap().folder(), first);
}

#[test]
fn reads_times() {
    for (text, seconds) in [
        ("90", Some(90.0)),
        ("1:30.5", Some(90.5)),
        ("1:02:03", Some(3723.0)),
        ("1:60", None),
        ("-5", None),
        ("abc", None),
        ("1:2:3:4", None),
    ] {
        assert_eq!(times::read(text), seconds, "{text}");
    }
}
