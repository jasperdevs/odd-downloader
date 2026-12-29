//! Between the command line and a window that is open. The window has the list and the settings in its memory, so it has
//! to change them itself. Only the same person on the same computer can use it.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix as here;
#[cfg(windows)]
use windows as here;

use crate::{QueueAnswer, QueueRequest, system};
use here::{Door, Pipe};
use odd_base::json;
use odd_tools::{Error, Stop, app_folders};
use sha2::{Digest, Sha256};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::{Duration, Instant};

const MOST_BYTES: usize = 32 * 1024 * 1024;
const LONGEST: Duration = Duration::from_secs(10);

/// The way to the window that uses the same data. An older OddDownloader on the other side understands it too.
#[derive(Debug, Clone)]
pub struct WindowLine {
    name: String,
}

/// As long as somebody has this, a window is open.
pub struct OpenWindow {
    _held: here::Held,
}

impl Default for WindowLine {
    fn default() -> Self {
        Self::new(app_folders::data())
    }
}

impl WindowLine {
    /// The same for all programs that use the same data.
    pub fn new(data_folder: &Path) -> Self {
        let whole = Sha256::digest(format!("{}|{}", system::user_name(), data_folder.display()));
        let letters: String = whole[..8].iter().map(|byte| format!("{byte:02x}")).collect();
        Self { name: format!("OddDownloader-{letters}") }
    }

    /// Of the pipe for a second start of the window, and the start of the other names.
    pub fn name(&self) -> &str {
        &self.name
    }

    fn pipe_name(&self) -> String {
        format!("{}-ask", self.name)
    }

    pub fn is_open(&self) -> bool {
        here::is_held(&self.name)
    }

    /// Says that this program is the window. None when there is another one.
    pub fn open(&self) -> io::Result<Option<OpenWindow>> {
        Ok(here::hold(&self.name)?.map(|held| OpenWindow { _held: held }))
    }

    /// Asks the window. None when none is open. An [`Error::Io`] when it does not answer.
    pub fn ask(&self, request: &QueueRequest, stop: &Stop) -> Result<Option<QueueAnswer>, Error> {
        if !self.is_open() {
            return Ok(None);
        }
        let until = Instant::now() + LONGEST;
        let ask = || -> Result<QueueAnswer, Error> {
            let mut pipe = Pipe::connect(&self.pipe_name(), until, stop)?;
            write(&mut pipe, request, until, stop)?;
            read(&mut pipe, until, stop)
        };
        match ask() {
            Ok(answer) => Ok(Some(answer)),
            Err(Error::Stopped) => Err(Error::Stopped),
            Err(_) => {
                let what = "The window of OddDownloader is open, but does not answer. Close it, then try again.";
                Err(Error::Io(io::Error::other(what)))
            }
        }
    }

    /// Answers until it is stopped, on this thread. `trouble` hears why something was not understood, for the log.
    pub fn listen(&self, answer: &dyn Fn(QueueRequest) -> QueueAnswer, trouble: &dyn Fn(&str), stop: &Stop) {
        let mut door = Door::new(&self.pipe_name());
        while !stop.is_stopped() {
            match self.answer_one(&mut door, answer, stop) {
                Ok(()) | Err(Error::Stopped) => {}
                // Whoever asked has waited too long, or says nothing.
                Err(Error::Io(e)) if e.kind() == io::ErrorKind::TimedOut => {}
                Err(e) => {
                    trouble(&e.to_string());
                    stop.wait(Duration::from_millis(500));
                }
            }
        }
    }

    fn answer_one(
        &self,
        door: &mut Door,
        answer: &dyn Fn(QueueRequest) -> QueueAnswer,
        stop: &Stop,
    ) -> Result<(), Error> {
        let mut pipe = door.wait(stop)?;
        let until = Instant::now() + LONGEST;
        let request = read(&mut pipe, until, stop)?;
        let answer = catch_unwind(AssertUnwindSafe(|| answer(request)));
        let answer = answer.map_err(|_| io::Error::other("The answer broke off."))?;
        write(&mut pipe, &answer, until, stop)?;
        // The other side closes when it has read all of it. Closing first could cut it off.
        pipe.read(&mut [0], until, stop)?;
        Ok(())
    }
}

/// The length in four bytes, and then the JSON.
fn write(to: &mut Pipe, what: &impl serde::Serialize, until: Instant, stop: &Stop) -> Result<(), Error> {
    let text = json::to_string(what).map_err(io::Error::from)?;
    let length = i32::try_from(text.len()).map_err(io::Error::other)?;
    to.write_all(&length.to_le_bytes(), until, stop)?;
    to.write_all(text.as_bytes(), until, stop)
}

fn read<T: serde::de::DeserializeOwned>(from: &mut Pipe, until: Instant, stop: &Stop) -> Result<T, Error> {
    let mut length = [0; 4];
    read_all(from, &mut length, until, stop)?;
    let length = usize::try_from(i32::from_le_bytes(length)).ok().filter(|length| *length <= MOST_BYTES);
    let mut all = vec![0; length.ok_or_else(|| io::Error::other("Too long."))?];
    read_all(from, &mut all, until, stop)?;
    Ok(serde_json::from_slice(&all).map_err(io::Error::from)?)
}

fn read_all(from: &mut Pipe, to: &mut [u8], until: Instant, stop: &Stop) -> Result<(), Error> {
    let mut done = 0;
    while done < to.len() {
        match from.read(&mut to[done..], until, stop)? {
            0 => return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into()),
            read => done += read,
        }
    }
    Ok(())
}
