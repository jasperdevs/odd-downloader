use std::borrow::Cow;

use crate::stop::Stopped;
use crate::{Run, text};

/// One option, written the way the help shows it.
///
/// `--json` stands alone, `--split SIZE` takes a value, `--sort name|size` one of these, `--only PATH...` can be given
/// more than once, and `-o, --output PATH` also has a short form. What it does is a few words, starting small and
/// without a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opt {
    pub text: &'static str,
    pub about: &'static str,
    /// The long name, such as `--output`.
    pub name: &'static str,
    pub short: Option<&'static str>,
    value: Option<&'static str>,
    pub many: bool,
}

impl Opt {
    // The names that are the same in every app, see design/command-line.md of OddSuite.
    pub const OUTPUT: Opt = Opt::new("-o, --output PATH", "where the result goes. - writes to a pipe");
    pub const JSON: Opt = Opt::new("--json", "write the result as JSON, one object on each line");
    pub const QUIET: Opt = Opt::new("--quiet", "no progress and no notes, only results and errors");
    pub const YES: Opt = Opt::new("--yes", "don't ask, the answer is yes");
    pub const DRY_RUN: Opt = Opt::new("--dry-run", "show what would happen, and change nothing");
    pub const FILES_FROM: Opt =
        Opt::new("--files-from FILE", "take the names from this file, one on each line. - reads a pipe");
    pub(crate) const HELP: Opt = Opt::new("-h, --help", "show how it works");

    /// Panics when the text is no option. In a `const` that is already an error while building.
    pub const fn new(text: &'static str, about: &'static str) -> Opt {
        let bytes = text.as_bytes();
        let (mut name, mut short) = (text, None);
        if bytes.len() > 4 && bytes[0] == b'-' && bytes[2] == b',' && bytes[3] == b' ' {
            assert!(bytes[1].is_ascii_alphanumeric() || bytes[1] == b'_', "This is no option.");
            short = Some(text.split_at(2).0);
            name = text.split_at(4).1;
        }
        let bytes = name.as_bytes();
        let mut end = 0;
        while end < bytes.len() && bytes[end] != b' ' {
            let fits = match end {
                0 | 1 => bytes[end] == b'-',
                2 => bytes[end].is_ascii_lowercase(),
                _ => bytes[end].is_ascii_lowercase() || bytes[end].is_ascii_digit() || bytes[end] == b'-',
            };
            assert!(fits, "This is no option.");
            end += 1;
        }
        assert!(end > 3, "This is no option.");
        let (name, rest) = name.split_at(end);
        let (mut value, mut many) = (None, false);
        if !rest.is_empty() {
            let bytes = rest.as_bytes();
            let mut end = 1;
            while end < bytes.len() && bytes[end] != b' ' && bytes[end] != b'.' {
                end += 1;
            }
            many = bytes.len() == end + 3 && bytes[end] == b'.' && bytes[end + 1] == b'.' && bytes[end + 2] == b'.';
            assert!(end > 1 && (many || end == bytes.len()), "This is no option.");
            value = Some(rest.split_at(end).0.split_at(1).1);
        }
        Opt { text, about, name, short, value, many }
    }

    /// The same option with other words about it.
    pub const fn about(self, about: &'static str) -> Opt {
        Opt { about, ..self }
    }

    pub const fn has_value(&self) -> bool {
        self.value.is_some()
    }

    /// What it can be, when that is a short list. Else nothing.
    pub fn choices(&self) -> impl DoubleEndedIterator<Item = &'static str> + Clone {
        self.value.filter(|value| value.contains('|')).unwrap_or("").split('|').filter(|_| self.has_choices())
    }

    pub(crate) fn has_choices(&self) -> bool {
        self.value.is_some_and(|value| value.contains('|'))
    }
}

type Work = dyn Fn(&Run) -> Result<(), Error> + Send + Sync;

/// One thing the program does. The help, the completions, and COMMANDS.md are made from it.
pub struct Command {
    text: &'static str,
    pub about: &'static str,
    pub options: Vec<Opt>,
    pub examples: Vec<Cow<'static, str>>,
    pub also: &'static [&'static str],
    takes_dashes: bool,
    work: Box<Work>,
}

impl Command {
    /// The text is its name and what follows: `pack FILE...`, `rename ARCHIVE PATH NAME`, `history [ID]`. About it is one
    /// sentence, starting with a verb: "Packs files and folders." The work uses [`Run::fail`] for what doesn't work, and
    /// goes on with the rest.
    pub fn new(
        text: &'static str,
        about: &'static str,
        work: impl Fn(&Run) -> Result<(), Error> + Send + Sync + 'static,
    ) -> Command {
        let work = Box::new(work);
        Command { text, about, options: Vec::new(), examples: Vec::new(), also: &[], takes_dashes: false, work }
    }

