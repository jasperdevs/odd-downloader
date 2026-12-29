use std::borrow::Cow;
use std::fmt::Write;

use crate::text::{NEW_LINE, length, spaces};
use crate::{Command, CommandLine};

const CODES: &str = "Ends with 0 when it is done, 1 when something did not work, 2 when the command is wrong, 3 when nobody said yes, and 130 when it was stopped.";

pub(crate) fn all(program: &CommandLine, width: usize) -> String {
    let name = program.name;
    let mut to = wrap(&format!("{name} {}", program.about), 0, width);
    to += NEW_LINE;
    to += NEW_LINE;
    if let Some(usual) = program.usual_command() {
        to += &format!("  {name} {} [options]{NEW_LINE}{NEW_LINE}", usual.words());
    }
    table(&mut to, program.commands().iter().map(|c| (Cow::Owned(title(c)), c.about)), width);
    to += NEW_LINE;
    to += "Examples:";
    to += NEW_LINE;
    for command in program.commands().iter().filter(|c| c.name() != "completions").take(4) {
        to += &format!("  {}{NEW_LINE}", example(program, &command.examples[0]));
    }
    to += NEW_LINE;
    to += &wrap(CODES, 0, width);
    to += &format!("{NEW_LINE}{NEW_LINE}{name} help COMMAND shows the options of a command.");
    to
}

pub(crate) fn one(program: &CommandLine, command: &Command, width: usize) -> String {
    let mut to = format!("{} {}{NEW_LINE}{NEW_LINE}", program.name, title(command));
    to += &wrap(command.about, 0, width);
    to += NEW_LINE;
    to += NEW_LINE;
    table(&mut to, command.all().map(|o| (Cow::Borrowed(o.text), o.about)), width);
    to += NEW_LINE;
    to += "Examples:";
    for line in &command.examples {
        to += &format!("{NEW_LINE}  {}", example(program, line));
    }
    to
}

fn title(command: &Command) -> String {
    format!("{} {}", command.name(), command.words()).trim_end().to_owned()
}

/// With the name in front, unless the example begins with another program.
fn example(program: &CommandLine, example: &str) -> String {
    let name = program.name;
    if example.contains(&format!("| {name} ")) { example.to_owned() } else { format!("{name} {example}") }
}

fn table<'a>(to: &mut String, rows: impl Iterator<Item = (Cow<'a, str>, &'a str)>, width: usize) {
    let all: Vec<_> = rows.map(|(name, about)| (length(&name), name, about)).collect();
    let left = all.iter().map(|row| row.0).max().unwrap_or(0).min(30) + 4;
    for (size, name, about) in all {
        *to += "  ";
        *to += &name;
        *to += &spaces(left.saturating_sub(size + 2));
        if size + 2 > left - 2 {
            *to += NEW_LINE;
            *to += &spaces(left);
        }
        *to += &wrap(about, left, width);
        *to += NEW_LINE;
    }
}

fn wrap(text: &str, indent: usize, width: usize) -> String {
    let (mut to, mut column) = (String::with_capacity(text.len() + 16), indent);
    for word in text.split(' ') {
        let size = length(word);
        if column > indent && column + 1 + size >= width {
            to += NEW_LINE;
            to += &spaces(indent);
            column = indent;
        } else if column > indent {
            to.push(' ');
            column += 1;
        }
        to += word;
        column += size;
    }
    to
}

/// All commands as docs/COMMANDS.md. A test in the app compares the file with this, so that it is never old.
pub fn markdown(program: &CommandLine, title_of_page: &str) -> String {
    let name = program.name;
    let mut to = format!(
        "# {title_of_page}\n\nMade from the commands themselves. Don't edit it by hand.\n\n`{name}` {}\n\n| Command | |\n|---|---|\n",
        program.about
    );
    for command in program.commands() {
        _ = writeln!(to, "| [`{0}`](#{0}) | {1} |", command.name(), cell(command.about));
    }
    _ = write!(to, "\n{CODES}\n");
    for command in program.commands() {
        _ = write!(
            to,
            "\n## {}\n\n{}\n\n```\n{name} {}\n```\n\n| Option | |\n|---|---|\n",
            command.name(),
            command.about,
            title(command)
        );
        for option in command.all() {
            _ = writeln!(to, "| `{}` | {} |", cell(option.text), cell(option.about));
        }
        let examples: Vec<String> = command.examples.iter().map(|line| example(program, line)).collect();
        _ = write!(to, "\n```\n{}\n```\n", examples.join("\n"));
    }
    to
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}
