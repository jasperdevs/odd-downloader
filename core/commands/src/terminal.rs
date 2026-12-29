use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use crate::stop::{Stop, Stopped, lock};
use crate::{system, text};

type Source = Arc<Mutex<BufReader<Box<dyn Read + Send>>>>;

/// The terminal or the pipes around the program. Tests make their own with [`Terminal::made`].
pub struct Terminal {
    pub in_is_pipe: bool,
    pub out_is_pipe: bool,
    pub error_is_pipe: bool,
    is_real: bool,
    /// What somebody types, or the pipe.
    typed: Source,
    /// The pipe for "-". The same as `typed`, except in a made-up terminal.
    pipe: Source,
    out: Mutex<Writer>,
    error: Mutex<Writer>,
    result: Shared,
    width: OnceLock<usize>,
    stop: Stop,
}

/// What came out of a terminal that was made with [`Terminal::made`].
#[derive(Clone)]
pub struct Written {
    out: Shared,
    error: Shared,
    result: Shared,
}

impl Written {
    pub fn out(&self) -> String {
        String::from_utf8_lossy(&lock(&self.out.0)).into_owned()
    }

    pub fn error(&self) -> String {
        String::from_utf8_lossy(&lock(&self.error.0)).into_owned()
    }

    /// What was written to "-".
    pub fn result(&self) -> Vec<u8> {
        lock(&self.result.0).clone()
    }
}

impl Terminal {
    /// The real one. Everything is UTF-8, on Windows too. The first Ctrl+C lets the command clean up, the second one
    /// ends it at once.
    pub fn new() -> Terminal {
        let stop = Stop::new();
        system::listen(&stop);
        let out_is_pipe = !system::is_terminal(&io::stdout());
        let input = source(FromThread { stop: stop.clone(), thread: None, left: VecDeque::new() });
        // Into a pipe in big pieces, which is many times faster for long lists.
        let out: Box<dyn Write + Send> = if out_is_pipe {
            Box::new(BufWriter::with_capacity(32 * 1024, Quiet(io::stdout())))
        } else {
            Box::new(Quiet(io::stdout()))
        };
        Terminal {
            in_is_pipe: !system::is_terminal(&io::stdin()),
            out_is_pipe,
            error_is_pipe: !system::is_terminal(&io::stderr()),
            is_real: true,
            typed: input.clone(),
            pipe: input,
            out: Mutex::new(Writer { to: out, new_line: text::NEW_LINE, flushes: !out_is_pipe, trouble: None }),
            error: Mutex::new(Writer {
                to: Box::new(Quiet(io::stderr())),
                new_line: text::NEW_LINE,
                flushes: true,
                trouble: None,
            }),
            result: Shared::default(),
            width: OnceLock::new(),
            stop,
        }
    }

    /// For tests: with text instead of a terminal. `answers` is what somebody types, None is a pipe with `input` in it.
    /// With `has_result` the output is a pipe even when somebody types. Lines end with `\n` on every system.
    pub fn made(answers: Option<&str>, input: impl Into<Vec<u8>>, has_result: bool) -> (Terminal, Written) {
        let written = Written { out: Shared::default(), error: Shared::default(), result: Shared::default() };
        let writer = |to: &Shared| {
            Mutex::new(Writer { to: Box::new(to.clone()), new_line: "\n", flushes: false, trouble: None })
        };
        let pipe = source(Cursor::new(input.into()));
        let typed = answers.map_or_else(|| pipe.clone(), |answers| source(Cursor::new(answers.to_owned())));
        let terminal = Terminal {
            in_is_pipe: answers.is_none(),
            out_is_pipe: answers.is_none() || has_result,
            error_is_pipe: answers.is_none(),
            is_real: false,
            typed,
            pipe,
            out: writer(&written.out),
            error: writer(&written.error),
            result: written.result.clone(),
            width: OnceLock::from(80),
            stop: Stop::new(),
        };
        (terminal, written)
    }

    /// Stops what runs in it. Ctrl+C does.
    pub fn stop(&self) -> &Stop {
        &self.stop
    }

    /// Asked for only when it is needed, because that takes a while.
    pub(crate) fn width(&self) -> usize {
        let real = || if self.out_is_pipe { None } else { system::width() };
        *self.width.get_or_init(|| real().map_or(80, |width| width.clamp(40, 100)))
    }

    pub(crate) fn write_line(&self, text: &str) {
        lock(&self.out).line(text);
    }

    /// A line for people: a note or an error.
    pub(crate) fn say(&self, text: &str) {
        lock(&self.error).line(text);
    }

    pub(crate) fn say_unfinished(&self, text: &str) {
        lock(&self.error).write(text);
    }

    /// Writes what is still waiting. Some when a result could not be written, for example because the disk is full.
    pub(crate) fn finish(&self) -> Option<io::Error> {
        let mut out = lock(&self.out);
        let flushed = out.to.flush();
        out.trouble.take().or(flushed.err())
    }

