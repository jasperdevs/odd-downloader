//! Programs that are started. Directly, never through a shell, and none outlives this one.

mod tree;

use crate::{Error, Stop};
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tree::Tree;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunResult {
    pub exit_code: i32,
    pub output: Vec<String>,
    pub errors: Vec<String>,
}

/// Starts a program. Tests put recorded output in its place.
pub trait Runner: Send + Sync {
    /// Runs it to its end. `on_output` gets every line the program writes, while it runs, on this thread.
    /// Without `keep_output` the lines are not in the result.
    fn run(
        &self,
        program: &Path,
        arguments: &[String],
        on_output: Option<&dyn Fn(&str)>,
        stop: &Stop,
        keep_output: bool,
    ) -> Result<RunResult, Error>;

    /// Starts this yt-dlp already, so that the next run does not have to wait until it is up.
    fn prepare(&self, _program: &Path) {}
}

/// What a waiting yt-dlp says, which is not about the link.
const WAITING_NOTE: &str = "Reading options from STDIN";
/// For a yt-dlp that is started ahead. It then reads the real options as text, as if they were in its file of settings.
const WAITING: [&str; 3] = ["--ignore-config", "--config-locations", "-"];
/// More lines than this are not kept: a broken program must not fill the memory.
const MOST_LINES: usize = 4000;
const MOST_OUTPUT_BYTES: usize = 256 * 1024 * 1024;

/// Starting yt-dlp takes longer than most of what it does. So one can be started ahead: it waits at the point where it
/// reads its options, and gets them as text when there is something to do. That halves the wait. When none is waiting, or
/// when the options are not for it, a program starts as usual.
pub struct ProgramRunner {
    ahead: Arc<Mutex<Ahead>>,
    longest_wait: Duration,
}

#[derive(Default)]
struct Ahead {
    waiting: Option<Waiting>,
    over: bool,
    /// How many runs did not have to wait for the start.
    taken: usize,
}

struct Waiting {
    program: PathBuf,
    running: Running,
    /// Stopped when it no longer waits.
    done: Done,
}

/// Stops when it is dropped.
struct Done(Stop);

impl Drop for Done {
    fn drop(&mut self) {
        self.0.stop();
    }
}

impl Default for ProgramRunner {
    fn default() -> Self {
        // It takes 60 MB while it waits, so not for long.
        Self::with_longest_wait(Duration::from_secs(60))
    }
}

impl ProgramRunner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_longest_wait(longest_wait: Duration) -> Self {
        Self { ahead: Arc::default(), longest_wait }
    }

    /// How many runs did not have to wait for the start. For the tests.
    pub fn taken(&self) -> usize {
        lock(&self.ahead).taken
    }

    /// Ends the one that waits, and starts none ahead from now on. Dropping this does the same.
    pub fn close(&self) {
        let mut ahead = lock(&self.ahead);
        ahead.over = true;
        ahead.waiting = None;
    }

    /// The one that waits, with its options.
    fn take(&self, program: &Path, arguments: &[String]) -> Option<Running> {
        let text = as_text(arguments)?;
        let mut ahead = lock(&self.ahead);
        let Waiting { mut running, done, .. } = ahead.waiting.take_if(|w| w.program == program)?;
        drop(done);
        // When it did not wait, the next one starts as usual.
        if running.has_ended() {
            return None;
        }
        running.child.stdin.take()?.write_all(text.as_bytes()).ok()?;
        ahead.taken += 1;
        Some(running)
    }
}

impl Drop for ProgramRunner {
    fn drop(&mut self) {
        self.close();
    }
}

