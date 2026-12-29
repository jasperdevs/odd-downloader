//! That the main job can't get slow unnoticed. There is much room here for slow machines.

use super::stage::*;
use crate::queue_control::{self as control, FIRST, PAUSE, REMOVE, RESUME, SHOW};
use crate::{DownloadQueue, Fetcher, QueueRequest};
use odd_base::choices::DownloadChoice;
use odd_base::job::{EngineOptions, JobState};
use odd_base::media_info::MediaInfo;
use odd_tools::{HttpWeb, ProgramRunner, Runner, Stop, Tool, ToolSources, ToolStore, Web};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[test]
fn a_channel_with_5000_videos_is_read_at_once() {
    let entry = |i: i32| {
        json!({
            "_type": "url", "ie_key": "T", "id": format!("id{i}"), "url": format!("https://a.example/watch?v={i}"),
            "title": format!("A film with a title of the usual length, number {i}"), "duration": i,
            "thumbnails": [
                { "url": format!("https://i.example/{i}/1.jpg"), "height": 94, "width": 168 },
                { "url": format!("https://i.example/{i}/2.jpg"), "height": 188, "width": 336 },
            ],
            "view_count": 5, "description": "d".repeat(200),
        })
    };
    let channel = json!({
        "_type": "playlist", "id": "l", "title": "All", "extractor_key": "T", "webpage_url": "https://a.example/l",
        "entries": (0..5000).map(entry).collect::<Vec<_>>(),
    });
    let channel = channel.to_string();
    let read = || {
        let start = Instant::now();
        (MediaInfo::parse(&channel).unwrap(), start.elapsed())
    };
    // The best of three, because the other tests run at the same time.
    let (info, time) = (0..3).map(|_| read()).min_by_key(|(_, time)| *time).unwrap();
    assert_eq!(5000, info.entries.len());
    assert!(time < Duration::from_secs(1), "{time:?}");

    // And all of it as downloads.
    let stage = Stage::new();
    let queue = DownloadQueue::only_list(stage.fetcher(&nobody()), &stage.data(), stage.options());
    let start = Instant::now();
    queue.add(queue.make_jobs(&info, &info.entries, &DownloadChoice::default()));
    let keys: Vec<_> = queue.jobs().iter().map(|job| job.key()).collect();
    assert!(keys.iter().all(|key| queue.is_queued(key)));
    let ids: Vec<_> = queue.jobs().iter().map(|job| job.id.clone()).collect();
    for (what, names) in [(SHOW, &[][..]), (PAUSE, &[]), (RESUME, &ids), (FIRST, &ids), (REMOVE, &ids)] {
        assert_eq!(5000, control::answer(&queue, QueueRequest::new(what, names)).rows.len(), "{what}");
    }
    assert!(queue.jobs().is_empty());
    assert!(start.elapsed() < Duration::from_secs(20), "{:?}", start.elapsed());
}

/// The main job as the window does it, beside yt-dlp by itself, with a real yt-dlp. Set ODDDOWNLOADER_SPEED to a folder
/// with helpers (the data folder of an OddDownloader), a bar, and a link. scripts/try/server.py makes links.
#[test]
fn beside_yt_dlp_by_itself() {
    let Ok(asked) = std::env::var("ODDDOWNLOADER_SPEED") else { return };
    let (data, link) = asked.split_once('|').expect("a folder, a bar, and a link");
    let folder = odd_tools::made_up::TemporaryFolder::new();
    let place = |name: String| folder.path().join(name).to_string_lossy().into_owned();
    let runner: Arc<dyn Runner> = Arc::new(ProgramRunner::new());
    let web: Arc<dyn Web> = Arc::new(HttpWeb::new());
    let sources = ToolSources::new(web.clone());
    let tools = Arc::new(ToolStore::new(Path::new(data).join("tools"), sources, web, runner.clone()));
    let fetcher = Arc::new(Fetcher::new(tools.clone(), runner.clone(), folder.path()).staying_ready());
    let usual = EngineOptions { folder: place("ours".into()), ..EngineOptions::default() };
    let yt_dlp = tools.program(Tool::YtDlp).unwrap();
    let ffmpeg = tools.program(Tool::Ffmpeg).unwrap().parent().unwrap().to_string_lossy().into_owned();
    let stop = Stop::new();
    let alone = |more: &[&str]| {
        let args = [&["--ignore-config", "--ffmpeg-location", &ffmpeg], more, &[link]].concat();
        let args: Vec<_> = args.into_iter().map(str::to_owned).collect();
        assert_eq!(0, runner.run(&yt_dlp, &args, None, &stop, true).unwrap().exit_code);
    };
    let mut times = BTreeMap::<&str, Vec<u128>>::new();
    for turn in 0..8 {
        // The first turn only wakes everything up.
        if turn == 1 {
            times.clear();
        }
        let mut time = |what, work: &mut dyn FnMut()| {
            let start = Instant::now();
            work();
            times.entry(what).or_default().push(start.elapsed().as_millis());
        };
        time("1 what there is, yt-dlp by itself", &mut || alone(&["--dump-single-json"]));
        time("3 the download, yt-dlp by itself", &mut || alone(&["--paths", &place(format!("alone{turn}"))]));
        let sound = place(format!("alone-sound{turn}"));
        time("4 the MP3, yt-dlp by itself", &mut || alone(&["--paths", &sound, "-x", "--audio-format", "mp3"]));

        // Somebody comes to the window, pastes the link, looks at the choices, and takes one.
        let ready = || {
            _ = fetcher.get_ready().join();
            std::thread::sleep(Duration::from_millis(1500));
        };
        ready();
        let mut info = MediaInfo::default();
        time("1 what there is, OddDownloader", &mut || info = fetcher.look_up(link, false, &usual, &stop).unwrap());
        for audio_only in [false, true] {
            ready();
            let options = EngineOptions { details: false, chapters: false, cover: false, ..usual.clone() };
            let list = folder.path().join(format!("list{turn}{audio_only}"));
            let queue = DownloadQueue::new(fetcher.clone(), &list, options);
            let what = if audio_only { "4 the MP3, OddDownloader" } else { "3 the download, OddDownloader" };
            time(what, &mut || {
                let choice = DownloadChoice { audio_only, ..DownloadChoice::default() };
                let ended = until_ended(&queue, 1, || queue.add([queue.make_job(&info, &choice, None)]));
                assert_eq!(JobState::Done, ended[0].state, "{}", ended[0].failure_detail);
            });
        }
    }
    for (what, all) in &mut times {
        all.sort_unstable();
        println!("{what:<40} {:>6} ms   {all:?}", all[all.len() / 2]);
    }
}
