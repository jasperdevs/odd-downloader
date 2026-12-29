//! Stand-ins for the web and for programs, for the tests of the window. They are written in C#, so the engine asks
//! through a call that stays open, and gets the answers through another function.

use crate::data::{put_texts, read_maybe, small, texts};
use crate::downloader::Downloader;
use crate::lock;
use odd_border::{Answer, Ask, Call, Kind, Result, Trouble};
use odd_tools::{Error, RunResult, Runner, Stop, Web};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

type Outcome<T> = std::result::Result<T, Error>;

#[derive(Default)]
pub struct Stage {
    state: Mutex<State>,
    bell: Condvar,
}

#[derive(Default)]
struct State {
    asks: VecDeque<Answer>,
    waiting: HashMap<i64, Sender<Word>>,
    last: i64,
    over: bool,
}

enum Word {
    Line(String),
    Progress(u64, Option<u64>),
    Last(Outcome<Done>),
}

struct Done {
    code: i32,
    lines: Vec<String>,
    errors: Vec<String>,
    bytes: Vec<u8>,
}

const STOP: i64 = 0;
const REDIRECT: i64 = 1;
const BYTES: i64 = 2;
const SAVE: i64 = 3;
const RUN: i64 = 4;

impl Stage {
    fn push(&self, state: &mut State, ask: Answer) {
        state.asks.push_back(ask);
        self.bell.notify_all();
    }

    /// Asks C#, and waits for its last word. Also after a stop, as the real ones do: C# then stops its own.
    fn ask(
        self: &Arc<Self>,
        kind: i64,
        write: impl FnOnce(Answer) -> Answer,
        stop: &Stop,
        hear: &dyn Fn(Word),
    ) -> Outcome<Done> {
        stop.check()?;
        let (tell, words) = channel();
        let number = {
            let mut state = lock(&self.state);
            if state.over {
                return Err(Error::Stopped);
            }
            state.last += 1;
            let number = state.last;
            state.waiting.insert(number, tell);
            self.push(&mut state, write(Answer::new().number(number).number(kind)));
            number
        };
        let me = self.clone();
        let _on_stop = stop.on_stop(move || me.push(&mut lock(&me.state), Answer::new().number(number).number(STOP)));
        for word in words {
            match word {
                Word::Last(last) => {
                    lock(&self.state).waiting.remove(&number);
                    return last;
                }
                word => hear(word),
            }
        }
        // Without a last word the window is gone.
        Err(Error::Stopped)
    }

    pub fn end(&self) {
        let mut state = lock(&self.state);
        state.over = true;
        state.waiting.clear();
        self.bell.notify_all();
    }

    fn tell(&self, call: &Call) -> Result<()> {
        loop {
            let ask = {
                let quiet = |state: &mut State| state.asks.is_empty() && !state.over;
                let mut state = self.bell.wait_while(lock(&self.state), quiet).unwrap_or_else(PoisonError::into_inner);
                state.asks.pop_front()
            };
            let Some(ask) = ask else { return Ok(()) };
            call.send(ask)?;
        }
    }
}

pub struct StageWeb(pub Arc<Stage>);

impl Web for StageWeb {
    fn redirect(&self, address: &str, stop: &Stop) -> Outcome<String> {
        let done = self.0.ask(REDIRECT, |to| to.text(address), stop, &|_| {})?;
        Ok(done.lines.into_iter().next().unwrap_or_default())
    }

    fn bytes(&self, address: &str, stop: &Stop) -> Outcome<Vec<u8>> {
        Ok(self.0.ask(BYTES, |to| to.text(address), stop, &|_| {})?.bytes)
    }

    fn save(&self, address: &str, path: &Path, progress: &dyn Fn(u64, Option<u64>), stop: &Stop) -> Outcome<()> {
        let hear = |word| {
            if let Word::Progress(bytes, total) = word {
                progress(bytes, total);
            }
        };
        self.0.ask(SAVE, |to| to.text(address).path(path), stop, &hear).map(drop)
    }
}

pub struct StageRunner(pub Arc<Stage>);

impl Runner for StageRunner {
    fn run(
        &self,
        program: &Path,
        arguments: &[String],
        on_output: Option<&dyn Fn(&str)>,
        stop: &Stop,
        keep_output: bool,
    ) -> Outcome<RunResult> {
        let hear = |word| {
            if let (Word::Line(line), Some(on_output)) = (word, on_output) {
                on_output(&line);
            }
        };
        let write = |to: Answer| put_texts(to.path(program), arguments).yes(keep_output);
        let done = self.0.ask(RUN, write, stop, &hear)?;
        Ok(RunResult { exit_code: done.code, output: done.lines, errors: done.errors })
    }
}

fn of(downloader: &Downloader) -> Result<&Arc<Stage>> {
    downloader.stage.as_ref().ok_or_else(|| Trouble::new(Kind::Other, "it was opened without stand-ins"))
}

/// Stays open and gives C# what its stand-ins are asked, until the downloader is closed.
pub fn stage(ask: &mut Ask, call: &Call) -> Result<Answer> {
    of(&*Downloader::get(ask)?)?.tell(call)?;
    Ok(Answer::new())
}

pub fn stage_answer(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let downloader = Downloader::get(ask)?;
    let number = ask.number()?;
    let word = match ask.number()? {
        0 => Word::Line(ask.text()?.to_owned()),
        1 => {
            let count = |number: i64| u64::try_from(number).unwrap_or_default();
            Word::Progress(count(ask.number()?), read_maybe(ask, Ask::number)?.map(count))
        }
        2 => Word::Last(Ok(Done {
            code: small(ask)?,
            lines: texts(ask)?,
            errors: texts(ask)?,
            bytes: ask.bytes()?.to_owned(),
        })),
        _ => {
            let (kind, message) = (ask.number()?, ask.text()?.to_owned());
            Word::Last(Err(match kind {
                0 => Error::Stopped,
                1 => Error::Web(message),
                2 => Error::tool(message),
                3 => Error::Start(io::Error::other(message)),
                _ => Error::Io(io::Error::other(message)),
            }))
        }
    };
    let waiting = lock(&of(&downloader)?.state).waiting.get(&number).cloned();
    // Nobody waits any more when the downloader was closed meanwhile.
    _ = waiting.map(|waiting| waiting.send(word));
    Ok(Answer::new())
}
