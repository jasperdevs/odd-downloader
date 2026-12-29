use crate::made_up::{FakeRunner, FakeWeb, QuickClock, TemporaryFolder, zip};
use crate::tool_sources::{hash_of, only_hash};
use crate::tool_store::{ToolState, is_older};
use crate::unpack::{inside, unpack};
use crate::{Error, HttpWeb, Processor, Stop, System, Tool, ToolSources, ToolStore, Web, signed_list};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const HOME: &str = "https://github.com/denoland/deno/releases/";
const SUMS: &[u8] = include_bytes!("../../recorded/SHA2-256SUMS");
const SIGNATURE: &[u8] = include_bytes!("../../recorded/SHA2-256SUMS.sig");

struct Room {
    folder: TemporaryFolder,
    web: Arc<FakeWeb>,
    broken: Arc<Mutex<Vec<String>>>,
    stop: Stop,
}

impl Room {
    fn new() -> Self {
        Self { folder: TemporaryFolder::new(), web: Arc::default(), broken: Arc::default(), stop: Stop::new() }
    }

    fn store(&self) -> ToolStore {
        let broken = self.broken.clone();
        let runner = FakeRunner::new(move |program, _, _, _| {
            let program = program.to_string_lossy();
            let is_broken = broken.lock().unwrap().iter().any(|b| program.contains(b));
            Ok(if is_broken { FakeRunner::bad(&["no"]) } else { FakeRunner::good(&["fine"]) })
        });
        let sources = ToolSources::for_computer(self.web.clone(), System::Linux, Processor::X64, false);
        ToolStore::new(self.folder.path(), sources, self.web.clone(), Arc::new(runner)).with_clock(Arc::new(QuickClock))
    }

    /// Puts a version of Deno on the web: it is the helper with the simplest release.
    fn publish(&self, version: &str, wrong_hash: Option<&str>) {
        self.publish_package(version, zip(&[("deno", version.as_bytes())]), wrong_hash);
    }

    fn publish_package(&self, version: &str, package: Vec<u8>, wrong_hash: Option<&str>) {
        let address = format!("{HOME}download/v{version}/deno-x86_64-unknown-linux-gnu.zip");
        let hash: String = Sha256::digest(&package).iter().map(|b| format!("{b:02X}")).collect();
        self.web.put(&address, package);
        self.web.put(address + ".sha256sum", format!("{}  x.zip", wrong_hash.unwrap_or(&hash)));
        self.web.put_redirect(format!("{HOME}latest"), format!("{HOME}tag/v{version}"));
    }

    fn need(&self, store: &ToolStore) -> Result<std::path::PathBuf, Error> {
        store.need(Tool::Deno, &|_| {}, &self.stop)
    }

    fn update(&self, store: &ToolStore) -> Result<bool, Error> {
        store.update(Tool::Deno, false, &|_| {}, &self.stop)
    }
}

fn is_tool_error<T>(result: &Result<T, Error>) -> bool {
    matches!(result, Err(Error::Tool { .. }))
}

#[test]
fn accepts_what_yt_dlp_signed_and_nothing_else() {
    assert!(signed_list::is_from_yt_dlp(SUMS, SIGNATURE));
    let mut changed = SUMS.to_vec();
    changed[3] ^= 1;
    assert!(!signed_list::is_from_yt_dlp(&changed, SIGNATURE));
    for i in (0..SIGNATURE.len()).step_by(37) {
        let mut broken = SIGNATURE.to_vec();
        broken[i] ^= 0x10;
        // The issuer's name in the part that is not signed may change; the list may not.
        signed_list::is_from_yt_dlp(SUMS, &broken);
        assert!(!signed_list::is_from_yt_dlp(&changed, &broken));
    }
    for length in 0..SIGNATURE.len() {
        assert!(!signed_list::is_from_yt_dlp(SUMS, &SIGNATURE[..length]), "{length}");
    }
    // The number at the end is the signature itself.
    for i in SIGNATURE.len() - 512..SIGNATURE.len() {
        let mut broken = SIGNATURE.to_vec();
        broken[i] ^= 1;
        assert!(!signed_list::is_from_yt_dlp(SUMS, &broken), "{i}");
    }
}