fn lock(ahead: &Mutex<Ahead>) -> MutexGuard<'_, Ahead> {
    ahead.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Runner for ProgramRunner {
    fn prepare(&self, program: &Path) {
        let mut ahead = lock(&self.ahead);
        let is_there = ahead.waiting.as_mut().is_some_and(|w| w.program == program && !w.running.has_ended());
        if ahead.over || is_there {
            return;
        }
        ahead.waiting = None;
        // When it does not start, the next one starts as usual, and says what is wrong.
        let Ok(running) = Running::start(program, &WAITING) else { return };
        let done = Stop::new();
        ahead.waiting = Some(Waiting { program: program.to_owned(), running, done: Done(done.clone()) });

        let (all, longest) = (Arc::downgrade(&self.ahead), self.longest_wait);
        std::thread::spawn(move || {
            if done.wait(longest) {
                return;
            }
            let Some(all) = all.upgrade() else { return };
            let mut ahead = lock(&all);
            // It may have been taken in this very moment, with another one in its place.
            if !done.is_stopped() {
                ahead.waiting = None;
            }
        });
    }

    fn run(
        &self,
        program: &Path,
        arguments: &[String],
        on_output: Option<&dyn Fn(&str)>,
        stop: &Stop,
        keep_output: bool,
    ) -> Result<RunResult, Error> {
        stop.check()?;
        let mut running = match self.take(program, arguments) {
            Some(running) => running,
            None => Running::start(program, arguments).map_err(Error::Start)?,
        };
        drop(running.child.stdin.take());

        let (tell, said) = channel();
        // yt-dlp starts ffmpeg and Deno; they go with it.
        let (tree, stopped) = (running.tree.clone(), tell.clone());
        let _on_stop = stop.on_stop(move || {
            tree.kill();
            _ = stopped.send(Said::Stopped);
        });
        listen(running.child.stdout.take(), tell.clone(), Said::Output);
        listen(running.child.stderr.take(), tell, Said::Error);
        let result = gather(&said, on_output, keep_output);

        // Nobody waits for ever for a program that can't be ended.
        if stop.is_stopped() {
            running.wait_a_moment();
            return Err(Error::Stopped);
        }
        let (output, errors) = result?;
        let status = running.child.wait()?;
        running.tree.has_ended();
        // Stopped after it had closed its output: then it was killed.
        stop.check()?;
        Ok(RunResult { exit_code: exit_code(status), output, errors })
    }
}

enum Said {
    Output(Vec<u8>),
    Error(Vec<u8>),
    Stopped,
}

/// Reads one pipe on a thread of its own. An empty piece says that there is no more.
fn listen(pipe: Option<impl Read + Send + 'static>, tell: Sender<Said>, what: fn(Vec<u8>) -> Said) {
    std::thread::spawn(move || {
        let mut buffer = vec![0; 1 << 16];
        if let Some(mut pipe) = pipe {
            loop {
                match pipe.read(&mut buffer) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Ok(read) if read > 0 => {
                        if tell.send(what(buffer[..read].to_vec())).is_err() {
                            return;
                        }
                    }
                    _ => break,
                }
            }
        }
        _ = tell.send(what(Vec::new()));
    });
}

/// Everything the program says, until both pipes are closed or it is stopped.
fn gather(
    said: &Receiver<Said>,
    on_output: Option<&dyn Fn(&str)>,
    keep_output: bool,
) -> Result<(Vec<String>, Vec<String>), Error> {
    let (mut output, mut errors) = (Vec::new(), VecDeque::new());
    let mut bytes = 0;
    let mut output_line = |line: &str| {
        if keep_output {
            bytes += line.len();
            if bytes <= MOST_OUTPUT_BYTES {
                output.push(line.to_owned());
            }
        }
        if let Some(tell) = on_output {
            // A listener's mistake must not stop the download.
            _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tell(line)));
        }
    };
    let mut error_line = |line: &str| {
        if line.starts_with(WAITING_NOTE) {
            return;
        }
        if errors.len() >= MOST_LINES {
            errors.pop_front();
        }
        errors.push_back(line.to_owned());
    };

    let (mut of_output, mut of_errors) = (Lines::default(), Lines::default());
    let mut open = 2;
    while open > 0 {
        match said.recv() {
            Ok(Said::Output(piece)) if piece.is_empty() => {
                of_output.end(&mut output_line);
                open -= 1;
            }
            Ok(Said::Error(piece)) if piece.is_empty() => {
                of_errors.end(&mut error_line);
                open -= 1;
            }
            Ok(Said::Output(piece)) => of_output.add(&piece, &mut output_line),
            Ok(Said::Error(piece)) => of_errors.add(&piece, &mut error_line),
            Ok(Said::Stopped) | Err(_) => return Err(Error::Stopped),
        }
    }
    Ok((output, errors.into()))
}

/// Cuts what comes in pieces into lines. As in .NET, "\n", "\r\n" and "\r" alone all end one.
#[derive(Default)]
pub(crate) struct Lines {
    begun: Vec<u8>,
    after_return: bool,
}

