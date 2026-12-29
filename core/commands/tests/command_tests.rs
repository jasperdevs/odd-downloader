//! The twins of CommandTests in OddSuite, with the same example: a program with one command of each kind.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{MAIN_SEPARATOR, PathBuf};
use std::process::{Command as Program, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use odd_commands::{Command, CommandLine, Error, Opt, Run, Stop, Terminal, files, markdown, quote, quote_for};
use serde::Serialize;

#[derive(Serialize)]
struct Counted {
    file: Option<String>,
    lines: usize,
}

fn sample() -> CommandLine {
    CommandLine::new(
        "oddsample",
        "counts lines and joins files.",
        [
            Command::new("count FILE...", "Counts the lines of files.", count)
                .options([Opt::new("--sort name|lines", "in which order"), Opt::FILES_FROM, Opt::JSON, Opt::QUIET])
                .examples([
                    "count notes.txt",
                    "count *.txt --sort lines",
                    "count *.txt --json",
                    "cat notes.txt | oddsample count -",
                ]),
            Command::new("join FILE...", "Writes files one after the other into a new one.", join)
                .options([
                    Opt::OUTPUT,
                    Opt::new("--limit SIZE", "stop when the result is larger, such as 10MB"),
                    Opt::new("--skip WORD...", "leave out files with this in their name"),
                    Opt::YES,
                    Opt::DRY_RUN,
                    Opt::QUIET,
                ])
                .examples(["join a.txt b.txt -o all.txt", "join *.txt -o - > all.txt"]),
            Command::new("wait [SECONDS]", "Waits, to try out Ctrl+C.", |run| {
                run.note("Waiting.");
                Ok(run.stop().wait(Duration::from_secs(60))?)
            })
            .examples(["wait 5"]),
        ],
    )
    .version("1.2.3")
}

fn count(run: &Run) -> Result<(), Error> {
    let mut all = Vec::new();
    let names = run.files(0)?;
    for (done, file) in names.iter().enumerate() {
        run.progress(done as i64, names.len() as i64, file);
        match run.open_read(file) {
            Ok(from) => {
                let lines = files::read_lines(from)?.len();
                all.push(Counted { file: if file == "-" { None } else { Some(files::full_path(file)?) }, lines });
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => run.fail(file, "There is no such file."),
            Err(error) => return Err(error.into()),
        }
    }
    if run.value("--sort") == Some("lines") {
        all.sort_by_key(|one| std::cmp::Reverse(one.lines));
    }
    for one in &all {
        run.result(one, |one| format!("{:8}  {}", one.lines, one.file.as_deref().unwrap_or("")))?;
    }
    run.note(&format!("{} files.", all.len()));
    Ok(())
}

fn join(run: &Run) -> Result<(), Error> {
    let output = run.value("--output").ok_or_else(|| Error::mistake("Where to? Add -o and a name."))?;
    let mut all = run.files(0)?;
    all.retain(|file| !run.values("--skip").iter().any(|skip| file.contains(skip)));
    if run.has("--dry-run") {
        run.write_line(&format!("Would write {} files into {output}.", all.len()));
        return Ok(());
    }
    run.save(output, |to| {
        for file in &all {
            io::copy(&mut run.open_read(file)?, to)?;
            if let (Some(limit), Some(length)) = (run.size("--limit")?, to.length())
                && length > limit.cast_unsigned()
            {
                return Err(io::Error::other("The result is larger than the limit. Nothing was written.").into());
            }
        }
        Ok(())
    })?;
    if output != "-" {
        run.write_line(&files::full_path(output)?);
    }
    Ok(())
}

/// A folder of its own for each test, and gone after it.
struct Root(PathBuf);

impl Root {
    fn new() -> Root {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("odd-commands-{}-{number}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        Root(root)
    }

    fn at(&self, name: &str) -> String {
        format!("{}{MAIN_SEPARATOR}{}", self.0.display(), name.replace('/', std::path::MAIN_SEPARATOR_STR))
    }

    fn write(&self, name: &str, text: &str) -> String {
        let path = self.at(name);
        fs::create_dir_all(PathBuf::from(&path).parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn count(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn words(typed: &[&str]) -> Vec<String> {
    typed.iter().map(|word| (*word).to_owned()).collect()
}

/// In a pipe, or with answers in a terminal.
fn try_with(typed: &[&str], answers: Option<&str>, input: &str) -> (u8, String, String) {
    let (terminal, written) = Terminal::made(answers, input, false);
    let code = sample().run_in(&words(typed), &terminal);
    (code, written.out(), written.error())
}

fn try_it(typed: &[&str]) -> (u8, String, String) {
    try_with(typed, None, "")
}

#[test]
fn options_can_stand_anywhere_and_in_both_forms() {
    let root = Root::new();
    let (a, b) = (root.write("a.txt", "1\n"), root.write("b.txt", "1\n2\n"));
    for typed in [
        ["count", "--sort", "lines", &a, &b].as_slice(),
        &["count", &a, &b, "--sort=lines"],
        &["count", &a, "--sort", "LINES", "--", &b],
    ] {
        let (code, text, _) = try_it(typed);
        assert_eq!((0, format!("       2  {b}\n       1  {a}\n")), (code, text));
    }
}

#[test]
fn a_mistake_says_what_to_change() {
    for (message, typed) in [
        ("There is no command \"cuont\". Did you mean count?", "cuont"),
        ("There is no option --josn. Did you mean --json?", "count a --josn"),
        ("There is no option -x.", "count a -x"),
        ("FILE is missing.", "count"),
        ("\"6\" is too much.", "wait 5 6"),
        ("--sort can be name or lines, not \"size\".", "count a --sort size"),
        ("--sort needs something after it: --sort name|lines.", "count a --sort"),
        ("--sort needs something after it: --sort name|lines.", "count a --sort --json"),
        ("--sort is there twice.", "count a --sort name --sort lines"),
        ("--json takes no value.", "count a --json=1"),
        ("--limit needs a size such as 10MB, not \"much\".", "join - -o NEW --limit much"),
    ] {
        let root = Root::new();
        let new = root.at("new.txt");
        let typed: Vec<&str> = typed.split(' ').map(|word| if word == "NEW" { &new } else { word }).collect();
        let (code, text, error) = try_it(&typed);
        assert_eq!((2, ""), (code, text.as_str()));
        assert!(error.starts_with(&format!("oddsample: {message}\nSee: oddsample")), "{error}");
        assert_eq!(0, root.count());
    }
}

#[test]
fn sizes_are_read() {
    for (text, bytes) in [("10MB", 10_000_000), ("1.5 GiB", 1_610_612_736), ("500k", 500_000), ("7", 7), ("7B", 7)] {
        let size = Arc::new(Mutex::new(None));
        let found = size.clone();
        let command = Command::new("size", "Sizes.", move |run| {
            *found.lock().unwrap() = run.size("--limit")?;
            Ok(())
        });
        let program = CommandLine::new("x", "x", [command.options([Opt::new("--limit SIZE", "x")]).examples(["size"])]);
        assert_eq!(0, program.run_in(&words(&["size", "--limit", text]), &Terminal::made(None, "", false).0));
        assert_eq!(Some(bytes), *size.lock().unwrap());
    }
}

#[test]
fn wildcards_work_on_every_system() {
    let root = Root::new();
    for name in ["x/a.txt", "x/B.txt", "y/c.txt", "y/.hidden.txt", "y/c.png"] {
        root.write(name, "");
    }
    let (code, text, _) = try_it(&["count", &root.at("?/*.txt")]);
    assert_eq!(0, code);
    let names: Vec<&str> = text.lines().map(|line| line.rsplit(MAIN_SEPARATOR).next().unwrap()).collect();
    assert_eq!(["a.txt", "B.txt", "c.txt"].as_slice(), names);
    let none = root.at("*.zip");
    let (code, _, error) = try_it(&["count", &none]);
    assert_eq!((1, format!("oddsample: {none}: Nothing fits.\n0 files.\n")), (code, error));
}

#[test]
fn one_bad_file_does_not_stop_the_others() {
    let root = Root::new();
    let (good, bad) = (root.write("good.txt", "1\n"), root.at("bad.txt"));
    let expected = (1, format!("       1  {good}\n"), format!("oddsample: {bad}: There is no such file.\n"));
    assert_eq!(expected, try_it(&["count", &bad, &good, "--quiet"]));
}

#[test]
fn json_is_one_object_on_each_line_and_plain_ascii() {
    let root = Root::new();
    let file = root.write("süß.txt", "1\n");
    let (_, text, error) = try_it(&["count", &file, &file, "--json"]);
    assert_eq!("2 files.\n", error);
    assert!(text.is_ascii());
    assert_eq!(2, text.lines().count());
    for line in text.lines() {
        let one: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!((Some(file.as_str()), Some(1)), (one["file"].as_str(), one["lines"].as_i64()));
    }
}

#[test]
fn pipes_give_files_and_names_and_take_the_result() {
    let (code, text, _) = try_with(&["count", "-", "--quiet"], None, "1\n2\n3\n");
    assert_eq!((0, "       3  \n"), (code, text.as_str()));
    let root = Root::new();
    let (a, b) = (root.write("a.txt", "a"), root.write("b.txt", "b"));
    let names = format!("{a}\r\n\n{b}\n");
    assert_eq!(2, try_with(&["count", "--files-from", "-"], None, &names).1.lines().count());
    let (terminal, written) = Terminal::made(None, "", true);
    assert_eq!(0, sample().run_in(&words(&["join", &a, &b, "-o", "-"]), &terminal));
    assert_eq!((String::new(), String::new(), b"ab".to_vec()), (written.out(), written.error(), written.result()));
    assert_eq!(2, try_with(&["join", &a, "-o", "-"], Some(""), "").0);
}

#[test]
fn replacing_asks_in_a_terminal_and_never_in_a_script() {
    let root = Root::new();
    let (a, all) = (root.write("a.txt", "new"), root.write("all.txt", "old"));
    let typed = ["join", &a, "-o", &all];

    let (code, _, error) = try_it(&typed);
    let expected = format!("oddsample: Replace {all}? Add --yes if you want that. Nothing was changed.\n");
    assert_eq!((3, expected), (code, error));
    assert_eq!(3, try_with(&typed, Some("n\n"), "").0);
    assert_eq!(3, try_with(&typed, Some("\n"), "").0);
    assert_eq!("old", fs::read_to_string(&all).unwrap());

    let (code, _, error) = try_with(&typed, Some("y\n"), "");
    assert_eq!((0, format!("Replace {all}? [y/N] ")), (code, error));
    assert_eq!("new", fs::read_to_string(&all).unwrap());
    fs::write(&all, "old").unwrap();
    assert_eq!(0, try_it(&["join", &a, "-o", &all, "--yes"]).0);
    assert_eq!("new", fs::read_to_string(&all).unwrap());
    assert_eq!(2, root.count());
}

#[test]
fn what_fails_leaves_nothing_half_made() {
    let root = Root::new();
    let a = root.write("a.txt", "12345");
    let (code, _, error) = try_it(&["join", &a, "-o", &root.at("all.txt"), "--limit", "3"]);
    let expected = "oddsample: The result is larger than the limit. Nothing was written.\n";
    assert_eq!((1, expected), (code, error.as_str()));
    assert_eq!(1, root.count());
}

#[test]
fn help_is_the_same_everywhere() {
    let all = try_it(&["--help"]).1;
    assert!(all.contains("count FILE...") && all.contains("completions SHELL"));
    assert!(all.lines().collect::<Vec<_>>().join(" ").contains("130 when it was"));
    assert!(all.lines().all(|line| line.len() <= 80), "{all}");
    assert_eq!(all, try_it(&["help"]).1);
    let (code, text, _) = try_it(&[]);
    assert_eq!((2, &all), (code, &text));
    let one = try_it(&["join", "a", "--help"]).1;
    assert!(one.contains("-o, --output PATH") && one.contains("oddsample join a.txt b.txt -o all.txt"));
    assert_eq!(one, try_it(&["help", "join"]).1);
    assert_eq!("oddsample 1.2.3\n", try_it(&["--version"]).1);
}

/// The page that C# made of the same commands.
#[test]
fn the_page_of_commands_is_up_to_date() {
    assert_eq!(include_str!("COMMANDS.md").replace('\r', ""), markdown(&sample(), "The commands of the example"));
}

#[test]
fn a_copied_command_means_the_same_words() {
    let words = ["pack", "my holiday", "it's", "$HOME `x`", "a.zip", "", "ä\"b", "x;y", "‘q’"];
    assert_eq!("oddzip pack 'my holiday' 'it''s'", quote_for("oddzip", &words[..3], true));
    assert_eq!("oddzip pack 'my holiday' 'it'\\''s'", quote_for("oddzip", &words[..3], false));
    assert_eq!(quote_for("oddzip", words, cfg!(windows)), quote("oddzip", words));
    if cfg!(unix) {
        let line = quote_for("printf '%s\\n'", words, false);
        assert_eq!(words.join("\n") + "\n", shell("sh", &["-c", &line]));
    }
}

/// With the shells that are here. The others are skipped, and say so.
#[test]
fn completions_offer_what_fits() {
    let root = Root::new();
    for (name, typed, offered) in [
        ("bash", "oddsample c", "completions count"),
        ("bash", "oddsample count --s", "--sort"),
        ("bash", "oddsample count --sort ", "lines name"),
        ("zsh", "", ""),
        ("fish", "oddsample c", "completions count"),
        ("fish", "oddsample count --so", "--sort"),
        ("fish", "oddsample count --sort ", "lines name"),
        ("pwsh", "oddsample c", "completions count"),
        ("pwsh", "oddsample count --s", "--sort"),
        ("pwsh", "oddsample count --sort ", "lines name"),
    ] {
        let Some(program) = find(name) else {
            eprintln!("There is no {name} here.");
            continue;
        };
        let end = if name == "pwsh" { "ps1" } else { name };
        let script = root.write(&format!("completions.{end}"), &try_it(&["completions", name]).1).replace('\\', "/");
        let given = match name {
            "bash" => {
                let words: Vec<String> = typed.split(' ').map(|word| format!("'{word}'")).collect();
                let (all, last) = (words.join(" "), words.len() - 1);
                let line = format!(
                    "source '{script}'; COMP_WORDS=({all}); COMP_CWORD={last}; _oddsample; printf '%s\\n' \"${{COMPREPLY[@]}}\""
                );
                shell(&program, &["-c", &line])
            }
            "fish" => {
                let line = format!("source '{script}'; complete -C '{typed}' | string replace -r '\\t.*' ''");
                shell(&program, &["--no-config", "-c", &line])
            }
            "zsh" => {
                let line = format!("autoload -U compinit; compinit -D -u; source '{script}'; print $_comps[oddsample]");
                shell(&program, &["-f", "-c", &line]).replace("_oddsample", "")
            }
            _ => {
                let size = typed.len();
                let line = format!(". '{script}'; (TabExpansion2 '{typed}' {size}).CompletionMatches.CompletionText");
                shell(&program, &["-NoProfile", "-Command", &line])
            }
        };
        let mut given: Vec<&str> = given.split_whitespace().collect();
        given.sort_unstable();
        assert_eq!(offered, given.join(" "), "{name}: {typed}");
    }
}

/// The program from the folder of examples, which Cargo builds together with the tests.
#[test]
fn the_real_program_stops_cleanly_and_works_in_pipes() {
    let root = Root::new();
    let file = root.write("süß 🙂.txt", "1\n2\n");
    let end = if cfg!(windows) { "\r\n" } else { "\n" };
    assert_eq!(format!("[1]{end}[2]{end}"), shell(&example(), &["trouble", "read", &file]));
    assert!(shell(&example(), &["show", &file]).contains(&format!("file {file}{end}")));

    // Whoever reads goes away in the middle. That is no trouble.
    let many = root.write("many.txt", &"a line\n".repeat(100_000));
    let mut child = start(&example(), &["trouble", "read", &many]).spawn().unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut first).unwrap();
    let ended = child.wait_with_output().unwrap();
    assert_eq!(
        (Some(0), "", "[a line]"),
        (ended.status.code(), &*String::from_utf8_lossy(&ended.stderr), first.trim_end())
    );

    // Ctrl+C can't be sent to a hidden program here. The code behind it is the same.
    #[cfg(unix)]
    {
        let mut waiting = start(&example(), &["trouble", "wait"]).spawn().unwrap();
        let mut error = BufReader::new(waiting.stderr.take().unwrap());
        let mut line = String::new();
        error.read_line(&mut line).unwrap();
        assert_eq!("Waiting.\n", line);
        shell("kill", &["-INT", &waiting.id().to_string()]);
        assert_eq!(Some(130), waiting.wait().unwrap().code());
        line.clear();
        error.read_line(&mut line).unwrap();
        assert_eq!("oddcheck: Stopped.\n", line);
    }
}

// From here on what C# has no test for.

#[test]
fn stopping_ends_with_130_and_reaches_other_signals() {
    let (terminal, written) = Terminal::made(None, "", false);
    let (stop, other) = (terminal.stop().clone(), Stop::new());
    let linked = other.clone();
    stop.on_stop(move || linked.stop());
    let began = Instant::now();
    let code = std::thread::scope(|threads| {
        threads.spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            stop.stop();
        });
        sample().run_in(&words(&["wait"]), &terminal)
    });
    assert_eq!((130, "Waiting.\noddsample: Stopped.\n"), (code, written.error().as_str()));
    assert!(other.is_stopped() && began.elapsed() < Duration::from_secs(1));
    // Later is not too late.
    let third = Stop::new();
    let linked = third.clone();
    stop.on_stop(move || linked.stop());
    assert!(third.is_stopped());
}

#[derive(Debug, PartialEq)]
struct Own(&'static str);

impl std::fmt::Display for Own {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str(self.0)
    }
}

impl std::error::Error for Own {}

fn end_with(work: impl Fn(&Run) -> Result<(), Error> + Send + Sync + 'static) -> (u8, String) {
    let program = CommandLine::new("x", "x", [Command::new("do", "Does it.", work).examples(["do"])])
        .explain(|error| error.downcast_ref::<Own>().filter(|own| own.0 != "bug").map(|own| format!("Words for {own}")))
        .stops_with(|error| error.downcast_ref() == Some(&Own("stopped")));
    let (terminal, written) = Terminal::made(None, "", false);
    let code = program.run_in(&words(&["do"]), &terminal);
    (code, written.error())
}

#[test]
fn errors_of_the_app_get_its_words() {
    assert_eq!((1, "x: Words for this\n".into()), end_with(|_| Err(Own("this").into())));
    assert_eq!((1, "x: bug (Own(\"bug\"))\n".into()), end_with(|_| Err(Own("bug").into())));
    assert_eq!((1, "x: Words for stopped\n".into()), end_with(|_| Err(Own("stopped").into())));
    let stopped = |run: &Run| {
        run.stop().stop();
        Err(Own("stopped").into())
    };
    assert_eq!((130, "x: Stopped.\n".into()), end_with(stopped));
    // The number of the system says nothing to people.
    let (code, error) = end_with(|_| Err(io::Error::from_raw_os_error(2).into()));
    assert!(code == 1 && !error.contains("os error"), "{error}");
}

#[test]
fn a_bug_ends_with_1() {
    assert_eq!((1, String::new()), end_with(|run| Err(Error::mistake(run.value("--not-listed").unwrap_or("")))));
}

#[test]
fn progress_is_one_line_that_goes_away() {
    let command = Command::new("do", "Does it.", |run| {
        run.progress(1, 3, "ä");
        run.progress(2, 3, "too soon");
        run.note("A note.");
        Ok(())
    });
    let program = CommandLine::new("x", "x", [command.examples(["do"])]);
    for (answers, expected) in [(Some(""), "\r 33 %  ä\r        \rA note.\n"), (None, "A note.\n")] {
        let (terminal, written) = Terminal::made(answers, "", false);
        assert_eq!(0, program.run_in(&words(&["do"]), &terminal));
        assert_eq!(expected, written.error());
    }
}

#[test]
fn a_result_that_cannot_be_written_is_no_success() {
    // Only where there is such a file.
    let Ok(mut full) = fs::OpenOptions::new().write(true).open("/dev/full") else { return };
    assert!(full.write_all(b"x").is_err());
    let ended = start(&example(), &["say", "x"]).stdout(full).output().unwrap();
    assert_eq!(Some(1), ended.status.code());
}

fn example() -> String {
    // In target/debug/examples. Where in target/debug the tests are depends on the version of cargo.
    let here = std::env::current_exe().unwrap();
    let name = format!("oddcheck{}", std::env::consts::EXE_SUFFIX);
    let found = here.ancestors().map(|folder| folder.join("examples").join(&name)).find(|file| file.is_file());
    found.expect("cargo test makes the examples too").to_str().unwrap().to_owned()
}

fn find(name: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    // The bash of Windows itself is Linux in a box, and may not be set up.
    let odd = |folder: &PathBuf| {
        let folder = folder.to_string_lossy().to_lowercase();
        folder.contains("system32") || folder.contains("windowsapps")
    };
    let mut all = std::env::split_paths(&path).filter(|folder| !odd(folder));
    all.find_map(|folder| {
        let file = folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        file.is_file().then(|| file.to_string_lossy().into_owned())
    })
}

fn start(program: &str, words: &[&str]) -> Program {
    let mut start = Program::new(program);
    start.args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut start, 0x0800_0000); // No window.
    start
}

fn shell(program: &str, words: &[&str]) -> String {
    let ended = start(program, words).output().unwrap();
    let text = String::from_utf8_lossy(&ended.stdout).into_owned();
    if text.is_empty() && !ended.stderr.is_empty() {
        return format!("error: {}", String::from_utf8_lossy(&ended.stderr));
    }
    text
}
