//! Invented commands that use everything of this crate. They were compared with the same ones in C#: every output, every
//! error, and every exit code.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Duration;

use odd_commands::{Command, CommandLine, Error, Opt, Run, files, json, markdown, quote, quote_for, typed};
use serde::Serialize;

#[derive(Serialize)]
struct Row<'a> {
    file: &'a str,
    length: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    share: Option<f64>,
}

#[derive(Serialize)]
struct Numbers {
    all: Vec<f64>,
    small: Vec<f32>,
    most: i64,
    least: i64,
    yes: bool,
    text: &'static str,
    #[serde(serialize_with = "json::time")]
    at: &'static str,
    more: BTreeMap<&'static str, i32>,
}

#[derive(Debug)]
struct Known;

impl std::fmt::Display for Known {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("known")
    }
}

impl std::error::Error for Known {}

const SHOW: [Opt; 8] = [
    Opt::new("-s, --sort name|Size|none", "in which order"),
    Opt::new(
        "--only PATH...",
        "only these, and this is a long text about it so that it has to go on in the next line of the table, whatever the width",
    ),
    Opt::new("--count NUMBER", "how many"),
    Opt::new("--limit SIZE", "how large"),
    Opt::new("--an-option-with-a-long-name first|second|third", "it is longer than its column"),
    Opt::FILES_FROM,
    Opt::JSON,
    Opt::QUIET,
];

fn main() -> ExitCode {
    let show = Command::new(
        "show FILE...",
        "Shows what was typed: the words, the files among them, and each of the options, so that nothing stays hidden.",
        show,
    )
    .options(SHOW)
    .examples(["show a.txt", "show *.txt --sort size", "cat names.txt | oddcheck show --files-from -"])
    .also(&["display", "ls"]);
    let mut program = CommandLine::new(
        "oddcheck",
        "checks that two programs say the same, down to the last letter, wherever they are asked.",
        [
            show,
            Command::new("save FILE...", "Writes files one after the other into a new one.", save)
                .options([Opt::OUTPUT, Opt::new("--break", "stop in the middle"), Opt::YES, Opt::DRY_RUN, Opt::QUIET])
                .examples(["save a.txt b.txt -o all.txt"]),
            Command::new("say [TEXT...]", "Says it's \"quoted\" with a \\ and a | in it.", |run| {
                run.write_line(&quote_for("say", run.words(), true));
                run.write_line(&quote_for("say", run.words(), false));
                run.write_line(&quote("say", run.words()));
                Ok(())
            })
            .takes_dashes()
            .options([Opt::new("-l, --loud", "it's louder"), Opt::QUIET])
            .examples(["say hello", "say -5"]),
            Command::new("rename ARCHIVE PATH NAME", "Takes three words.", |run| {
                run.write_line(&run.words().join(","));
                Ok(())
            })
            .options([Opt::FILES_FROM])
            .examples(["rename a.zip b c"])
            .also(&["mv"]),
            Command::new("trouble KIND [FILE]", "Ends in every way there is.", trouble)
                .options([Opt::YES, Opt::QUIET])
                .examples(["trouble fail"]),
            Command::new("numbers", "Shows numbers as JSON.", numbers).options([Opt::JSON]).examples(["numbers"]),
            Command::new("page [TITLE]", "Shows the page for the repository.", |run| {
                run.write_line(&markdown(run.program(), run.words().first().map_or("Commands", String::as_str)));
                Ok(())
            })
            .examples(["page"]),
        ],
    )
    .version("1.2.3")
    .explain(|error| error.is::<Known>().then(|| format!("That is known: {error}")));
    if std::env::var("CHECK_USUAL").is_ok_and(|value| value == "1") {
        program = program.usual("show");
    }
    program.run(&typed()).into()
}

