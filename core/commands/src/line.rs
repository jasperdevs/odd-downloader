use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::command::guess;
use crate::{Command, Error, Run, Terminal, completions, files, help};

type Explain = dyn Fn(&(dyn std::error::Error + 'static)) -> Option<String> + Send + Sync;
type IsStop = dyn Fn(&(dyn std::error::Error + 'static)) -> bool + Send + Sync;

enum Usual {
    None,
    Listed(usize),
    Own(Command),
}

/// A program for the terminal: its commands, and everything that is the same in every Odd app.
pub struct CommandLine {
    pub name: &'static str,
    pub about: &'static str,
    pub version: String,
    commands: Vec<Command>,
    usual: Usual,
    explain: Box<Explain>,
    is_stop: Box<IsStop>,
}

/// What was typed behind the name of the program.
pub fn typed() -> Vec<String> {
    std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect()
}

impl CommandLine {
    /// The name is what people type: `oddzip`. Behind it, about makes a sentence: "opens and makes archives." The
    /// commands are in the order of the help, the most important one first.
    pub fn new(name: &'static str, about: &'static str, commands: impl IntoIterator<Item = Command>) -> CommandLine {
        let mut commands: Vec<Command> = commands.into_iter().collect();
        commands.push(completions_command(name));
        let (usual, version) = (Usual::None, String::new());
        CommandLine { name, about, version, commands, usual, explain: Box::new(|_| None), is_stop: Box::new(|_| false) }
    }

    /// The command that runs when the first word is no command, so that `oddconverter photo.heic --to jpg` works. Panics
    /// when none has this name.
    pub fn usual(mut self, name: &str) -> Self {
        let place = self.commands.iter().position(|command| command.name() == name);
        self.usual = Usual::Listed(place.unwrap_or_else(|| panic!("There is no command {name}.")));
        self
    }

    /// The same, for one that has no name of its own in the help.
    pub fn usual_apart(mut self, command: Command) -> Self {
        self.usual = Usual::Own(command);
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    /// Words for errors of the app's own engine. None for those that are a bug.
    pub fn explain(
        mut self,
        words: impl Fn(&(dyn std::error::Error + 'static)) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.explain = Box::new(words);
        self
    }

    /// Which errors of the app's own engine mean that it was stopped. They end with 130 after Ctrl+C.
    pub fn stops_with(
        mut self,
        is_stop: impl Fn(&(dyn std::error::Error + 'static)) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.is_stop = Box::new(is_stop);
        self
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    pub fn usual_command(&self) -> Option<&Command> {
        match &self.usual {
            Usual::None => None,
            Usual::Listed(place) => self.commands.get(*place),
            Usual::Own(command) => Some(command),
        }
    }

    /// All commands, and the usual one when it isn't among them.
    pub(crate) fn every(&self) -> impl Iterator<Item = &Command> + Clone {
        let own = if let Usual::Own(command) = &self.usual { Some(command) } else { None };
        self.commands.iter().chain(own)
    }

    /// Runs what was typed in the real terminal, and gives the exit code: 0 done, 1 not or not all of it, 2 the command
    /// is wrong, 3 nobody said yes, 130 stopped.
    pub fn run(&self, typed: &[String]) -> u8 {
        self.run_in(typed, &Terminal::new())
    }

    /// The same in a terminal that somebody made. To stop it from outside, stop [`Terminal::stop`].
    pub fn run_in(&self, typed: &[String], terminal: &Terminal) -> u8 {
        let mut command = self.usual_command();
        // A panic is a bug, and has said so already. It ends like every other error.
        let ended = catch_unwind(AssertUnwindSafe(|| self.go(typed, terminal, &mut command)));
        let code = match ended {
            Ok(Ok(code)) => code,
            Ok(Err(error)) => self.say(error, command, terminal),
            Err(_) => 1,
        };
        match terminal.finish() {
            Some(error) => {
                terminal.say(&format!("{}: {}", self.name, files::words(&error)));
                1
            }
            None => code,
        }
    }

    fn go<'a>(
        &'a self,
        typed: &[String],
        terminal: &'a Terminal,
        command: &mut Option<&'a Command>,
    ) -> Result<u8, Error> {
        let mut words = typed;
        match typed.first().map(String::as_str) {
            None if command.is_some() && terminal.in_is_pipe => {}
            None => {
                terminal.write_line(&help::all(self, terminal.width()));
                return Ok(2);
            }
            Some("--version" | "version") => {
                terminal.write_line(&format!("{} {}", self.name, self.version));
                return Ok(0);
            }
            Some("help" | "--help" | "-h" | "/?") => {
                let text = match typed.get(1) {
                    Some(name) => help::one(self, self.find(name)?, terminal.width()),
                    None => help::all(self, terminal.width()),
                };
                terminal.write_line(&text);
                return Ok(0);
            }
            Some(first) => {
                if let Some(found) = self.commands.iter().find(|command| command.is(first)) {
                    *command = Some(found);
                    words = &typed[1..];
                } else if command.is_none() {
                    *command = Some(self.find(first)?);
                }
            }
        }
        let Some(command) = *command else { return Ok(2) };
        let mut run = Run::new(self, command, terminal);
        if !run.read(words)? {
            terminal.write_line(&help::one(self, command, terminal.width()));
            return Ok(0);
        }
        let ended = command.work(&run);
        run.end_progress();
        ended?;
        terminal.stop().check()?;
        Ok(if run.has_failed() { 1 } else { 0 })
    }

    fn say(&self, error: Error, command: Option<&Command>, terminal: &Terminal) -> u8 {
        let name = self.name;
        let stopped = terminal.stop().is_stopped();
        match error {
            Error::Mistake(message) => {
                terminal.say(&format!("{name}: {message}"));
                let usual = self.usual_command();
                let which = command.filter(|command| !usual.is_some_and(|usual| std::ptr::eq(usual, *command)));
                let which = which.map_or(String::new(), |command| format!(" {}", command.name()));
                terminal.say(&format!("See: {name}{which} --help"));
                2
            }
            Error::Refused(message) => {
                terminal.say(&format!("{name}: {message}"));
                3
            }
            Error::Stopped if stopped => self.stopped(terminal),
            Error::Other(error) if stopped && (self.is_stop)(error.as_ref()) => self.stopped(terminal),
            Error::Stopped => self.other(&crate::Stopped, terminal),
            Error::Other(error) => self.other(error.as_ref(), terminal),
        }
    }

    fn stopped(&self, terminal: &Terminal) -> u8 {
        terminal.say(&format!("{}: Stopped.", self.name));
        130
    }

    fn other(&self, error: &(dyn std::error::Error + 'static), terminal: &Terminal) -> u8 {
        // What isn't about files and has no words is a bug. Then all of it helps whoever fixes it.
        let words = (self.explain)(error)
            .or_else(|| error.downcast_ref::<io::Error>().map(files::words))
            .unwrap_or_else(|| format!("{error} ({error:?})"));
        terminal.say(&format!("{}: {words}", self.name));
        1
    }

    fn find(&self, typed: &str) -> Result<&Command, Error> {
        self.commands.iter().find(|command| command.is(typed)).ok_or_else(|| {
            let guess = guess(typed, self.commands.iter().map(Command::name));
            Error::mistake(format!("There is no command \"{typed}\".{guess}"))
        })
    }
}

fn completions_command(name: &str) -> Command {
    Command::new("completions SHELL", "Writes completions for powershell, bash, zsh, or fish.", |run| {
        let shell = &run.words()[0];
        let Some(text) = completions::of(run.program(), shell) else {
            let message = format!("There are completions for powershell, bash, zsh, and fish, not for \"{shell}\".");
            return Err(Error::Mistake(message));
        };
        run.write_line(&text);
        Ok(())
    })
    .examples([
        "completions powershell >> $PROFILE".to_owned(),
        format!("completions bash > ~/.local/share/bash-completion/completions/{name}"),
        format!("completions zsh > ~/.zfunc/_{name}"),
        format!("completions fish > ~/.config/fish/completions/{name}.fish"),
    ])
}
