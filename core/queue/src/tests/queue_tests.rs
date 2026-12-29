use super::stage::*;
use crate::answers::{Answers, LONGEST};
use crate::queue_control::{self, CLEAR, CLEAR_FAILED, SHOW};
use crate::{Following, OpenLink, OpenLinks, QueueRequest};
use odd_base::choices::{AudioKind, DownloadChoice, PartChoice};
use odd_base::failures::{Failure, FailureKind, Remedy};
use odd_base::job::{EngineOptions, Job, JobState, make_key};
use odd_base::media_info::{LiveState, MediaEntry, MediaInfo};
use odd_base::{Moment, name_pattern};
use odd_tools::made_up::{FakeRunner, QuickClock};
use odd_tools::{Clock, Error, RunResult, Runner, Stop, Tool};
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

fn count() -> (Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let one = Arc::new(AtomicUsize::new(0));
    (one.clone(), one)
}

fn gate() -> (Mutex<Sender<()>>, std::sync::mpsc::Receiver<()>) {
    let (open, gate) = channel();
    (Mutex::new(open), gate)
}

fn open(gate: &Mutex<Sender<()>>) {
    _ = gate.lock().unwrap().send(());
}

fn in_hours(hours: u64) -> Moment {
    Moment::now().plus(Duration::from_secs(hours * 3600))
}

fn all_files(folder: &Path) -> Vec<String> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            all.extend(all_files(&entry.path()));
        } else {
            all.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    all
}

#[test]
fn downloads_remembers_and_cleans_up() {
    let stage = Stage::new();
    let queue = stage.queue(quick());
    let job = queue.make_job(&video(1), &DownloadChoice::default(), Some(100));
    assert_eq!(None, queue.already_there(&job.key()));
    let ended = until_ended(&queue, 1, || queue.add([job.clone()]));
    assert_eq!(JobState::Done, ended[0].state);
    assert_eq!([stage.out_file("Film 1.mp4")][..], ended[0].files);
    assert_eq!(0, fs::read_dir(stage.data().join("work")).unwrap().count());
    queue.close();

    let later = stage.queue(nobody());
    assert_eq!(Some(ended[0].files[0].clone()), later.already_there(&job.key()));
    assert_eq!([JobState::Done][..], later.jobs().iter().map(|j| j.state).collect::<Vec<_>>());
    fs::remove_file(&ended[0].files[0]).unwrap();
    assert_eq!(None, later.already_there(&job.key()));
}

/// What the site said is used for the download, once more asked when it is no good, and never with a sign-in.
#[test]
fn a_download_does_not_ask_the_site_again() {
    const JSON: &str = r#"{"id":"v1","title":"Film","extractor_key":"Test","webpage_url":"https://a.example/1","formats":[{"format_id":"1","ext":"mp4","height":720,"vcodec":"avc1","acodec":"mp4a","url":"https://b.example/?until=soon"}]}"#;
    for (is_good, browser, expected) in
        [(true, None, "answer"), (false, None, "answer link"), (true, Some("firefox"), "link")]
    {
        let stage = Stage::new();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let told = asked.clone();
        let runner = runner(move |_, args, say, _| {
            if has(args, "--dump-single-json") {
                return Ok(FakeRunner::good(&[JSON]));
            }
            let is_answer = args[args.len() - 2] == "--load-info-json";
            told.lock().unwrap().push(if is_answer { "answer" } else { "link" });
            if is_answer {
                assert_eq!(JSON, fs::read_to_string(args.last().unwrap()).unwrap());
            }
            assert_eq!(!is_answer, has(args, "https://a.example/1"));
            Ok(if is_answer && !is_good {
                FakeRunner::bad(&["ERROR: unable to download video data: HTTP Error 403: Forbidden"])
            } else {
                deliver(args, say)
            })
        });
        let fetcher = stage.fetcher(&runner);
        let options = EngineOptions { sign_in_browser: browser.map(str::to_owned), ..stage.options() };
        let queue = stage.queue_of(fetcher.clone(), options.clone());
        let info = fetcher.look_up("https://a.example/1", false, &options, &Stop::new()).unwrap();
        let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&info, &DownloadChoice::default(), None)]));
        assert_eq!((JobState::Done, expected), (ended[0].state, &*asked.lock().unwrap().join(" ")));
        assert!(!all_files(&stage.data()).contains(&"answer.json".to_owned()));
    }
}

struct SetClock(Mutex<SystemTime>);

impl Clock for SetClock {
    fn now(&self) -> SystemTime {
        *self.0.lock().unwrap()
    }
}

