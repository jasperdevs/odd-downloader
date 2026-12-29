//! What the tests have in common.

use crate::{DownloadQueue, Fetcher};
use odd_base::job::{EngineOptions, Job};
use odd_base::media_info::MediaInfo;
use odd_tools::made_up::{FakeRunner, FakeWeb, QuickClock, TemporaryFolder};
use odd_tools::{Error, Processor, RunResult, Runner, Stop, System, ToolSources, ToolStore};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Say<'a> = Option<&'a dyn Fn(&str)>;

pub struct Stage {
    folder: TemporaryFolder,
}

impl Stage {
    pub fn new() -> Self {
        Self { folder: TemporaryFolder::new() }
    }

    pub fn data(&self) -> PathBuf {
        self.folder.path().join("data")
    }

    pub fn out(&self) -> PathBuf {
        self.folder.path().join("out")
    }

    pub fn out_file(&self, name: &str) -> String {
        self.out().join(name).to_string_lossy().into_owned()
    }

    pub fn options(&self) -> EngineOptions {
        EngineOptions { folder: self.out().to_string_lossy().into_owned(), ..EngineOptions::default() }
    }

    /// The helpers as if they had been installed long ago.
    pub fn tools(&self, runner: &Arc<dyn Runner>) -> Arc<ToolStore> {
        self.tools_with(runner, true, None)
    }

    pub fn tools_with(&self, runner: &Arc<dyn Runner>, proven: bool, previous: Option<&str>) -> Arc<ToolStore> {
        let tools = self.data().join("tools");
        let put = |tool: &str, version: &str, file: &str| {
            fs::create_dir_all(tools.join(tool).join(version)).unwrap();
            fs::write(tools.join(tool).join(version).join(file), "").unwrap();
        };
        put("ytdlp", "2026.12.12", "yt-dlp_linux");
        put("ffmpeg", "1", "ffmpeg");
        put("deno", "2.0.0", "deno");
        if let Some(previous) = previous {
            put("ytdlp", previous, "yt-dlp_linux");
        }
        let state = json!({ "current": "2026.12.12", "previous": previous, "proven": proven });
        fs::write(tools.join("ytdlp").join("state.json"), state.to_string()).unwrap();
        fs::write(tools.join("ffmpeg").join("state.json"), r#"{"current":"1"}"#).unwrap();
        fs::write(tools.join("deno").join("state.json"), r#"{"current":"2.0.0"}"#).unwrap();
        self.empty_tools(runner, Arc::new(FakeWeb::new()))
    }

    pub fn empty_tools(&self, runner: &Arc<dyn Runner>, web: Arc<dyn odd_tools::Web>) -> Arc<ToolStore> {
        let sources = ToolSources::for_computer(web.clone(), System::Linux, Processor::X64, false);
        let store = ToolStore::new(self.data().join("tools"), sources, web, runner.clone());
        Arc::new(store.with_clock(Arc::new(QuickClock)))
    }

    pub fn fetcher(&self, runner: &Arc<dyn Runner>) -> Arc<Fetcher> {
        self.fetcher_of(runner, self.tools(runner))
    }

    pub fn fetcher_of(&self, runner: &Arc<dyn Runner>, tools: Arc<ToolStore>) -> Arc<Fetcher> {
        Arc::new(Fetcher::new(tools, runner.clone(), self.data()).with_clock(Arc::new(QuickClock)))
    }

    pub fn queue(&self, runner: Arc<dyn Runner>) -> Arc<DownloadQueue> {
        self.queue_with(runner, 2)
    }

    pub fn queue_with(&self, runner: Arc<dyn Runner>, at_once: i32) -> Arc<DownloadQueue> {
        self.queue_of(self.fetcher(&runner), EngineOptions { at_once, ..self.options() })
    }

    pub fn queue_of(&self, fetcher: Arc<Fetcher>, options: EngineOptions) -> Arc<DownloadQueue> {
        DownloadQueue::with(fetcher, &self.data(), options, Arc::new(QuickClock), false)
    }

    pub fn work(&self, job: &Job) -> PathBuf {
        self.data().join("work").join(&job.id)
    }
}

pub fn runner(
    answer: impl Fn(&Path, &[String], Say, &Stop) -> Result<RunResult, Error> + Send + Sync + 'static,
) -> Arc<dyn Runner> {
    Arc::new(FakeRunner::new(answer))
}

/// One that must not be started.
pub fn nobody() -> Arc<dyn Runner> {
    runner(|_, _, _, _| panic!("must not start"))
}

/// One that delivers everything at once.
pub fn quick() -> Arc<dyn Runner> {
    runner(|_, args, say, _| Ok(deliver(args, say)))
}

pub fn has(args: &[String], wanted: &str) -> bool {
    args.iter().any(|arg| arg == wanted)
}

pub fn after<'a>(args: &'a [String], option: &str) -> &'a str {
    &args[args.iter().position(|arg| arg == option).unwrap() + 1]
}

pub fn work(args: &[String]) -> &Path {
    Path::new(after(args, "--paths"))
}

pub fn say(say: Say, line: &str) {
    if let Some(say) = say {
        say(line);
    }
}

pub fn deliver(args: &[String], tell: Say) -> RunResult {
    let path = work(args).join("00001-0-x.mp4");
    fs::write(&path, "video").unwrap();
    say(tell, "ODD-LOAD\tdownloading\t50\t100\tNA\t10\t5\tNA\tNA");
    say(tell, &format!("ODD-FILE\t{}\t\"T\"\tNA\tNA\tNA\t\"x\"\tNA", json!(path.to_string_lossy())));
    FakeRunner::good(&[])
}

/// A program that goes on until it is stopped.
pub fn for_ever(stop: &Stop) -> Result<RunResult, Error> {
    stop.wait(Duration::from_secs(60));
    Err(Error::Stopped)
}

pub fn video(number: i32) -> MediaInfo {
    MediaInfo {
        id: format!("v{number}"),
        site: "Test".into(),
        title: format!("Film {number}"),
        link: format!("https://a.example/{number}"),
        ..MediaInfo::default()
    }
}

/// Does this, and waits until so many have ended.
pub fn until_ended(queue: &DownloadQueue, count: usize, start: impl FnOnce()) -> Vec<Job> {
    let (tell, ended) = channel();
    let tell = Mutex::new(tell);
    queue.on_ended(Arc::new(move |job| _ = tell.lock().unwrap().send(job.clone())));
    start();
    take(&ended, count)
}

pub fn take<T>(from: &Receiver<T>, count: usize) -> Vec<T> {
    (0..count).map(|_| from.recv_timeout(Duration::from_secs(20)).expect("in time")).collect()
}

pub fn until(condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(20), "in time");
        std::thread::sleep(Duration::from_millis(2));
    }
}
