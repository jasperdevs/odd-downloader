use std::borrow::Cow;
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io::{Read, Write};
use std::path::MAIN_SEPARATOR;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::command::guess;
use crate::stop::lock;
use crate::terminal::Output;
use crate::text::{length, same, spaces};
use crate::{Command, CommandLine, Error, Opt, Stop, Terminal, files, json, text};

/// What a command has while it works: what was typed, and the ways to answer. Several threads can use it at once.
pub struct Run<'a> {
    program: &'a CommandLine,
    command: &'a Command,
    terminal: &'a Terminal,
    given: Vec<(&'static str, Vec<String>)>,
    words: Vec<String>,
    failed: AtomicBool,
    /// Whoever writes a line holds it, so that none lands inside of another.
    progress: Mutex<Progress>,
}

#[derive(Default)]
struct Progress {
    shown: Option<Instant>,
    length: usize,
}

impl<'a> Run<'a> {
    pub(crate) fn new(program: &'a CommandLine, command: &'a Command, terminal: &'a Terminal) -> Run<'a> {
        Run {
            program,
            command,
            terminal,
            given: Vec::new(),
            words: Vec::new(),
            failed: AtomicBool::new(false),
            progress: Mutex::default(),
        }
    }

    pub fn program(&self) -> &'a CommandLine {
        self.program
    }