#[test]
fn answers_are_forgotten_soon() {
    let clock = Arc::new(SetClock(Mutex::new(SystemTime::now())));
    let answers = Answers::new(clock.clone());
    let find = |link| answers.find(link).map(|json| json.to_string());
    answers.keep("a", "1");
    answers.keep("a", "2");
    assert_eq!(Some("2".to_owned()), find("a"));
    answers.keep("b", &"x".repeat(7_999_999));
    assert_eq!((Some("2".to_owned()), 7_999_999), (find("a"), find("b").unwrap().len()));
    answers.keep("c", "3");
    assert_eq!(None, find("a"));
    answers.forget("b");
    assert_eq!(None, find("b"));
    *clock.0.lock().unwrap() += LONGEST + Duration::from_secs(1);
    assert_eq!(None, find("c"));
}

#[test]
fn goes_on_as_long_as_every_try_comes_further() {
    let stage = Stage::new();
    let (calls, seen) = count();
    let queue = stage.queue(runner(move |_, args, tell, _| {
        let call = calls.fetch_add(1, SeqCst) + 1;
        if call == 9 {
            return Ok(deliver(args, tell));
        }
        say(tell, &format!("ODD-LOAD\tdownloading\t{}\t9000000\tNA\t10\t5\tNA\tNA", call * 1_000_000));
        Ok(FakeRunner::bad(&[
            "ERROR: [download] Got error: 300000 bytes read, 1458069 more expected. Giving up after 10 retries",
        ]))
    }));
    let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &DownloadChoice::default(), None)]));
    assert_eq!((JobState::Done, 9), (ended[0].state, seen.load(SeqCst)));

    let (calls, seen) = count();
    let stuck = stage.queue(runner(move |_, _, _, _| {
        calls.fetch_add(1, SeqCst);
        Ok(FakeRunner::bad(&[
            "ERROR: [download] Got error: 0 bytes read, 1458069 more expected. Giving up after 10 retries",
        ]))
    }));
    let ended = until_ended(&stuck, 1, || stuck.add([stuck.make_job(&video(2), &DownloadChoice::default(), None)]));
    assert_eq!((JobState::Failed, 4), (ended[0].state, seen.load(SeqCst)));
}

#[test]
fn runs_only_as_many_as_allowed() {
    let stage = Stage::new();
    let (active, most) = (AtomicUsize::new(0), Arc::new(AtomicUsize::new(0)));
    let seen = most.clone();
    let queue = stage.queue_with(
        runner(move |_, args, say, stop| {
            most.fetch_max(active.fetch_add(1, SeqCst) + 1, SeqCst);
            // The first ones wait for each other, so that a slow machine sees all three.
            until(|| most.load(SeqCst) >= 3);
            stop.wait(Duration::from_millis(20));
            active.fetch_sub(1, SeqCst);
            Ok(deliver(args, say))
        }),
        3,
    );
    let jobs: Vec<_> = (1..=12).map(|i| queue.make_job(&video(i), &DownloadChoice::default(), None)).collect();
    let ended = until_ended(&queue, 12, || queue.add(jobs));
    assert!(ended.iter().all(|job| job.state == JobState::Done));
    assert_eq!(3, seen.load(SeqCst));
    assert_eq!(12, fs::read_dir(stage.out()).unwrap().count());
}

#[test]
fn pauses_keeps_the_half_file_and_goes_on() {
    let stage = Stage::new();
    let second = Arc::new(AtomicBool::new(false));
    let is_second = second.clone();
    let (begun, gate) = gate();
    let queue = stage.queue(runner(move |_, args, tell, stop| {
        let part = work(args).join("x.part");
        if is_second.load(SeqCst) {
            assert!(part.exists());
            return Ok(deliver(args, tell));
        }
        fs::write(part, "half").unwrap();
        say(tell, "ODD-LOAD\tdownloading\t50\t100\tNA\t10\t5\tNA\tNA");
        open(&begun);
        for_ever(stop)
    }));
    let job = queue.make_job(&video(1), &DownloadChoice::default(), None);
    queue.add([job.clone()]);
    take(&gate, 1);
    queue.pause(&job.id);
    until(|| queue.jobs()[0].state == JobState::Paused);
    // How far it was can still be seen.
    let share = queue.progress(&job.id).and_then(|progress| progress.share).unwrap_or(0.0);
    assert!((0.1..=0.9).contains(&share));
    second.store(true, SeqCst);
    assert_eq!(JobState::Done, until_ended(&queue, 1, || queue.resume(&job.id))[0].state);
}

