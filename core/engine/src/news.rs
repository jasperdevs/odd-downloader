use crate::data::put_job;
use crate::lock;
use odd_base::job::Job;
use odd_border::{Answer, Call, Result};
use odd_tools::Tool;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

/// What has happened, for the window. Whoever has something to tell only notes it down here, so nobody waits for the
/// window. What happens while the window is still busy with the last news comes as one: a list of thousands changes many
/// times in a moment, and only the last state is worth showing.
#[derive(Default)]
pub struct News {
    state: Mutex<State>,
    bell: Condvar,
    queue: AtomicI64,
    helpers: AtomicI64,
    following: AtomicI64,
}

#[derive(Default)]
struct State {
    queue: bool,
    helpers: bool,
    following: bool,
    settings: bool,
    /// The command line has changed them.
    commanded: bool,
    tools: Vec<Tool>,
    ended: Vec<Job>,
    over: bool,
}

impl State {
    fn is_empty(&self) -> bool {
        !(self.queue || self.helpers || self.following || self.settings || self.commanded)
            && self.tools.is_empty()
            && self.ended.is_empty()
    }
}

impl News {
    fn note(&self, note: impl FnOnce(&mut State)) {
        note(&mut lock(&self.state));
        self.bell.notify_all();
    }

    pub fn queue_changed(&self) {
        self.queue.fetch_add(1, Ordering::AcqRel);
        self.note(|state| state.queue = true);
    }
    pub fn helpers_changed(&self) {
        self.helpers.fetch_add(1, Ordering::AcqRel);
        self.note(|state| state.helpers = true);
    }
    pub fn following_changed(&self) {
        self.following.fetch_add(1, Ordering::AcqRel);
        self.note(|state| state.following = true);
    }
    pub fn settings_changed(&self) {
        self.note(|state| state.settings = true);
    }
    pub fn commanded(&self) {
        self.note(|state| (state.settings, state.commanded) = (true, true));
    }
    pub fn tool_changed(&self, tool: Tool) {
        self.note(|state| {
            if !state.tools.contains(&tool) {
                state.tools.push(tool);
            }
        });
    }
    pub fn ended(&self, job: &Job) {
        self.note(|state| state.ended.push(job.clone()));
    }

    /// How often each of them has changed. When the window has changed something itself, it knows from this number that
    /// the news of it are old.
    pub fn queue_turn(&self) -> i64 {
        self.queue.load(Ordering::Acquire)
    }
    pub fn helpers_turn(&self) -> i64 {
        self.helpers.load(Ordering::Acquire)
    }
    pub fn following_turn(&self) -> i64 {
        self.following.load(Ordering::Acquire)
    }

    pub fn end(&self) {
        self.note(|state| state.over = true);
    }

    /// Stays open and gives the news in parts, until the downloader is closed. What is there then is still told.
    pub fn tell(&self, call: &Call) -> Result<()> {
        loop {
            let state = {
                let quiet = |state: &mut State| state.is_empty() && !state.over;
                let mut state = self.bell.wait_while(lock(&self.state), quiet).unwrap_or_else(PoisonError::into_inner);
                if state.is_empty() {
                    return Ok(());
                }
                let over = state.over;
                std::mem::replace(&mut *state, State { over, ..State::default() })
            };
            let turn = |changed: bool, turn: i64| if changed { turn } else { 0 };
            let part = Answer::new()
                .number(turn(state.queue, self.queue_turn()))
                .number(turn(state.helpers, self.helpers_turn()))
                .number(turn(state.following, self.following_turn()))
                .yes(state.settings)
                .yes(state.commanded)
                .list(state.tools.iter(), |to, tool| to.number(*tool as i64))
                .list(state.ended.iter(), put_job);
            call.send(part)?;
        }
    }
}