    /// What was typed behind the command and is no option.
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// Set by Ctrl+C. Give it to everything that takes long, and clean up when it stops.
    pub fn stop(&self) -> &'a Stop {
        self.terminal.stop()
    }

    /// Whether colors are welcome: only in a terminal, and only without NO_COLOR.
    pub fn color(&self) -> bool {
        !self.terminal.out_is_pipe && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
    }

    pub(crate) fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    /// Sorts what was typed. False when it asks for help.
    pub(crate) fn read(&mut self, typed: &[String]) -> Result<bool, Error> {
        let mut typed = typed.iter();
        while let Some(word) = typed.next() {
            if word == "--" {
                self.words.extend(typed.by_ref().cloned());
                break;
            }
            if word.len() < 2 || !word.starts_with('-') {
                self.words.push(word.clone());
                continue;
            }
            let (name, behind) = match word.split_once('=') {
                Some((name, value)) if word.starts_with("--") => (name, Some(value)),
                _ => (word.as_str(), None),
            };
            let Some(option) = self.command.all().find(|o| o.name == name || o.short == Some(name)) else {
                if self.command.takes(word) {
                    self.words.push(word.clone());
                    continue;
                }
                let guess = guess(name, self.command.all().map(|o| o.name));
                return Err(Error::Mistake(format!("There is no option {name}.{guess}")));
            };
            if *option == Opt::HELP {
                return Ok(false);
            }
            let name = option.name;
            let place = self.given.iter().position(|(given, _)| *given == name);
            if place.is_some() && !option.many && option.has_value() {
                return Err(Error::Mistake(format!("{name} is there twice.")));
            }
            let place = place.unwrap_or_else(|| {
                self.given.push((name, Vec::new()));
                self.given.len() - 1
            });
            if !option.has_value() {
                if behind.is_some() {
                    return Err(Error::Mistake(format!("{name} takes no value.")));
                }
                continue;
            }
            let value = match behind {
                Some(value) => Some(value),
                None => typed.next().map(String::as_str).filter(|value| self.command.all().all(|o| o.name != *value)),
            };
            let Some(value) = value.filter(|value| !value.is_empty()) else {
                return Err(Error::Mistake(format!("{name} needs something after it: {}.", option.text)));
            };
            let value = if option.has_choices() { choose(option, value)? } else { value };
            self.given[place].1.push(value.to_owned());
        }
        self.command.check(&self.words, self.has_option(&Opt::FILES_FROM))?;
        Ok(true)
    }

    /// Only for an option of this command. Asking for another one is a bug, and panics.
    fn given(&self, name: &str) -> Option<&[String]> {
        let command = self.command;
        assert!(
            command.all().any(|option| option.name == name),
            "The command {} doesn't list {name} in its options.",
            command.name()
        );
        self.given_any(name)
    }

    fn given_any(&self, name: &str) -> Option<&[String]> {
        self.given.iter().find(|(given, _)| *given == name).map(|(_, values)| values.as_slice())
    }

    /// The same for one that not every command has. Then it is false.
    pub fn has_option(&self, option: &Opt) -> bool {
        self.given_any(option.name).is_some()
    }

    pub fn has(&self, name: &str) -> bool {
        self.given(name).is_some()
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.given(name)?.first().map(String::as_str)
    }

    pub fn values(&self, name: &str) -> &[String] {
        self.given(name).unwrap_or_default()
    }

    pub fn number(&self, name: &str, from: i32, to: i32) -> Result<Option<i32>, Error> {
        let Some(text) = self.value(name) else { return Ok(None) };
        match text.parse() {
            Ok(number) if (from..=to).contains(&number) => Ok(Some(number)),
            _ => Err(Error::Mistake(format!("{name} needs a number from {from} to {to}, not \"{text}\"."))),
        }
    }

    /// Bytes, from `10MB`, `1.5 GB`, `500K`, or a plain number. 1 KB is 1000 here, and 1 KiB 1024.
    pub fn size(&self, name: &str) -> Result<Option<i64>, Error> {
        let Some(text) = self.value(name) else { return Ok(None) };
        match size(text) {
            // As in C#, a part of a byte is left out.
            Some(bytes) if (1.0..=1e18).contains(&bytes) => Ok(Some(bytes as i64)),
            _ => Err(Error::Mistake(format!("{name} needs a size such as 10MB, not \"{text}\"."))),
        }
    }

    /// The files and folders among the words, from `skip` on, and those of --files-from. Finds what * and ? stand for,
    /// because the terminals of Windows leave that to the program. "-" stays "-".
    pub fn files(&self, skip: usize) -> Result<Vec<String>, Error> {
        let listed = match self.given_any(Opt::FILES_FROM.name) {
            Some([from]) if from == "-" => self.terminal.read_all()?,
            Some([from]) => {
                let mut bytes = Vec::new();
                files::open(from)?.read_to_end(&mut bytes)?;
                text::decode(&bytes)
            }
            _ => String::new(),
        };
        let words = self.words.iter().skip(skip).map(String::as_str);
        let mut all = Vec::new();
        for name in words.chain(text::lines(&listed).filter(|line| !line.is_empty())) {
            if name == "-" || !name.contains(['*', '?']) || files::exists(name) {
                all.push(name.to_owned());
                continue;
            }
            let found = files::matches(name)?;
            if found.is_empty() {
                self.fail(name, "Nothing fits.");
            }
            all.extend(found);
        }
        Ok(all)
    }

    /// Opens a file to read it, or the pipe for "-".
    pub fn open_read(&self, path: &str) -> std::io::Result<Box<dyn Read + Send>> {
        Ok(if path == "-" { self.terminal.open_in() } else { Box::new(files::open(path)?) })
    }

    /// Writes a file, or to the pipe for "-". It gets its name only when it is whole, so nothing half-made stays behind.
    /// Asks before it replaces one.
    pub fn save(&self, path: &str, write: impl FnOnce(&mut Output) -> Result<(), Error>) -> Result<(), Error> {
        if path == "-" {
            if !self.terminal.out_is_pipe {
                return Err(Error::mistake("- writes to a pipe or a file, not into the terminal."));
            }
            let mut pipe = self.terminal.open_out();
            let done = write(&mut pipe);
            let flushed = pipe.flush();
            done?;
            return Ok(flushed?);
        }
        let path = files::full_path(path)?;
        if files::exists(&path) {
            self.confirm(&format!("Replace {path}?"))?;
        }
        // All in front of the last separator, and what is behind it.
        let (folder, name) = path.rsplit_once(std::path::is_separator).unwrap_or(("", &path));
        let part = HalfMade(format!("{folder}{MAIN_SEPARATOR}.{name}.{}.part", random_name()));
        let mut file = Output::file(files::create(&part.0)?);
        write(&mut file)?;
        file.flush()?;
        drop(file);
        self.stop().check()?;
        files::rename(&part.0, &path)?;
        Ok(())
    }

    /// For results, and for nothing else. Other programs read it.
    pub fn write_line(&self, text: &str) {
        self.terminal.write_line(text);
    }

    /// One result: a line of JSON with --json, else a line for people.
    pub fn result<T: Serialize>(&self, result: &T, text: impl FnOnce(&T) -> String) -> Result<(), Error> {
        let line = if self.has_option(&Opt::JSON) { json::line(result)? } else { text(result) };
        let mut progress = lock(&self.progress);
        self.clear(&mut progress);
        self.write_line(&line);
        Ok(())
    }

    /// Something worth knowing that is no result. Not with --quiet.
    pub fn note(&self, text: &str) {
        if !self.has_option(&Opt::QUIET) {
            self.say(text);
        }
    }

    /// This one didn't work. The others go on, and the program ends with 1.
    pub fn fail(&self, what: &str, why: &str) {
        self.failed.store(true, Ordering::Relaxed);
        self.say(&format!("{}: {what}: {why}", self.program.name));
    }

    fn say(&self, text: &str) {
        let mut progress = lock(&self.progress);
        self.clear(&mut progress);
        self.terminal.say(text);
    }

    /// Asks, and goes on only after yes. Without a terminal nobody could answer, so there it needs --yes. A command that
    /// can ask has [`Opt::YES`] in its options.
    pub fn confirm(&self, question: &str) -> Result<(), Error> {
        if self.has(Opt::YES.name) {
            return Ok(());
        }
        if self.terminal.in_is_pipe || self.terminal.error_is_pipe {
            return Err(Error::Refused(format!("{question} Add --yes if you want that. Nothing was changed.")));
        }
        {
            let mut progress = lock(&self.progress);
            self.clear(&mut progress);
            self.terminal.say_unfinished(&format!("{question} [y/N] "));
        }
        let answer = self.terminal.read_line()?.unwrap_or_default();
        self.stop().check()?;
        let answer = answer.trim();
        if answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes") {
            Ok(())
        } else {
            Err(Error::refused("Nothing was changed."))
        }
    }

    /// How far it is, in one line that goes away again. Only in a terminal, at most 10 times a second.
    pub fn progress(&self, done: i64, total: i64, what: &str) {
        if self.terminal.error_is_pipe || self.has_option(&Opt::QUIET) {
            return;
        }
        let mut progress = lock(&self.progress);
        if progress.shown.is_some_and(|shown| shown.elapsed() < Duration::from_millis(100)) {
            return;
        }
        progress.shown = Some(Instant::now());
        let mut line = Cow::Borrowed(what);
        if total > 0 {
            line = Cow::Owned(format!("{:3} %  {what}", (done.wrapping_mul(100) / total).clamp(0, 100)));
        }
        let (mut size, width) = (length(&line), self.terminal.width());
        if size >= width {
            let units: Vec<u16> = line.encode_utf16().take(width - 1).collect();
            (size, line) = (units.len(), Cow::Owned(String::from_utf16_lossy(&units)));
        }
        self.terminal.say_unfinished(&format!("\r{line}{}", spaces(progress.length.saturating_sub(size))));
        progress.length = size;
    }

    pub(crate) fn end_progress(&self) {
        self.clear(&mut lock(&self.progress));
    }

    fn clear(&self, progress: &mut Progress) {
        if progress.length > 0 {
            self.terminal.say_unfinished(&format!("\r{}\r", spaces(progress.length)));
            progress.length = 0;
        }
    }
}