#[test]
fn paused_and_set_going_at_once_runs_only_once() {
    let stage = Stage::new();
    let (active, most, calls) = (AtomicUsize::new(0), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (seen_most, seen_calls) = (most.clone(), calls.clone());
    let (begun, gate) = gate();
    let slow = Stop::new();
    let goes_on = slow.clone();
    let queue = stage.queue(runner(move |_, args, say, stop| {
        most.fetch_max(active.fetch_add(1, SeqCst) + 1, SeqCst);
        let result = if calls.fetch_add(1, SeqCst) > 0 {
            Ok(deliver(args, say))
        } else {
            open(&begun);
            _ = for_ever(stop);
            // A program that takes its time to end.
            goes_on.wait(Duration::from_secs(20));
            Err(Error::Stopped)
        };
        active.fetch_sub(1, SeqCst);
        result
    }));
    let job = queue.make_job(&video(1), &DownloadChoice::default(), None);
    queue.add([job.clone()]);
    take(&gate, 1);
    let ended = until_ended(&queue, 1, || {
        queue.pause(&job.id);
        queue.resume(&job.id);
        slow.stop();
    });
    assert_eq!(JobState::Done, ended[0].state);
    assert_eq!((1, 2), (seen_most.load(SeqCst), seen_calls.load(SeqCst)));
}

#[test]
fn forgets_what_was_downloaded_and_keeps_the_file() {
    let stage = Stage::new();
    let queue = stage.queue(quick());
    let job = queue.make_job(&video(1), &DownloadChoice::default(), None);
    until_ended(&queue, 1, || queue.add([job.clone()]));
    let file = queue.already_there(&job.key()).unwrap();
    queue.forget_done();
    assert_eq!(None, queue.already_there(&job.key()));
    assert!(Path::new(&file).exists());
    assert!(!fs::read_to_string(stage.data().join("queue.json")).unwrap().contains("done\":[{"));
}

#[test]
fn the_name_of_a_file_is_not_enough_to_know_it() {
    let choice = DownloadChoice::default();
    let key = |site: &str, id: &str, link: &str| make_key(site, id, link, None, &choice);
    assert_ne!(
        key("", "master", "https://a.example/1/master.m3u8"),
        key("", "master", "https://a.example/2/master.m3u8")
    );
    assert_eq!(key("Vimeo", "1", "https://vimeo.com/1"), key("Vimeo", "1", "https://player.vimeo.com/1"));
}

#[test]
fn goes_on_after_a_restart() {
    let stage = Stage::new();
    let (begun, gate) = gate();
    let first = stage.queue(runner(move |_, _, _, stop| {
        open(&begun);
        for_ever(stop)
    }));
    let part = Some(PartChoice { start: Some(3.0), ..PartChoice::default() });
    let choice = DownloadChoice { audio_only: true, part, ..DownloadChoice::default() };
    first.add([first.make_job(&video(1), &choice, None)]);
    take(&gate, 1);
    first.close();

    let next = stage.queue(runner(|_, args, say, _| {
        assert!(has(args, "--extract-audio"));
        Ok(deliver(args, say))
    }));
    assert_eq!([JobState::Waiting][..], next.jobs().iter().map(|j| j.state).collect::<Vec<_>>());
    assert_eq!(JobState::Done, until_ended(&next, 1, || next.pump())[0].state);
}

#[test]
fn removing_a_running_one_stops_it_and_leaves_nothing() {
    let stage = Stage::new();
    let (begun, gate) = gate();
    let queue = stage.queue(runner(move |_, args, _, stop| {
        fs::write(work(args).join("x.part"), "").unwrap();
        open(&begun);
        for_ever(stop)
    }));
    let job = queue.make_job(&video(1), &DownloadChoice::default(), None);
    queue.add([job.clone()]);
    take(&gate, 1);
    queue.remove(&job.id);
    until(|| !stage.work(&job).exists());
    assert!(queue.jobs().is_empty());
}

#[test]
fn tries_again_without_a_network_but_not_forever_and_not_when_private() {
    let stage = Stage::new();
    let (calls, seen) = count();
    let queue = stage.queue_with(
        runner(move |_, args, _, _| {
            calls.fetch_add(1, SeqCst);
            Ok(FakeRunner::bad(&[if args.last().unwrap().ends_with('1') {
                "ERROR: [x] a: Unable to download webpage: getaddrinfo failed"
            } else {
                "ERROR: [x] a: Private video"
            }]))
        }),
        1,
    );
    let make = |number| queue.make_job(&video(number), &DownloadChoice::default(), None);
    let ended = until_ended(&queue, 2, || queue.add([make(1), make(2)]));
    let why: Vec<_> = ended.iter().map(|job| job.failure.unwrap()).collect();
    assert_eq!([FailureKind::NoNetwork, FailureKind::Private][..], why);
    assert_eq!(4 + 1, seen.load(SeqCst));
}

#[test]
fn a_new_yt_dlp_that_fails_is_replaced_by_the_one_before() {
    let stage = Stage::new();
    let runner = runner(|program, args, say, _| {
        Ok(if program.to_string_lossy().contains("2026.12.12") {
            FakeRunner::bad(&["ERROR: [x] a: Unable to extract title"])
        } else {
            deliver(args, say)
        })
    });
    let tools = stage.tools_with(&runner, false, Some("2026.11.01"));
    let queue = stage.queue_of(stage.fetcher_of(&runner, tools.clone()), stage.options());
    let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &DownloadChoice::default(), None)]));
    assert_eq!(JobState::Done, ended[0].state, "{:?} {}", ended[0].failure, ended[0].failure_detail);
    let state = tools.state(Tool::YtDlp);
    assert_eq!(Some("2026.11.01"), state.current.as_deref());
    assert!(state.bad.contains(&"2026.12.12".to_owned()));
}