    pub fn options(mut self, all: impl IntoIterator<Item = Opt>) -> Self {
        self.options.extend(all);
        self
    }

    /// At least one. Without the name of the program: "pack holiday -o holiday.zip". Only behind a pipe it is written
    /// out: "dir | oddzip list -".
    pub fn examples<T: Into<Cow<'static, str>>>(mut self, all: impl IntoIterator<Item = T>) -> Self {
        self.examples.extend(all.into_iter().map(Into::into));
        self
    }

    /// Other names that work too, such as old ones. The help doesn't show them.
    pub fn also(mut self, names: &'static [&'static str]) -> Self {
        self.also = names;
        self
    }

    /// For a search: a word such as -draft that is no option is a part of what is searched.
    pub fn takes_dashes(mut self) -> Self {
        self.takes_dashes = true;
        self
    }

    pub fn name(&self) -> &'static str {
        self.text.split(' ').next().unwrap_or("")
    }

    /// What follows its name.
    pub fn words(&self) -> &'static str {
        self.text.split_once(' ').map_or("", |(_, words)| words)
    }

    pub fn is(&self, name: &str) -> bool {
        self.name() == name || self.also.contains(&name)
    }

    pub(crate) fn work(&self, run: &Run) -> Result<(), Error> {
        (self.work)(run)
    }

    pub(crate) fn takes(&self, word: &str) -> bool {
        self.takes_dashes && !word.starts_with("--")
    }

    /// Its options, and the help.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Opt> + Clone {
        self.options.iter().chain(std::iter::once(&Opt::HELP))
    }

    /// Says what is missing or too much. The names in capitals are its words.
    pub(crate) fn check(&self, given: &[String], has_files_from: bool) -> Result<(), Error> {
        let wanted = self.text.split(' ').skip(1);
        let mut needed = wanted.clone().filter(|word| !word.starts_with('['));
        let count = needed.clone().count();
        if given.len() < count && !(has_files_from && given.len() == count - 1) {
            let word = needed.nth(given.len()).unwrap_or("");
            return Err(Error::mistake(format!("{} is missing.", word.trim_end_matches('.'))));
        }
        match given.get(wanted.clone().count()) {
            Some(more) if !wanted.clone().any(|word| word.trim_end_matches(']').ends_with("...")) => {
                Err(Error::mistake(format!("\"{more}\" is too much.")))
            }
            _ => Ok(()),
        }
    }
}

/// How a command ends when it isn't done. Every other error becomes one of these with `?`.
#[derive(Debug)]
pub enum Error {
    /// The command makes no sense. The message tells the person what to change. It ends with 2.
    Mistake(String),
    /// Nobody said yes. It ends with 3.
    Refused(String),
    /// Ctrl+C. It ends with 130.
    Stopped,
    /// Something did not work, and nothing else can be done. It ends with 1.
    Other(Box<dyn std::error::Error + Send + Sync>),
}

impl Error {
    pub fn mistake(message: impl Into<String>) -> Error {
        Error::Mistake(message.into())
    }

    pub fn refused(message: impl Into<String>) -> Error {
        Error::Refused(message.into())
    }
}

// Error itself is no std::error::Error, else this would not be allowed.
impl<E: std::error::Error + Send + Sync + 'static> From<E> for Error {
    fn from(error: E) -> Error {
        let error: Box<dyn std::error::Error + Send + Sync> = Box::new(error);
        // One that came through a reader is inside of an io::Error.
        let inner = error.downcast_ref::<std::io::Error>().and_then(|error| error.get_ref());
        if error.is::<Stopped>() || inner.is_some_and(|inner| inner.is::<Stopped>()) {
            Error::Stopped
        } else {
            Error::Other(error)
        }
    }
}

/// What was probably meant: one or two letters away.
pub fn guess<'a>(typed: &str, known: impl Iterator<Item = &'a str>) -> String {
    let typed_units: Vec<u16> = typed.encode_utf16().collect();
    match known.map(|name| (distance(&typed_units, name), name)).min_by_key(|(far, _)| *far) {
        Some((far, name)) if far <= 2 && far < text::length(typed.trim_start_matches('-')) => {
            format!(" Did you mean {name}?")
        }
        _ => String::new(),
    }
}

fn distance(a: &[u16], b: &str) -> usize {
    let b: Vec<u16> = b.encode_utf16().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, letter) in a.iter().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for j in 1..row.len() {
            let next = (row[j].min(row[j - 1]) + 1).min(corner + usize::from(*letter != b[j - 1]));
            corner = std::mem::replace(&mut row[j], next);
        }
    }
    row[b.len()]
}
