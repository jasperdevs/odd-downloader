use crate::data::{put_choice, put_job, put_texts, read_job, read_maybe, texts};
use crate::downloader::calls::*;
use crate::settings::*;
use crate::stage::{stage, stage_answer};
use crate::words::{find_links, window_close, window_open};
use odd_base::Moment;
use odd_base::choices::{AudioKind, DownloadChoice, PartChoice};
use odd_base::failures::{FailureKind, Remedy};
use odd_base::job::{Job, JobState};
use odd_border::{Answer, Ask, Call, Kind, Result, Signal, Work};
use odd_queue::{QueueRequest, WindowLine};
use odd_settings::setting_names::SET_IN_WINDOW;
use odd_tools::Stop;
use odd_tools::made_up::TemporaryFolder;
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type Parts = Receiver<Vec<u8>>;

fn call(work: Work, ask: Answer) -> Result<Vec<u8>> {
    let signal = Signal::default();
    work(&mut Ask::new(&ask.into_bytes()), &Call::new(&signal, |_| true)).map(Answer::into_bytes)
}

fn run(work: Work, ask: Answer) -> Vec<u8> {
    call(work, ask).unwrap()
}

/// A call that stays open, on a thread of its own.
fn long(work: Work, ask: Answer) -> (JoinHandle<Result<Vec<u8>>>, Parts) {
    let (tell, parts) = channel();
    let run = move || {
        let signal = Signal::default();
        let call = Call::new(&signal, move |part| tell.send(part.to_owned()).is_ok());
        work(&mut Ask::new(&ask.into_bytes()), &call).map(Answer::into_bytes)
    };
    (std::thread::spawn(run), parts)
}

fn of(number: i64) -> Answer {
    Answer::new().number(number)
}

fn number(block: &[u8]) -> i64 {
    Ask::new(block).number().unwrap()
}

fn next(parts: &Parts) -> Vec<u8> {
    parts.recv_timeout(Duration::from_secs(10)).unwrap()
}

/// A downloader whose web and programs are played, in a folder of its own.
struct Opened {
    folder: TemporaryFolder,
    settings: i64,
    downloader: i64,
}