#[test]
fn a_run_that_ends_well_without_a_file_is_a_live_stream() {
    let stage = Stage::new();
    let queue = stage.queue(runner(|_, _, _, _| Ok(FakeRunner::good(&[]))));
    let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &DownloadChoice::default(), None)]));
    assert_eq!(Some(FailureKind::LiveNow), ended[0].failure);
}

#[test]
fn no_space_is_said_before_it_starts() {
    let stage = Stage::new();
    let queue = stage.queue(nobody());
    let job = queue.make_job(&video(1), &DownloadChoice::default(), Some(i64::MAX / 4));
    assert_eq!(Some(FailureKind::DiskFull), until_ended(&queue, 1, || queue.add([job]))[0].failure);
}

#[test]
fn a_list_gets_its_folder_and_numbers() {
    let stage = Stage::new();
    let queue = stage.queue(quick());
    let entry = |i: i32| MediaEntry {
        number: i,
        id: format!("e{i}"),
        title: "Film".into(),
        link: if i == 3 { String::new() } else { format!("https://a.example/{i}") },
        list_item: (i == 3).then_some(3),
        ..MediaEntry::default()
    };
    let list = MediaInfo {
        is_list: true,
        title: "My: list".into(),
        list_title: "My: list".into(),
        link: "https://a.example/list".into(),
        site: "Test".into(),
        entries: (1..=12).map(entry).collect(),
        ..MediaInfo::default()
    };
    let jobs = queue.make_jobs(&list, &list.entries[1..3], &DownloadChoice::default());
    assert_eq!("https://a.example/list", jobs[1].link);
    let ended = until_ended(&queue, 2, || queue.add(jobs));
    let mut files: Vec<_> = ended.into_iter().flat_map(|job| job.files).collect();
    files.sort();
    let folder = stage.out().join("My - list");
    assert_eq!([folder.join("02 Film.mp4"), folder.join("03 Film.mp4")].map(|p| p.display().to_string())[..], files);
}

#[test]
fn a_file_of_an_older_version_gets_the_defaults() {
    let stage = Stage::new();
    fs::create_dir_all(stage.data()).unwrap();
    let old = r#"{"jobs":[{"id":"1","link":"https://a.example/","folder":"x","choice":{"part":{"start":2}}}],"new":1}"#;
    fs::write(stage.data().join("queue.json"), old).unwrap();
    let jobs = stage.queue(nobody()).jobs();
    assert_eq!(1, jobs.len());
    assert_eq!(Some(2.0), jobs[0].choice.part.as_ref().unwrap().start);
    assert_eq!("https://a.example/#|video-plain|2-", jobs[0].key());
}

#[test]
fn a_broken_queue_file_is_kept_aside() {
    let stage = Stage::new();
    fs::create_dir_all(stage.data()).unwrap();
    fs::write(stage.data().join("queue.json"), "{ \"jobs\": [ {").unwrap();
    assert!(stage.queue(nobody()).jobs().is_empty());
    assert!(stage.data().join("queue.json.broken").exists());
}

/// A list as yt-dlp prints it.
fn a_list(ids: &[&str]) -> RunResult {
    let entry = |id: &&str| json!({ "_type": "url", "id": id, "title": format!("Film {id}"), "url": format!("https://a.example/{id}"), "ie_key": "Test" });
    let list = json!({
        "_type": "playlist", "id": "L", "title": "My list", "webpage_url": "https://a.example/list",
        "extractor_key": "Test", "entries": ids.iter().map(entry).collect::<Vec<_>>(),
    });
    FakeRunner::good(&[&list.to_string()])
}