fn show(run: &Run) -> Result<(), Error> {
    let or_none = |value: Option<String>| value.unwrap_or("none".into());
    let is = |yes: bool| if yes { "True" } else { "False" };
    for word in run.words() {
        run.write_line(&format!("word {word}"));
    }
    run.write_line(&format!("sort {} given {}", run.value("--sort").unwrap_or("none"), is(run.has("--sort"))));
    run.write_line(&format!("only {}", run.values("--only").join("|")));
    run.write_line(&format!("count {}", or_none(run.number("--count", -5, 100)?.map(|count| count.to_string()))));
    run.write_line(&format!("limit {}", or_none(run.size("--limit")?.map(|size| size.to_string()))));
    let (quiet, yes) = (is(run.has_option(&Opt::QUIET)), is(run.has_option(&Opt::YES)));
    run.write_line(&format!("quiet {quiet} color {} yes {yes}", is(run.color())));
    for file in run.files(0)? {
        let length = file.encode_utf16().count();
        let share = (!file.contains('q')).then_some(length as f64 / 3.0);
        run.result(&Row { file: &file, length, share }, |row| format!("file {}", row.file))?;
    }
    run.note("That is all.");
    Ok(())
}

fn save(run: &Run) -> Result<(), Error> {
    let output = run.value("--output").ok_or_else(|| Error::mistake("Where to? Add -o and a name."))?;
    let all = run.files(0)?;
    if run.has("--dry-run") {
        run.write_line(&format!("Would write {} files into {output}.", all.len()));
        return Ok(());
    }
    run.save(output, |to| {
        for file in &all {
            io::copy(&mut run.open_read(file)?, to)?;
            if run.has("--break") {
                let length = to.length().map_or("-1".into(), |length| length.to_string());
                return Err(io::Error::other(format!("It broke at {length}.")).into());
            }
        }
        to.flush()?;
        Ok(())
    })?;
    if output != "-" {
        run.write_line(&files::full_path(output)?);
    }
    Ok(())
}

fn trouble(run: &Run) -> Result<(), Error> {
    let sleep = |time: u64| run.stop().wait(Duration::from_millis(time));
    match run.words()[0].as_str() {
        "mistake" => return Err(Error::mistake("This makes no sense.")),
        "refused" => return Err(Error::refused("Nobody said yes.")),
        "stopped" => return Err(Error::Stopped),
        "known" => return Err(Known.into()),
        "bug" => panic!("This is a bug."),
        "read" => {
            for line in files::read_lines(run.open_read(&run.words()[1])?)? {
                run.write_line(&format!("[{line}]"));
            }
        }
        "fail" => {
            run.fail("one", "It does not work.");
            run.fail("two ü", "Neither.");
            run.write_line("three ü 🙂");
        }
        "ask" => {
            run.confirm("Really?")?;
            run.write_line("Yes.");
        }
        "wait" => {
            run.note("Waiting.");
            sleep(30_000)?;
        }
        "stuck" => std::thread::sleep(Duration::from_secs(5)),
        "progress" => {
            run.progress(1, 3, &format!("a long name {}", "x".repeat(200)));
            sleep(300)?;
            if run.words().len() > 1 {
                run.note("A note.");
                run.progress(2, 3, "short");
                sleep(300)?;
                run.progress(0, 0, "Looking");
                sleep(600)?;
            }
            run.write_line("Done ü 🙂.");
        }
        _ => {}
    }
    Ok(())
}

#[allow(clippy::excessive_precision)]
fn numbers(run: &Run) -> Result<(), Error> {
    #[rustfmt::skip]
    let all = vec![
        0.0, 1.0, -1.0, 60.0, 0.5, 1.0 / 3.0, 1e14, 123456789012345.6, 1e15, 1234567890123456.0, 1e16, 1.5e20, 1e100,
        1.7976931348623157e308, 5e-324, 0.001, 0.0001, 0.00012, 0.00001, 0.000012345, -0.0, 12.75, 100.0, 1e5, 4.35,
        0.1 + 0.2, 299792.458,
    ];
    let numbers = Numbers {
        all,
        small: vec![0.0, 1.5, 0.1, 1e6, 1e7, 12345678.0, 1e8, 1e-5, 1e-4],
        most: i64::MAX,
        least: i64::MIN,
        yes: true,
        text: "\"\\/\u{8}\u{c}\n\r\t\u{1}\u{1f}\u{7f}<>&'+`=ü€🙂\u{2028} {}[]:,~",
        at: "2026-12-29T10:11:12.5+01:00",
        more: BTreeMap::from([("ä+b", 1)]),
    };
    run.write_line(&json::line(&numbers)?);
    Ok(())
}