    /// None at the end.
    pub(crate) fn read_line(&self) -> io::Result<Option<String>> {
        let mut line = Vec::new();
        let count = lock(&self.typed).read_until(b'\n', &mut line)?;
        Ok((count > 0).then(|| String::from_utf8_lossy(&line).into_owned()))
    }

    /// All that is typed or in the pipe.
    pub(crate) fn read_all(&self) -> io::Result<String> {
        let mut all = Vec::new();
        lock(&self.typed).read_to_end(&mut all)?;
        // C# looks for the marks at the start of a text everywhere, but not here.
        Ok(if self.is_real { String::from_utf8_lossy(&all).into_owned() } else { text::decode(&all) })
    }

    pub(crate) fn open_in(&self) -> Box<dyn Read + Send> {
        Box::new(Opened(self.pipe.clone()))
    }

    pub(crate) fn open_out(&self) -> Output {
        Output(if self.is_real {
            To::Pipe(Box::new(Quiet(io::stdout())))
        } else {
            To::Pipe(Box::new(self.result.clone()))
        })
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if self.is_real {
            system::stop_listening();
        }
    }
}

/// Where [`crate::Run::save`] writes: a file that is not there yet under its name, or a pipe.
pub struct Output(To);

enum To {
    File(BufWriter<File>),
    Pipe(Box<dyn Write + Send>),
}

impl Output {
    pub(crate) fn file(file: File) -> Output {
        Output(To::File(BufWriter::new(file)))
    }

    /// How much is in it. None for a pipe, which doesn't know.
    pub fn length(&mut self) -> Option<u64> {
        match &mut self.0 {
            To::File(file) => file.flush().and_then(|()| file.get_ref().metadata()).ok().map(|about| about.len()),
            To::Pipe(_) => None,
        }
    }
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match &mut self.0 {
            To::File(file) => file.write(bytes),
            To::Pipe(pipe) => pipe.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match &mut self.0 {
            To::File(file) => file.flush(),
            To::Pipe(pipe) => pipe.flush(),
        }
    }
}

impl Seek for Output {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match &mut self.0 {
            To::File(file) => file.seek(to),
            To::Pipe(_) => Err(io::ErrorKind::NotSeekable.into()),
        }
    }
}

struct Writer {
    to: Box<dyn Write + Send>,
    new_line: &'static str,
    flushes: bool,
    /// The first thing that went wrong. It is said at the end.
    trouble: Option<io::Error>,
}

impl Writer {
    fn line(&mut self, text: &str) {
        // In one piece, so that lines of several programs don't mix.
        self.write(&[text, self.new_line].concat());
    }

    fn write(&mut self, text: &str) {
        let mut done = self.to.write_all(text.as_bytes());
        if self.flushes {
            done = done.and_then(|()| self.to.flush());
        }
        if let Err(error) = done {
            self.trouble.get_or_insert(error);
        }
    }
}

/// Whoever read the pipe may be gone, as in `| head`. That is no trouble.
struct Quiet<T>(T);

impl<T: Write> Write for Quiet<T> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.0.write(bytes) {
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(bytes.len()),
            other => other,
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.0.flush() {
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
            other => other,
        }
    }
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        lock(&self.0).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Opened(Source);

impl Read for Opened {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        lock(&self.0).read(to)
    }
}

fn source(from: impl Read + Send + 'static) -> Source {
    Arc::new(Mutex::new(BufReader::new(Box::new(from))))
}

/// The real input. Nothing can interrupt somebody who waits for it, so a thread of its own waits, and Ctrl+C works
/// also while a question is open. It reads only when it is asked, so it takes nothing away.
struct FromThread {
    stop: Stop,
    thread: Option<Reading>,
    left: VecDeque<u8>,
}

impl Read for FromThread {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.left.is_empty() {
            let (ask, given) = self.thread.get_or_insert_with(|| start_reading(&self.stop));
            let gone = |_| io::Error::other(Stopped);
            self.stop.check().map_err(io::Error::other)?;
            ask.send(()).map_err(|_| io::Error::other(Stopped))?;
            self.left = given.recv().map_err(gone)??.into();
        }
        self.left.read(to)
    }
}

/// Asks for the next piece, and gets it.
type Reading = (Sender<()>, Receiver<io::Result<Vec<u8>>>);

fn start_reading(stop: &Stop) -> Reading {
    let (ask, asked) = channel();
    let (give, given) = channel();
    let stopped = give.clone();
    stop.on_stop(move || _ = stopped.send(Err(io::Error::other(Stopped))));
    std::thread::spawn(move || {
        while asked.recv().is_ok() {
            let mut piece = vec![0; 64 * 1024];
            let read = io::stdin().lock().read(&mut piece).map(|count| {
                piece.truncate(count);
                piece
            });
            if give.send(read).is_err() {
                return;
            }
        }
    });
    (ask, given)
}