#[test]
fn yt_dlp_with_a_changed_list_is_refused() {
    let room = Room::new();
    let home = "https://github.com/yt-dlp/yt-dlp/releases/";
    let list = format!("{home}download/2026.12.12/SHA2-256SUMS");
    room.web.put_redirect(format!("{home}latest"), format!("{home}tag/2026.12.12"));
    room.web.put(&list, SUMS);
    room.web.put(format!("{list}.sig"), SIGNATURE);
    let sources = ToolSources::for_computer(room.web.clone(), System::Windows, Processor::X64, false);
    let release = sources.latest(Tool::YtDlp, false, &room.stop).unwrap();
    assert_eq!("838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7", release.files[0].hash);
    assert!(release.files[0].address.ends_with("/yt-dlp_win.zip"));
    let mut changed = SUMS.to_vec();
    changed[0] ^= 1;
    room.web.put(&list, changed);
    assert!(is_tool_error(&sources.latest(Tool::YtDlp, false, &room.stop)));
}

#[test]
fn every_computer_gets_its_build() {
    let web = Arc::new(FakeWeb::new());
    let sums = std::str::from_utf8(SUMS).unwrap();
    let mut names = HashSet::new();
    for (system, processor, musl) in [
        (System::Windows, Processor::X64, false),
        (System::Windows, Processor::Arm64, false),
        (System::Windows, Processor::X86, false),
        (System::MacOs, Processor::Arm64, false),
        (System::Linux, Processor::X64, false),
        (System::Linux, Processor::Arm64, false),
        (System::Linux, Processor::X64, true),
        (System::Linux, Processor::Arm64, true),
    ] {
        let name = ToolSources::for_computer(web.clone(), system, processor, musl).yt_dlp_asset();
        assert_eq!(64, hash_of(sums, name).unwrap().len());
        assert!(names.insert(name));
    }
}

#[test]
fn reads_the_checksum_that_power_shell_wrote() {
    let text = format!("\r\nAlgorithm : SHA256\r\nHash      : {}\r\nPath      : C:\\a\\deno.zip\r\n", "A".repeat(64));
    assert_eq!("a".repeat(64), only_hash(&text).unwrap());
    assert!(only_hash(&(text.clone() + &text)).is_err() && only_hash("").is_err());
}

#[test]
fn a_download_that_does_not_match_is_not_used() {
    let room = Room::new();
    room.publish("2.0.0", Some(&"0".repeat(64)));
    assert!(is_tool_error(&room.need(&room.store())));
    assert_eq!(None, room.store().program(Tool::Deno));
    // It was tried three times, and nothing of it is left.
    assert_eq!(3, room.web.asked().iter().filter(|a| a.ends_with(".zip")).count());
    assert_eq!(1, fs::read_dir(room.folder.path().join("deno")).unwrap().count());
}

#[test]
fn keeps_the_version_before_and_goes_back_to_it() {
    let room = Room::new();
    let store = room.store();
    room.publish("2.0.0", None);
    room.need(&store).unwrap();
    store.prove(Tool::Deno).unwrap();
    room.publish("2.1.0", None);
    assert!(room.update(&store).unwrap());
    let state = store.state(Tool::Deno);
    assert_eq!(
        (Some("2.1.0"), Some("2.0.0"), false),
        (state.current.as_deref(), state.previous.as_deref(), state.proven)
    );
    assert!(store.go_back(Tool::Deno).unwrap());
    assert!(store.program(Tool::Deno).unwrap().to_string_lossy().contains("2.0.0"));
    // The one that was left is not taken again.
    assert!(!room.update(&store).unwrap());
    assert_eq!(Some("2.0.0"), store.state(Tool::Deno).current.as_deref());
    assert!(!store.go_back(Tool::Deno).unwrap());
}

#[test]
fn two_programs_at_once_get_it_only_once() {
    // The window and three command lines, each with a store of its own.
    let room = Room::new();
    room.publish("2.0.0", None);
    let programs: HashSet<_> = std::thread::scope(|all| {
        let each: Vec<_> = (0..4).map(|_| all.spawn(|| room.need(&room.store()).unwrap())).collect();
        each.into_iter().map(|one| one.join().unwrap()).collect()
    });
    assert_eq!(1, programs.len());
    assert!(programs.iter().all(|p| p.is_file()));
    assert_eq!(1, room.web.asked().iter().filter(|a| a.ends_with(".zip")).count());
}

#[test]
fn a_version_that_does_not_start_is_not_used() {
    let room = Room::new();
    let store = room.store();
    room.publish("2.0.0", None);
    room.need(&store).unwrap();
    room.publish("2.1.0", None);
    room.broken.lock().unwrap().push("2.1.0".into());
    assert!(is_tool_error(&room.update(&store)));
    assert_eq!(Some("2.0.0"), store.state(Tool::Deno).current.as_deref());
    assert_eq!(["2.1.0"][..], store.state(Tool::Deno).bad);
    assert!(!room.update(&store).unwrap());
}

