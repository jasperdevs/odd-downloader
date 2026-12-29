//! The engine as the windows use it: one queue, and the settings it goes by.

pub mod calls;

use crate::lock;
use crate::news::News;
use crate::settings::Kept;
use crate::stage::{Stage, StageRunner, StageWeb};
use odd_base::job::Job;
use odd_border::{Ask, Result, Shelf};
use odd_queue::{
    DownloadQueue, Fetcher, Following, Helpers, OpenLinks, OwnList, QueueAnswer, QueueRequest, Wanted, WindowLine,
    queue_control,
};
use odd_settings::{Listener, Log, preset, setting_names};
use odd_tools::{HttpWeb, ProgramRunner, Runner, Stop, ToolSources, ToolStore, Web};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::thread::JoinHandle;

static OPEN: Shelf<Arc<Downloader>> = Shelf::new();

pub struct Downloader {
    folder: PathBuf,
    settings: Arc<Kept>,
    listener: Listener,
    tools: Arc<ToolStore>,
    fetcher: Arc<Fetcher>,
    /// The one that starts programs.
    runner: Arc<ProgramRunner>,
    helpers: Mutex<Option<Arc<Helpers>>>,
    queue: RwLock<Arc<DownloadQueue>>,
    following: Following,
    links: OpenLinks,
    news: Arc<News>,
    /// Stopped with everything else. What a link is asked for has one below it.
    over: Stop,
    line: Mutex<Option<JoinHandle<()>>>,
    sent: Mutex<Sent>,
    pub stage: Option<Arc<Stage>>,
}

/// The list as the window has it, so that it only gets what is new.
#[derive(Default)]
struct Sent {
    number: i64,
    turn: i64,
    jobs: Vec<Arc<Job>>,
}

/// Whether somebody has said yes to the helpers is one of the settings.
struct Yes {
    settings: Arc<Kept>,
    log: Log,
}

impl Wanted for Yes {
    fn is_wanted(&self) -> bool {
        self.settings.settings.get().get_helpers
    }
    fn set_wanted(&self, wanted: bool) {
        self.settings.settings.change(|s| s.get_helpers = wanted);
    }
    fn not_had(&self, _why: &str) {
        // The reason can hold a path, and that has no place in the log.
        self.log.write("WARN", "helpers", "One could not be had.", None);
    }
}

impl Downloader {
    pub fn get(ask: &mut Ask) -> Result<Arc<Self>> {
        Ok(Arc::clone(&*OPEN.get(ask.number()?)?))
    }

    fn open(folder: PathBuf, settings: Arc<Kept>, plays_web: bool, plays_programs: bool) -> Arc<Self> {
        let stage = (plays_web || plays_programs).then(Arc::<Stage>::default);
        let own = Arc::new(ProgramRunner::new());
        let web: Arc<dyn Web> = match &stage {
            Some(stage) if plays_web => Arc::new(StageWeb(stage.clone())),
            _ => Arc::new(HttpWeb::new()),
        };
        let runner: Arc<dyn Runner> = match &stage {
            Some(stage) if plays_programs => Arc::new(StageRunner(stage.clone())),
            _ => own.clone(),
        };
        let sources = ToolSources::new(web.clone());
        let tools = Arc::new(ToolStore::new(folder.join("tools"), sources, web, runner.clone()));
        let fetcher = Arc::new(Fetcher::new(tools.clone(), runner, &folder).staying_ready());
        let yes = Yes { settings: settings.clone(), log: Log::new(&folder) };
        let helpers = Arc::new(Helpers::new(tools.clone(), &fetcher, Arc::new(yes)));
        let queue = DownloadQueue::new(fetcher.clone(), &folder, settings.settings.get().to_options());

        let news = Arc::<News>::default();
        let following = Following::new(&folder);
        let note = news.clone();
        helpers.on_changed(Arc::new(move || note.helpers_changed()));
        let note = news.clone();
        tools.on_changed(move |tool| note.tool_changed(tool));
        let note = news.clone();
        following.on_changed(Arc::new(move || note.following_changed()));
        hear(&queue, &news);

        Arc::new_cyclic(|me: &std::sync::Weak<Self>| {
            let me = me.clone();
            let listener = settings.settings.on_changed(move || {
                if let Some(me) = me.upgrade() {
                    me.queue().set_options(me.settings.settings.get().to_options());
                    me.news.settings_changed();
                }
            });
            Self {
                links: OpenLinks::new(&folder),
                folder,
                settings,
                listener,
                tools,
                fetcher,
                runner: own,
                helpers: Mutex::new(Some(helpers)),
                queue: RwLock::new(queue),
                following,
                news,
                over: Stop::new(),
                line: Mutex::default(),
                sent: Mutex::default(),
                stage,
            }
        })
    }

    fn queue(&self) -> Arc<DownloadQueue> {
        self.queue.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn helpers(&self) -> Option<Arc<Helpers>> {
        lock(&self.helpers).clone()
    }

    fn log(&self) -> Log {
        Log::new(&self.folder)
    }

    /// Ends every thread and every program. The list is written, and what was running goes on after the next start.
    fn close(&self) {
        // First what can still put something into the list.
        self.over.stop();
        let line = lock(&self.line).take();
        if let Some(line) = line {
            _ = line.join();
        }
        self.queue().close();
        // Dropping them ends what they are loading.
        let helpers = lock(&self.helpers).take();
        drop(helpers);
        self.runner.close();
        if let Some(stage) = &self.stage {
            stage.end();
        }
        self.settings.settings.forget(self.listener);
        self.news.end();
    }

    /// Forgets what was downloaded before, here and on the command line. The files stay.
    fn forget_done(&self) {
        self.queue().forget_done();
        if let Err(e) = OwnList::forget_all(&self.folder) {
            self.log().write("WARN", "forget", "Not all of it.", Some(&e));
        }
    }

    /// What the command line wants from the window that is open.
    fn answer(&self, request: QueueRequest) -> QueueAnswer {
        match (&*request.what, &*request.names) {
            (setting_names::SET_IN_WINDOW, [name, value]) => {
                if let Some(setting) = setting_names::find(name) {
                    self.settings.settings.change(|s| setting.put(s, value));
                    self.news.commanded();
                    return QueueAnswer::default();
                }
            }
            (what @ (preset::SAVE | preset::REMOVE | preset::USE), [name]) => {
                preset::act(&self.settings.settings, what, name);
                self.news.commanded();
                return QueueAnswer::default();
            }
            (queue_control::FORGET, _) => self.forget_done(),
            _ => {}
        }
        queue_control::answer(&self.queue(), request)
    }

    /// Answers the command line on a thread of its own, until it is closed.
    fn answer_commands(self: &Arc<Self>) -> std::io::Result<()> {
        let mut line = lock(&self.line);
        if line.is_some() || self.over.is_stopped() {
            return Ok(());
        }
        // Closing waits for this thread, so it may hold on to all of it.
        let me = self.clone();
        let listen = move || {
            let trouble =
                |_: &str| me.log().write("WARN", "command line", "Something asked and was not understood.", None);
            WindowLine::new(&me.folder).listen(&|request| me.answer(request), &trouble, &me.over);
        };
        *line = Some(std::thread::Builder::new().name("command line".into()).spawn(listen)?);
        Ok(())
    }

    fn sent(&self) -> MutexGuard<'_, Sent> {
        lock(&self.sent)
    }
}

fn hear(queue: &DownloadQueue, news: &Arc<News>) {
    let note = news.clone();
    queue.on_changed(Arc::new(move || note.queue_changed()));
    let note = news.clone();
    queue.on_ended(Arc::new(move |job| note.ended(job)));
}