impl Opened {
    fn new() -> Self {
        let folder = TemporaryFolder::new();
        for tool in ["ytdlp", "ffmpeg", "deno"] {
            let (yt_dlp, exe) = match std::env::consts::OS {
                "windows" => ("yt-dlp", ".exe"),
                "macos" => ("yt-dlp_macos", ""),
                _ => ("yt-dlp_linux", ""),
            };
            let place = folder.path().join("tools").join(tool);
            let file = format!("{}{exe}", if tool == "ytdlp" { yt_dlp } else { tool });
            std::fs::create_dir_all(place.join("1.0")).unwrap();
            std::fs::write(place.join("1.0").join(file), "").unwrap();
            std::fs::write(place.join("state.json"), r#"{"current":"1.0","proven":true}"#).unwrap();
        }
        let settings = number(&run(settings_open, Answer::new().path(folder.path())));
        let downloader = number(&run(open, of(settings).path(folder.path()).yes(true).yes(true)));
        Self { folder, settings, downloader }
    }

    fn me(&self) -> Answer {
        of(self.downloader)
    }

    fn stop(&self) -> i64 {
        number(&run(stop_new, self.me()))
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        run(close, self.me());
        run(forget, self.me());
        run(settings_close, of(self.settings));
    }
}

fn job(id: &str) -> Job {
    Job { id: id.into(), link: format!("https://videos.example/{id}"), ..Job::default() }
}

#[test]
fn a_job_comes_back_whole() {
    let whole = Job {
        list_item: Some(3),
        media_id: "x".into(),
        site: "Example".into(),
        title: "Größe 🙂".into(),
        picture: Some("https://p.example".into()),
        seconds: Some(1.5),
        choice: DownloadChoice {
            audio_only: true,
            max_height: Some(1080),
            audio: AudioKind::Opus,
            audio_rate: Some(96),
            more: vec!["-N".into(), "8".into()],
            part: Some(PartChoice { start: Some(1.0), end: None, chapters: vec!["a".into()] }),
            ..DownloadChoice::default()
        },
        source: Some("C:/a.mp4".into()),
        start_at: Moment::new(638_000_000_000_000_000, -330),
        live: true,
        stopped: true,
        came: Some(0.25),
        height: Some(720),
        note: "note".into(),
        pick: Some(800),
        expected_bytes: Some(1 << 40),
        list_title: "list".into(),
        list_number: Some(1),
        list_count: Some(9),
        folder: "C:/".into(),
        state: JobState::Failed,
        failure: Some(FailureKind::NoSubtitles),
        remedy: Remedy::WaitUntilOver,
        failure_detail: "why".into(),
        files: vec!["a".into(), "b".into()],
        added_at: Moment::now(),
        ended_at: Some(Moment::now()),
        ..job("whole")
    };
    for job in [whole, job("small")] {
        let block = put_job(Answer::new(), &job).into_bytes();
        assert_eq!(job, read_job(&mut Ask::new(&block)).unwrap());
    }
}

/// What the window has after it asked for the news of its list.
fn look(opened: &Opened, seen: &mut i64, all: &mut Vec<Job>) -> usize {
    let block = run(queue_jobs, opened.me().number(*seen));
    let mut ask = Ask::new(&block);
    *seen = ask.number().unwrap();
    if !ask.yes().unwrap() {
        return 0;
    }
    let places = ask.bytes().unwrap().to_owned();
    let mut fresh = ask.list(read_job).unwrap().into_iter();
    let count = fresh.len();
    let places = places.chunks(4).map(|at| i32::from_le_bytes(at.try_into().unwrap()));
    *all = places.map(|at| usize::try_from(at).map_or_else(|_| fresh.next().unwrap(), |at| all[at].clone())).collect();
    count
}

fn put(opened: &Opened, jobs: &[Job]) {
    run(queue_put, opened.me().list(jobs.iter(), put_job));
}

fn paused(id: &str) -> Job {
    Job { state: JobState::Paused, ..job(id) }
}

#[test]
fn only_what_is_new_in_the_list_comes_again() {
    let opened = Opened::new();
    let (mut seen, mut all) = (0, Vec::new());
    put(&opened, &(0..500).map(|n| paused(&n.to_string())).collect::<Vec<_>>());
    assert_eq!(500, look(&opened, &mut seen, &mut all));
    assert_eq!(0, look(&opened, &mut seen, &mut all));

    run(queue_do, opened.me().number(6).text("7"));
    run(queue_do, opened.me().number(8).text("400"));
    assert!(look(&opened, &mut seen, &mut all) <= 1);
    let mut whole = Vec::new();
    look(&opened, &mut 0, &mut whole);
    assert_eq!(whole, all);
    assert_eq!(499, all.len());
    assert!(!all.iter().any(|job| job.id == "7"));
}

#[test]
fn somebody_with_an_old_list_gets_all_of_it() {
    let opened = Opened::new();
    put(&opened, &[paused("a"), paused("b")]);
    let (mut seen, mut all) = (0, Vec::new());
    look(&opened, &mut seen, &mut all);
    assert_eq!(2, look(&opened, &mut 0, &mut Vec::new()));
    assert_eq!(2, look(&opened, &mut seen, &mut all));
}

#[test]
fn news_of_one_kind_come_as_one_and_end_with_the_downloader() {
    let opened = Opened::new();
    for id in ["a", "b", "c"] {
        put(&opened, &[paused(id)]);
    }
    let (thread, parts) = long(listen, opened.me());
    let block = next(&parts);
    let mut ask = Ask::new(&block);
    assert!(ask.number().unwrap() >= 3);
    assert_eq!((0, 0), (ask.number().unwrap(), ask.number().unwrap()));
    assert!(!ask.yes().unwrap());
    run(close, opened.me());
    thread.join().unwrap().unwrap();
}

#[test]
fn a_changed_setting_is_told_and_reaches_the_queue() {
    let opened = Opened::new();
    let (thread, parts) = long(listen, opened.me());
    let block = run(settings_change, of(opened.settings).text(r#"{"atOnce":7}"#));
    let mut ask = Ask::new(&block);
    assert_eq!(1, ask.number().unwrap());
    assert!(ask.text().unwrap().contains(r#""atOnce": 7"#));
    let block = next(&parts);
    let mut ask = Ask::new(&block);
    for _ in 0..3 {
        ask.number().unwrap();
    }
    assert!(ask.yes().unwrap());
    assert!(!ask.yes().unwrap());
    run(close, opened.me());
    thread.join().unwrap().unwrap();
}

#[test]
fn a_look_up_is_played_and_its_offers_are_chosen_from() {
    let opened = Opened::new();
    let (played, asks) = long(stage, opened.me());
    let (looking, _) = long(look_up, opened.me().number(opened.stop()).text("https://videos.example/1").yes(false));
    let says = r#"{"id":"1","title":"One","webpage_url":"https://videos.example/1","extractor_key":"Example","formats":[
        {"format_id":"v","vcodec":"avc1","acodec":"none","height":1080,"ext":"mp4","filesize":5000000},
        {"format_id":"a","vcodec":"none","acodec":"mp4a","ext":"m4a","filesize":1000000}]}"#;
    let block = loop {
        // It may first ask for something else, like the version.
        let block = next(&asks);
        let mut ask = Ask::new(&block);
        let (number, kind) = (ask.number().unwrap(), ask.number().unwrap());
        assert_eq!(4, kind);
        ask.path().unwrap();
        let is_it = texts(&mut ask).unwrap().iter().any(|word| word.contains("videos.example"));
        let lines: &[&str] = if is_it { &[says] } else { &[] };
        let answer = put_texts(put_texts(opened.me().number(number).number(2).number(0), lines), &[""; 0]);
        run(stage_answer, answer.bytes(&[]));
        if is_it {
            break looking.join().unwrap().unwrap();
        }
    };
    let mut ask = Ask::new(&block);
    assert_eq!(0, ask.number().unwrap());
    assert_eq!(("1", "One"), (ask.text().unwrap(), ask.text().unwrap()));
    // The number of it is the last thing.
    let info = i64::from_le_bytes(block[block.len() - 8..].try_into().unwrap());
    assert_eq!(1, Ask::new(&run(info_offers, of(info))).count().unwrap());
    let small = DownloadChoice { max_height: Some(1080), ..DownloadChoice::default() };
    assert_eq!(0, number(&run(info_expected, put_choice(of(info), &small))));
    run(info_forget, of(info));
    assert!(call(info_offers, of(info)).is_err());
    run(close, opened.me());
    played.join().unwrap().unwrap();
}

#[test]
fn stopping_a_look_up_reaches_what_plays_it() {
    let opened = Opened::new();
    let (_played, asks) = long(stage, opened.me());
    let stopper = opened.stop();
    let (looking, _) = long(look_up, opened.me().number(stopper).text("https://videos.example/1").yes(false));
    let number = number(&next(&asks));
    run(stop, of(stopper));
    let block = next(&asks);
    let mut ask = Ask::new(&block);
    assert_eq!((number, 0), (ask.number().unwrap(), ask.number().unwrap()));
    run(stage_answer, opened.me().number(number).number(3).number(0).text(""));
    assert_eq!(Kind::Canceled, looking.join().unwrap().unwrap_err().kind);
}

#[test]
fn closing_ends_what_still_waits() {
    let opened = Opened::new();
    let (played, asks) = long(stage, opened.me());
    let (heard, _) = long(listen, opened.me());
    let (looking, _) = long(look_up, opened.me().number(opened.stop()).text("https://videos.example/1").yes(false));
    next(&asks);
    let start = Instant::now();
    run(close, opened.me());
    assert!(looking.join().unwrap().is_err());
    played.join().unwrap().unwrap();
    heard.join().unwrap().unwrap();
    assert!(start.elapsed() < Duration::from_secs(5));
    // What comes late does no harm.
    put_late(&opened);
}

fn put_late(opened: &Opened) {
    run(queue_do, opened.me().number(0).text(""));
    run(queue_jobs, opened.me().number(0));
    run(helpers_now, opened.me());
}

#[test]
fn the_command_line_is_answered_while_the_window_is_open() {
    let opened = Opened::new();
    let folder = || Answer::new().path(opened.folder.path());
    let block = run(window_open, folder());
    let mut ask = Ask::new(&block);
    let line = WindowLine::new(opened.folder.path());
    assert_eq!(line.name(), ask.text().unwrap());
    let window = read_maybe(&mut ask, Ask::number).unwrap().unwrap();
    // A second one is told that there is one.
    let block = run(window_open, folder());
    let mut ask = Ask::new(&block);
    ask.text().unwrap();
    assert!(!ask.yes().unwrap());

    run(answer_commands, opened.me());
    let (thread, parts) = long(listen, opened.me());
    let what = QueueRequest {
        what: SET_IN_WINDOW.to_owned(),
        names: vec!["at-once".to_owned(), "9".to_owned()],
        ..QueueRequest::default()
    };
    let answer = line.ask(&what, &Stop::new()).unwrap().unwrap();
    assert!(answer.problem.is_none(), "{:?}", answer.problem);
    let block = run(settings_now, of(opened.settings));
    let mut ask = Ask::new(&block);
    ask.number().unwrap();
    assert!(ask.text().unwrap().contains(r#""atOnce": 9"#));
    let told = |block: Vec<u8>| {
        let mut ask = Ask::new(&block);
        for _ in 0..3 {
            ask.number().unwrap();
        }
        ask.yes().unwrap();
        ask.yes().unwrap()
    };
    assert!(told(next(&parts)) || told(next(&parts)));
    run(close, opened.me());
    thread.join().unwrap().unwrap();
    run(window_close, of(window));
    assert!(!line.is_open());
}

#[test]
fn links_are_found() {
    let block = run(find_links, Answer::new().text("see https://a.example/1 and https://b.example/2"));
    assert_eq!(2, texts(&mut Ask::new(&block)).unwrap().len());
}