#[test]
fn a_followed_list_brings_only_what_is_new() {
    let stage = Stage::new();
    let there = Arc::new(Mutex::new(Some(vec!["a", "b"])));
    let now = there.clone();
    let runner = runner(move |_, args, say, _| {
        Ok(match &*now.lock().unwrap() {
            None => FakeRunner::bad(&[
                "ERROR: Unable to download webpage: <urlopen error [Errno 11001] getaddrinfo failed>",
            ]),
            Some(_) if has(args, "--paths") => deliver(args, say),
            Some(ids) => a_list(ids),
        })
    });
    let fetcher = stage.fetcher(&runner);
    let queue = stage.queue(runner);
    let following = Following::with_clock(&stage.data(), Arc::new(QuickClock));
    let stop = Stop::new();
    let list = fetcher.look_up("https://a.example/list", true, &queue.options(), &stop).unwrap();
    let out = stage.out_file("");
    let choice = DownloadChoice { audio_only: true, ..DownloadChoice::default() };
    following.add(&list, &choice, &out);
    let look = |all| following.look(&fetcher, &queue, all, &stop).unwrap();
    assert!(look(true).is_empty());
    *there.lock().unwrap() = Some(vec!["c", "a", "b"]);
    // Its time has not come.
    assert!(look(false).is_empty());
    *there.lock().unwrap() = None;
    assert!(look(true).is_empty());
    assert_eq!(Some(FailureKind::NoNetwork), following.all()[0].problem);
    *there.lock().unwrap() = Some(vec!["c", "a", "b"]);
    let jobs = look(true);
    assert_eq!(1, jobs.len());
    assert_eq!(("https://a.example/c", &*out, true), (&*jobs[0].link, &*jobs[0].folder, jobs[0].choice.audio_only));
    // Another program that reads the same file knows it too.
    let other = Following::with_clock(&stage.data(), Arc::new(QuickClock));
    assert!(other.look(&fetcher, &queue, true, &stop).unwrap().is_empty());
    assert_eq!(None, other.all()[0].problem);
    other.remove(&other.all()[0].id);
    assert!(following.all().is_empty());
}

/// What is noted as seen never comes again. So it has to be handed over, however the look ends.
#[test]
fn a_look_that_is_stopped_loses_nothing_new() {
    let stage = Stage::new();
    let stop = Stop::new();
    let (new, stopping) = (Arc::new(AtomicBool::new(false)), stop.clone());
    let is_new = new.clone();
    let runner = runner(move |_, args, _, _| {
        let is_new = is_new.load(SeqCst);
        if args.last().unwrap().ends_with("second") && is_new {
            stopping.stop();
            return Err(Error::Stopped);
        }
        Ok(a_list(if is_new { &["a", "b"] } else { &["a"] }))
    });
    let (fetcher, queue) = (stage.fetcher(&runner), stage.queue(runner));
    let following = Following::with_clock(&stage.data(), Arc::new(QuickClock));
    for link in ["https://a.example/first", "https://a.example/second"] {
        let list = fetcher.look_up(link, true, &queue.options(), &Stop::new()).unwrap();
        following.add(&MediaInfo { link: link.into(), ..list }, &DownloadChoice::default(), "x");
    }
    new.store(true, SeqCst);
    let jobs = following.look(&fetcher, &queue, true, &stop).unwrap();
    assert_eq!(["https://a.example/b"][..], jobs.iter().map(|job| &*job.link).collect::<Vec<_>>());
    assert!(matches!(following.look(&fetcher, &queue, true, &stop), Err(crate::FetchError::Stopped)));

    // One that was not taken is not seen.
    let again = Following::with_clock(&stage.data(), Arc::new(QuickClock));
    let before = again.all();
    assert_eq!((2, 1), (before[0].seen.len(), before[1].seen.len()));
}

fn seeing_probes(
    answer: impl Fn(&Path, &[String], Say, &Stop) -> Result<RunResult, Error> + Send + Sync + 'static,
) -> Arc<dyn Runner> {
    let mut runner = FakeRunner::new(answer);
    runner.sees_probes = true;
    Arc::new(runner)
}

fn is_program(program: &Path, name: &str) -> bool {
    program.file_name().unwrap().to_string_lossy().starts_with(name)
}

#[test]
fn a_site_that_says_little_is_not_guessed_at() {
    const SMALL: &str = r#"{"streams":[{"codec_type":"video","codec_name":"h264","width":854,"height":480}]}"#;
    let stage = Stage::new();
    let queue = stage.queue(seeing_probes(|program, args, say, _| {
        Ok(if is_program(program, "ffprobe") { FakeRunner::good(&[SMALL]) } else { deliver(args, say) })
    }));
    queue.set_options(EngineOptions { names: "{date} {title}".into(), ..stage.options() });
    let choice = DownloadChoice { max_height: Some(720), ..DownloadChoice::default() };
    let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &choice, None)]));
    assert_eq!((JobState::Done, Some(480)), (ended[0].state, ended[0].height));
    assert!(ended[0].note.contains("no date"));
    assert_eq!([stage.out_file("Film 1.mp4")][..], ended[0].files);
}