#[test]
fn an_unproven_version_is_not_what_it_goes_back_to() {
    let room = Room::new();
    let store = room.store();
    room.publish("2.0.0", None);
    room.need(&store).unwrap();
    store.prove(Tool::Deno).unwrap();
    for version in ["2.1.0", "2.2.0"] {
        room.publish(version, None);
        room.update(&store).unwrap();
    }
    assert_eq!(Some("2.0.0"), store.state(Tool::Deno).previous.as_deref());
    let folders = fs::read_dir(room.folder.path().join("deno")).unwrap();
    assert_eq!(2, folders.flatten().filter(|f| f.path().is_dir()).count());
}

#[test]
fn the_daily_build_is_not_replaced_by_an_older_monthly_one() {
    assert!(is_older(Tool::YtDlp, "2026.12.12", "2026.12.22.232701"));
    assert!(!is_older(Tool::YtDlp, "2027.01.05", "2026.12.22.232701"));
}

#[test]
fn a_server_that_does_not_answer_is_not_a_cancel() {
    let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", quiet.local_addr().unwrap());
    let web = HttpWeb { patience: Duration::from_millis(200) };
    let stop = Stop::new();
    assert!(matches!(web.bytes(&address, &stop), Err(Error::Web(_))));
    assert!(matches!(web.redirect(&address, &stop), Err(Error::Web(_))));
    let stopped = Stop::new();
    stopped.stop();
    assert!(matches!(web.bytes(&address, &stopped), Err(Error::Stopped)));
    // Also when it is stopped while it waits.
    let web = HttpWeb::new();
    let start = std::time::Instant::now();
    assert!(matches!(web.bytes(&address, &stop.within(Duration::from_millis(100))), Err(Error::Stopped)));
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// Answers each connection by its path, and returns what it was asked.
fn serve(answers: &'static [(&str, &str)]) -> (String, Arc<Mutex<Vec<String>>>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let all = asked.clone();
    std::thread::spawn(move || {
        for mut connection in server.incoming().flatten() {
            let mut question = Vec::new();
            while !question.ends_with(b"\r\n\r\n") {
                let mut one = [0];
                if connection.read(&mut one).unwrap_or(0) == 0 {
                    break;
                }
                question.push(one[0]);
            }
            let question = String::from_utf8_lossy(&question).into_owned();
            let path = question.split(' ').nth(1).unwrap_or_default().to_owned();
            all.lock().unwrap().push(question);
            let answer = answers.iter().find(|(p, _)| *p == path).map_or("HTTP/1.1 404 Not Found\r\n\r\n", |(_, a)| a);
            _ = connection.write_all(answer.as_bytes());
        }
    });
    (address, asked)
}

#[test]
fn goes_where_the_web_leads_but_saves_only_over_https() {
    let (address, asked) = serve(&[
        ("/a", "HTTP/1.1 302 Found\r\nLocation: b/../c?d=1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        ("/c?d=1", "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfine"),
        ("/round", "HTTP/1.1 302 Found\r\nLocation: /round\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        ("/short", "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nfine"),
    ]);
    let (web, stop) = (HttpWeb::new(), Stop::new());
    assert_eq!(format!("{address}/c?d=1"), web.redirect(&format!("{address}/a"), &stop).unwrap());
    assert_eq!(b"fine", &web.bytes(&format!("{address}/a"), &stop).unwrap()[..]);
    for wrong in ["/c?d=1", "/nothing"] {
        assert!(matches!(web.redirect(&format!("{address}{wrong}"), &stop), Err(Error::Web(_))), "{wrong}");
    }
    for wrong in ["/nothing", "/round", "/short"] {
        assert!(matches!(web.bytes(&format!("{address}{wrong}"), &stop), Err(Error::Web(_))), "{wrong}");
    }
    let folder = TemporaryFolder::new();
    let path = folder.path().join("package.zip");
    let saved = web.save(&format!("{address}/c?d=1"), &path, &|_, _| {}, &stop);
    assert!(matches!(saved, Err(Error::Web(m)) if m.contains("HTTPS")) && !path.exists());

    let first = asked.lock().unwrap()[0].to_lowercase();
    let mut headers: Vec<_> = first.lines().skip(1).filter_map(|l| l.split_once(':')).map(|(name, _)| name).collect();
    headers.sort_unstable();
    assert_eq!(["accept-encoding", "host", "user-agent"][..], headers, "nothing else is told");
    assert!(first.contains("user-agent: odddownloader\r\n"));
}

#[test]
fn nothing_leaves_its_folder() {
    let folder = Path::new("target");
    for out in ["../a", "a/../../b", "/a", "", ".", "a/..", "..", "a\0b"] {
        assert_eq!(None, inside(folder, out), "{out}");
    }
    assert_eq!(Some(folder.join("a").join("c")), inside(folder, "a/./b/../c"));
    if cfg!(windows) {
        for out in ["..\\a", "\\a", "C:\\a", "C:a", "a:b", "a/.. /../../b", "\\\\server\\share"] {
            assert_eq!(None, inside(folder, out), "{out}");
        }
    }

    let room = Room::new();
    room.publish_package("2.0.0", zip(&[("deno", b"1"), ("../../evil", b"2")]), None);
    if !cfg!(target_vendor = "apple") {
        assert!(is_tool_error(&room.need(&room.store())));
    }
    assert!(!room.folder.path().join("deno").join("evil").exists());
}

#[test]
fn of_ffmpeg_only_what_is_needed_is_unpacked() {
    let folder = TemporaryFolder::new();
    let package = folder.path().join("a.zip");
    let big = vec![7; 1_000_000];
    let files: [(&str, &[u8]); 6] = [
        ("f/bin/ffmpeg.exe", &big),
        ("f/bin/ffprobe.exe", b"2"),
        ("f/bin/ffplay.exe", b"3"),
        ("f/bin/avcodec.DLL", b"4"),
        ("f/lib/avcodec.dll", b"5"),
        ("f/LICENSE.txt", b"6"),
    ];
    fs::write(&package, zip(&files)).unwrap();
    let target = folder.path().join("to");
    unpack(&package, &target, Tool::Ffmpeg, &Stop::new()).unwrap();
    let mut names: Vec<_> =
        fs::read_dir(&target).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(["LICENSE.txt", "avcodec.DLL", "ffmpeg.exe", "ffprobe.exe"][..], names);
    assert_eq!(big, fs::read(target.join("ffmpeg.exe")).unwrap());

    fs::write(&package, "not a package").unwrap();
    let broken = unpack(&package, &target, Tool::Ffmpeg, &Stop::new());
    assert!(matches!(broken, Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::InvalidData));
}

#[test]
fn reads_and_writes_the_state_of_csharp() {
    let room = Room::new();
    let store = room.store();
    let path = room.folder.path().join("deno").join("state.json");
    room.publish("2.0.0", None);
    room.need(&store).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    let line = if cfg!(windows) { "\r\n" } else { "\n" };
    let start = "{\n  \"current\": \"2.0.0\",\n  \"previous\": null,\n  \"proven\": false,\n  \"bad\": [],\n  \"checkedAt\": \"2";
    assert!(text.starts_with(&start.replace('\n', line)), "{text}");

    // One from an older version, one with nothing in it, and damaged ones.
    fs::write(
        &path,
        "\u{FEFF}{\"current\":\"2.0.0\",\"bad\":null,\"new\":1,\"checkedAt\":\"2026-12-29T10:05:01+01:00\"}",
    )
    .unwrap();
    let state = store.state(Tool::Deno);
    assert_eq!((Some("2.0.0"), 0), (state.current.as_deref(), state.bad.len()));
    assert!(state.checked_at.is_some());
    for empty in ["null", "", "[", "{\"proven\":3}", "{\"checkedAt\":\"yesterday\"}"] {
        fs::write(&path, empty).unwrap();
        assert_eq!(ToolState::default(), store.state(Tool::Deno), "{empty}");
    }
    assert!(store.is_due(Tool::Deno));
}

#[test]
fn whoever_asks_first_supplies_what_is_missing() {
    let room = Room::new();
    let store = room.store();
    let changed = Arc::new(Mutex::new(Vec::new()));
    let all = changed.clone();
    store.on_changed(move |tool| all.lock().unwrap().push(tool));
    store.set_supply(Some(Arc::new(|_, _| Err(Error::Stopped))));
    room.publish("2.0.0", None);
    assert!(matches!(room.need(&store), Err(Error::Stopped)));
    store.set_supply(None);
    room.need(&store).unwrap();
    assert_eq!([Tool::Deno][..], *changed.lock().unwrap());
    assert!(!store.is_due(Tool::Deno) && !store.can_go_back(Tool::Deno));
    assert!(!store.install_if_missing(Tool::Deno, &|_| {}, &room.stop).unwrap());
}