impl Drop for Run<'_> {
    /// Also after a panic.
    fn drop(&mut self) {
        self.end_progress();
    }
}

/// What was not finished is gone, however it ended.
struct HalfMade(String);

impl Drop for HalfMade {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// Nobody else has it. That is all it has to be.
fn random_name() -> String {
    let part = || RandomState::new().hash_one((std::process::id(), Instant::now()));
    format!("{:016x}{:016x}", part(), part())
}

fn choose(option: &Opt, value: &str) -> Result<&'static str, Error> {
    let mut choices = option.choices();
    choices.clone().find(|choice| same(choice, value)).ok_or_else(|| {
        let last = choices.next_back().unwrap_or_default();
        let others = choices.collect::<Vec<_>>().join(", ");
        Error::Mistake(format!("{} can be {others} or {last}, not \"{value}\".", option.name))
    })
}

/// `^([0-9]+(\.[0-9]+)?) ?([KMGT]?)(I?)B?$`, large or small.
fn size(text: &str) -> Option<f64> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let end = text.find(|letter: char| !letter.is_ascii_digit() && letter != '.').unwrap_or(text.len());
    let (number, unit) = text.split_at(end);
    if !number.starts_with(|c: char| c.is_ascii_digit()) || !number.ends_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut unit = unit.strip_prefix(' ').unwrap_or(unit).to_ascii_uppercase();
    if unit.ends_with('B') {
        unit.pop();
    }
    let step: f64 = if unit.ends_with('I') { 1024.0 } else { 1000.0 };
    let power = match unit.strip_suffix('I').unwrap_or(&unit) {
        "" => 0,
        "K" => 1,
        "M" => 2,
        "G" => 3,
        "T" => 4,
        _ => return None,
    };
    // Two points are no number.
    Some(number.parse::<f64>().ok()? * step.powi(power))
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn sizes_have_one_form() {
        for (text, bytes) in [("7", 7.0), ("7 b", 7.0), ("1.5GiB", 1_610_612_736.0), ("2 t", 2e12), ("10IB", 10.0)] {
            assert_eq!(size(text), Some(bytes), "{text}");
        }
        for text in ["", "MB", ".5", "5.", "1.2.3", "1  K", "1 KK", "-1", "1e3", "1 KBB", "1,5", "５"] {
            assert_eq!(size(text), None, "{text}");
        }
    }
}