#[test]
fn links_that_were_not_looked_at_yet_are_kept() {
    let stage = Stage::new();
    let links = OpenLinks::new(&stage.data());
    assert!(links.load().is_empty());
    links.save(&[]);
    assert!(!stage.data().join("links.json").exists());
    let flac = DownloadChoice { audio_only: true, audio: AudioKind::Flac, ..DownloadChoice::default() };
    let gone = Failure { kind: FailureKind::Removed, remedy: Remedy::None, detail: "gone".into() };
    let all = [
        OpenLink { link: "https://a.example/1".into(), choice: Some(flac), ..OpenLink::default() },
        OpenLink { link: "https://a.example/2".into(), problem: Some(gone), ..OpenLink::default() },
    ];
    links.save(&all);
    assert_eq!(all[..], OpenLinks::new(&stage.data()).load());
    fs::write(stage.data().join("links.json"), "{ half").unwrap();
    assert!(OpenLinks::new(&stage.data()).load().is_empty());
}

#[test]
fn all_that_wait_can_start_now() {
    let stage = Stage::new();
    let queue = stage.queue(quick());
    let later = |number| Job {
        start_at: Some(in_hours(3)),
        ..queue.make_job(&video(number), &DownloadChoice::default(), None)
    };
    queue.add([later(1), later(2)]);
    assert!(queue.jobs().iter().all(|job| queue.is_later(job)));
    assert_eq!(2, until_ended(&queue, 2, || queue.start_all_now()).len());
}

#[test]
fn what_starts_later_waits_and_can_start_now() {
    let stage = Stage::new();
    let queue = stage.queue(quick());
    let make = |number| queue.make_job(&video(number), &DownloadChoice::default(), None);
    let later = Job { start_at: Some(in_hours(3)), ..make(1) };
    let soon = Job { start_at: Some(Moment::now().plus(Duration::from_secs(1))), ..make(2) };
    let ended = until_ended(&queue, 2, || queue.add([later.clone(), soon, make(3)]));
    assert!(ended.iter().all(|job| job.link != later.link));
    let waiting: Vec<_> = queue.jobs().into_iter().filter(|job| job.state == JobState::Waiting).collect();
    assert_eq!(1, waiting.len());
    let rows = queue_control::answer(&queue, QueueRequest::new(SHOW, [""; 0])).rows;
    assert_eq!(later.start_at, rows.iter().find(|row| row.id == waiting[0].id).unwrap().starts_at);
    until_ended(&queue, 1, || queue.move_to_front(&waiting[0].id));
    assert!(queue.jobs().iter().all(|job| job.state == JobState::Done));
}

#[test]
fn clearing_leaves_what_did_not_work() {
    let stage = Stage::new();
    let queue = stage.queue(runner(|_, args, say, _| {
        Ok(if has(args, "https://a.example/1") {
            FakeRunner::bad(&["ERROR: [Test] v1: Video unavailable"])
        } else {
            deliver(args, say)
        })
    }));
    let make = |number| queue.make_job(&video(number), &DownloadChoice::default(), None);
    until_ended(&queue, 2, || queue.add([make(1), make(2)]));
    let rows = |what| queue_control::answer(&queue, QueueRequest::new(what, [""; 0])).rows.len();
    assert_eq!(1, rows(CLEAR));
    assert_eq!([JobState::Failed][..], queue.jobs().iter().map(|job| job.state).collect::<Vec<_>>());
    assert_eq!(1, rows(CLEAR_FAILED));
    assert!(queue.jobs().is_empty());
}

/// yt-dlp and FFmpeg for a stream that never ends. FFmpeg gives back what it gets, with its kind in front.
fn stream(asked: Arc<AtomicUsize>, breaks: bool) -> Arc<dyn Runner> {
    seeing_probes(move |program, args, _, stop| {
        let last = Path::new(args.last().unwrap());
        if is_program(program, "ffprobe") {
            const STREAM: &str = r#"{"streams":[{"codec_type":"video","codec_name":"h264","width":1280,"height":720},{"codec_type":"audio","codec_name":"aac"}]}"#;
            let is_stream = fs::read_to_string(last).unwrap().starts_with("stream");
            return Ok(if is_stream { FakeRunner::good(&[STREAM]) } else { FakeRunner::bad(&["Invalid data"]) });
        }
        if is_program(program, "ffmpeg") {
            let kind = last.extension().unwrap().display();
            let from = fs::read_to_string(after(args, "-i")).unwrap();
            fs::write(last, format!(".{kind} of {from}")).unwrap();
            return Ok(FakeRunner::good(&[]));
        }
        assert!(!has(args, "!is_live"));
        fs::write(work(args).join("00001-0-x.mp4.part"), "stream").unwrap();
        asked.fetch_add(1, SeqCst);
        if breaks {
            return Ok(FakeRunner::bad(&["ERROR: unable to download video data: HTTP Error 404: Not Found"]));
        }
        for_ever(stop)
    })
}