impl Lines {
    pub(crate) fn add(&mut self, mut piece: &[u8], line: &mut dyn FnMut(&str)) {
        if self.after_return && piece.first() == Some(&b'\n') {
            piece = &piece[1..];
            self.after_return = false;
        }
        while let Some(end) = piece.iter().position(|b| matches!(b, b'\n' | b'\r')) {
            self.after_return = false;
            if self.begun.is_empty() {
                line(&String::from_utf8_lossy(&piece[..end]));
            } else {
                self.begun.extend_from_slice(&piece[..end]);
                line(&String::from_utf8_lossy(&self.begun));
                self.begun.clear();
            }
            let was_return = piece[end] == b'\r';
            piece = &piece[end + 1..];
            if was_return {
                match piece.first() {
                    Some(b'\n') => piece = &piece[1..],
                    Some(_) => {}
                    None => self.after_return = true,
                }
            }
        }
        if !piece.is_empty() {
            self.after_return = false;
            self.begun.extend_from_slice(piece);
        }
    }

    pub(crate) fn end(&mut self, line: &mut dyn FnMut(&str)) {
        if !self.begun.is_empty() {
            line(&String::from_utf8_lossy(&self.begun));
            self.begun.clear();
        }
    }
}

/// A program that was started, and everything it starts.
struct Running {
    child: Child,
    tree: Arc<Tree>,
}

impl Running {
    fn start(program: &Path, arguments: &[impl AsRef<OsStr>]) -> io::Result<Self> {
        let mut start = Command::new(program);
        // Each argument on its own: no shell reads them, so quotes, spaces and ampersands in a link mean nothing.
        start.args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(folder) = program.parent().filter(|f| !f.as_os_str().is_empty()) {
            start.current_dir(folder);
        }
        start.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1").env("NO_COLOR", "1");
        // Deno must not look for a newer version of itself or tell anyone that it ran.
        start.env("DENO_NO_UPDATE_CHECK", "1").env("DENO_NO_PROMPT", "1");
        // The FFmpeg for Linux and macOS does not know where the certificates are, and refuses every https link
        // without them.
        if std::env::var_os("SSL_CERT_FILE").is_none()
            && let Some(certificates) = certificates()
        {
            start.env("SSL_CERT_FILE", certificates);
        }
        let (child, tree) = Tree::start(&mut start)?;
        Ok(Self { child, tree: Arc::new(tree) })
    }

    fn has_ended(&mut self) -> bool {
        let ended = !matches!(self.child.try_wait(), Ok(None));
        if ended {
            self.tree.has_ended();
        }
        ended
    }

    fn wait_a_moment(&mut self) {
        let start = Instant::now();
        while !self.has_ended() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Only one that was not waited for: it was not needed, or can't be ended.
        if !self.has_ended() {
            self.tree.kill();
            self.wait_a_moment();
        }
    }
}

fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(-1)
}

/// The certificates this computer trusts: Debian and Arch, Fedora, openSUSE, Alpine and macOS keep them in different
/// places. None on Windows, where programs ask the system.
pub fn certificates() -> Option<&'static str> {
    const PLACES: [&str; 4] = [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/ca-bundle.pem",
        "/etc/ssl/cert.pem",
    ];
    if cfg!(windows) { None } else { PLACES.into_iter().find(|p| Path::new(p).is_file()) }
}

/// The same options for a yt-dlp that is waiting, or None when they are not for one.
pub(crate) fn as_text(arguments: &[String]) -> Option<String> {
    // Only what ends with a link. In a file of settings "--" would also hide what comes behind it, and a link with http
    // in front is never an option.
    let [_, .., before, last] = arguments else { return None };
    let is_link = last.get(..4).is_some_and(|start| start.eq_ignore_ascii_case("http"));
    if !(before == "--load-info-json" || before == "--" && is_link) {
        return None;
    }
    let mut text = String::new();
    for (i, argument) in arguments.iter().enumerate() {
        if i == arguments.len() - 2 && argument == "--" {
            continue;
        }
        if argument.contains('\0') {
            return None;
        }
        // As Python's shlex.quote writes it: nothing means anything between single quotes.
        text += &format!("'{}'\n", argument.replace('\'', "'\"'\"'"));
    }
    Some(text)
}