fn live() -> MediaInfo {
    MediaInfo { live: LiveState::LiveNow, ..video(1) }
}

#[test]
fn a_recording_that_is_ended_is_kept() {
    for (audio_only, kind) in [(false, ".mp4"), (true, ".mp3")] {
        let stage = Stage::new();
        let (asked, seen) = count();
        let queue = stage.queue_with(stream(asked, false), 1);
        let job = queue.make_job(&live(), &DownloadChoice { audio_only, ..DownloadChoice::default() }, None);
        let ended = until_ended(&queue, 1, || {
            queue.add([job.clone()]);
            until(|| seen.load(SeqCst) == 1);
            // It shows how much there is, also when FFmpeg says nothing.
            until(|| queue.progress(&job.id).is_some_and(|p| p.bytes == 6 && p.recorded.is_some()));
            // Others can be paused, and what is live can't.
            assert_eq!(None, queue.can_pause_all());
            queue.pause_all();
            assert_eq!(JobState::Running, queue.jobs()[0].state);
            queue.pause(&job.id);
        });
        assert_eq!(1, seen.load(SeqCst));
        let file = stage.out_file(&format!("Film 1{kind}"));
        assert_eq!([file.clone()][..], ended[0].files);
        assert_eq!(format!("{kind} of stream"), fs::read_to_string(file).unwrap());
        assert!(!stage.work(&job).exists());
        // An hour later it is another one.
        assert_eq!(None, queue.already_there(&job.key()));
    }
}

#[test]
fn a_recording_survives_the_end_of_the_app() {
    let stage = Stage::new();
    let (asked, seen) = count();
    let queue = stage.queue(stream(asked.clone(), false));
    queue.add([queue.make_job(&live(), &DownloadChoice::default(), None)]);
    until(|| seen.load(SeqCst) == 1);
    queue.close();
    drop(queue);
    let next = stage.queue(stream(asked, false));
    let ended = until_ended(&next, 1, || next.pump());
    assert_eq!((JobState::Done, 1), (ended[0].state, seen.load(SeqCst)));
    assert_eq!(".mp4 of stream", fs::read_to_string(&ended[0].files[0]).unwrap());
}

#[test]
fn a_stream_that_breaks_off_is_kept() {
    let stage = Stage::new();
    let (asked, seen) = count();
    let queue = stage.queue(stream(asked, true));
    let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&live(), &DownloadChoice::default(), None)]));
    assert_eq!((JobState::Done, 1, Some(720)), (ended[0].state, seen.load(SeqCst), ended[0].height));
}

#[test]
fn a_paused_one_knows_how_far_it_came_after_a_restart() {
    let stage = Stage::new();
    let (begun, came) = gate();
    let queue = stage.queue(runner(move |_, _, tell, stop| {
        say(tell, "ODD-LOAD\tdownloading\t30\t100\tNA\t10\t5\tNA\tNA");
        open(&begun);
        for_ever(stop)
    }));
    let job = queue.make_job(&video(1), &DownloadChoice::default(), Some(100));
    queue.add([job.clone()]);
    take(&came, 1);
    queue.pause(&job.id);
    queue.close();
    drop(queue);
    assert_eq!(Some(0.3), stage.queue(nobody()).jobs()[0].came);
}

#[test]
fn only_those_that_are_seen_are_cleared() {
    let stage = Stage::new();
    let queue = stage.queue(quick());
    let make = |number| queue.make_job(&video(number), &DownloadChoice::default(), None);
    let ended = until_ended(&queue, 2, || queue.add([make(1), make(2)]));
    queue.clear_ended(false, Some(&HashSet::from([ended[0].id.clone()])));
    assert_eq!([&*ended[1].id][..], queue.jobs().iter().map(|job| &*job.id).collect::<Vec<_>>());
}

#[test]
fn only_the_subtitles() {
    let stage = Stage::new();
    let there = Arc::new(AtomicBool::new(true));
    let are_there = there.clone();
    let queue = stage.queue(runner(move |_, args, tell, _| {
        assert!(has(args, "--skip-download"));
        assert!(!has(args, "--format"));
        say(tell, "ODD-FILE\t\"subtitles\"\t\"Film 1\"\tNA\tNA\tNA\t\"x\"\tNA\tNA\tNA\tNA\tNA\tNA");
        if are_there.load(SeqCst) {
            for code in ["en", "de"] {
                fs::write(work(args).join(format!("00001-0-x.{code}.srt")), "1").unwrap();
            }
        }
        Ok(FakeRunner::good(&[]))
    }));
    let choice = DownloadChoice { only_subtitles: true, ..DownloadChoice::default() };
    let job = queue.make_job(&video(1), &choice, None);
    assert_ne!(queue.make_job(&video(1), &DownloadChoice::default(), None).key(), job.key());
    let ended = until_ended(&queue, 1, || queue.add([job]));
    assert_eq!([stage.out_file("Film 1.de.srt"), stage.out_file("Film 1.en.srt")][..], ended[0].files);
    there.store(false, SeqCst);
    let none = until_ended(&queue, 1, || queue.add([queue.make_job(&video(2), &choice, None)]));
    assert_eq!((Some(FailureKind::NoSubtitles), "Looked for: en."), (none[0].failure, &*none[0].failure_detail));
}

#[test]
fn subtitles_beside_the_video_need_no_other_switch() {
    let stage = Stage::new();
    let runner = runner(|_, args, say, _| {
        fs::write(work(args).join("00001-0-x.en.srt"), "1").unwrap();
        Ok(deliver(args, say))
    });
    let queue = stage.queue_of(stage.fetcher(&runner), EngineOptions { subtitle_files: true, ..stage.options() });
    until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &DownloadChoice::default(), None)]));
    assert!(stage.out().join("Film 1.en.srt").exists());
}

/// A part gets its times into the name, and a finished file gets another form beside the first one.
#[test]
fn parts_and_conversions_get_their_names() {
    let stage = Stage::new();
    let queue = stage.queue(seeing_probes(|program, args, say, _| {
        if is_program(program, "ffprobe") {
            return Ok(FakeRunner::good(&[
                r#"{"streams":[{"codec_type":"video","codec_name":"h264"},{"codec_type":"audio","codec_name":"aac"}],"format":{"duration":"10"}}"#,
            ]));
        }
        if is_program(program, "ffmpeg") {
            say.unwrap()("out_time_us=5000000");
            fs::write(args.last().unwrap(), "made").unwrap();
            return Ok(FakeRunner::good(&[]));
        }
        Ok(deliver(args, say))
    }));
    let shares = Arc::new(Mutex::new(Vec::new()));
    let told = shares.clone();
    queue.on_progress(Arc::new(move |_, progress| told.lock().unwrap().push(progress.share)));
    let part = PartChoice { start: Some(62.0), end: Some(3723.5), ..PartChoice::default() };
    let choice = DownloadChoice { part: Some(part), ..DownloadChoice::default() };
    let film = until_ended(&queue, 1, || queue.add([queue.make_job(&video(1), &choice, None)])).remove(0);
    assert_eq!([stage.out_file("Film 1 (1.02 to 1.02.03).mp4")][..], film.files);

    let sound = DownloadChoice { audio_only: true, ..DownloadChoice::default() };
    let job = queue.make_conversion(&film.files[0], &sound, Some(&film));
    assert_eq!((stage.out_file("").trim_end_matches(['/', '\\']), "Film 1"), (&*job.folder, &*job.title));
    let ended = until_ended(&queue, 1, || queue.add([job]));
    assert_eq!([stage.out_file("Film 1 (1.02 to 1.02.03).mp3")][..], ended[0].files);
    assert!(shares.lock().unwrap().contains(&Some(0.5)));

    fs::remove_file(&film.files[0]).unwrap();
    let gone = queue.make_conversion(&film.files[0], &sound, None);
    assert_eq!(Some(FailureKind::FileGone), until_ended(&queue, 1, || queue.add([gone]))[0].failure);
    assert_eq!("{title}", name_pattern::USUAL);
}

/// Whatever breaks, the next one goes on.
#[test]
fn a_mistake_ends_one_download_and_not_the_list() {
    let stage = Stage::new();
    let queue = stage.queue_with(
        runner(|_, args, say, _| {
            assert!(!has(args, "https://a.example/1"), "a mistake");
            Ok(deliver(args, say))
        }),
        1,
    );
    queue.on_changed(Arc::new(|| panic!("a mistake of a listener")));
    let make = |number| queue.make_job(&video(number), &DownloadChoice::default(), None);
    let ended = until_ended(&queue, 2, || queue.add([make(1), make(2)]));
    assert_eq!((Some(FailureKind::Unknown), "a mistake"), (ended[0].failure, &*ended[0].failure_detail));
    assert_eq!(JobState::Done, ended[1].state);
    queue.close();
}
