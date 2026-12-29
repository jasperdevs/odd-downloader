//! A yt-dlp that is started ahead, with a small script in its place that says back what it was told.

use crate::made_up::TemporaryFolder;
use crate::runner::as_text;
use crate::{Error, ProgramRunner, RunResult, Runner, Stop};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

fn script(folder: &TemporaryFolder, name: &str, windows: &str, others: &str) -> PathBuf {
    let path = folder.path().join(format!("{name}.{}", if cfg!(windows) { "cmd" } else { "sh" }));
    fs::write(&path, if cfg!(windows) { windows } else { others }).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    path
}

fn echo(folder: &TemporaryFolder) -> PathBuf {
    script(
        folder,
        "echo",
        "@if \"%~2\"==\"--config-locations\" (echo Reading options from STDIN>&2& findstr \"^\") else (echo as usual)\r\n",
        "#!/bin/sh\nif [ \"$2\" = --config-locations ]; then echo 'Reading options from STDIN' >&2; cat; else echo as usual; fi\n",
    )
}

/// Writes a line, and then takes a minute in a program of its own.
fn slow(folder: &TemporaryFolder) -> PathBuf {
    script(
        folder,
        "slow",
        "@echo begun\r\n@ping -n 60 127.0.0.1 >\"%~dp0held.txt\"\r\n",
        "#!/bin/sh\necho begun\nsleep 60\n",
    )
}

fn all(arguments: &[&str]) -> Vec<String> {
    arguments.iter().map(|&a| a.to_owned()).collect()
}

fn run(runner: &ProgramRunner, program: &std::path::Path, arguments: &[&str]) -> RunResult {
    runner.run(program, &all(arguments), None, &Stop::new(), true).unwrap()
}

#[test]
fn the_one_that_waits_gets_the_options() {
    let folder = TemporaryFolder::new();
    let program = echo(&folder);
    let runner = ProgramRunner::new();
    let options = ["--format", "b[x!='y']", "--", "https://a.example/?a=1&b=%20"];
    assert_eq!(["as usual"][..], run(&runner, &program, &options).output);

    runner.prepare(&program);
    runner.prepare(&program);
    // Another question is not for it.
    assert_eq!(["as usual"][..], run(&runner, &program, &["--version"]).output);
    let result = run(&runner, &program, &options);
    assert_eq!(["'--format'", r#"'b[x!='"'"'y'"'"']'"#, "'https://a.example/?a=1&b=%20'"][..], result.output);
    // What it says about waiting is no trouble with the link.
    assert_eq!((0, 0, 1), (result.exit_code, result.errors.len(), runner.taken()));

    assert_eq!(["as usual"][..], run(&runner, &program, &options).output);
    assert_eq!(1, runner.taken());
}

#[test]
fn it_does_not_wait_long_and_ends_with_the_app() {
    let folder = TemporaryFolder::new();
    let program = echo(&folder);
    let link = ["-q", "--", "https://a.example/"];
    let runner = ProgramRunner::with_longest_wait(Duration::from_millis(300));
    runner.prepare(&program);
    std::thread::sleep(Duration::from_millis(900));
    run(&runner, &program, &link);
    assert_eq!(0, runner.taken());

    let runner = ProgramRunner::new();
    runner.prepare(&program);
    runner.close();
    runner.prepare(&program);
    run(&runner, &program, &link);
    assert_eq!(0, runner.taken());
}

#[test]
fn only_what_ends_with_a_link_is_written() {
    assert_eq!(None, as_text(&all(&["--ignore-config", "--version"])));
    assert_eq!(None, as_text(&all(&["-a", "--", "-x"])));
    assert_eq!(None, as_text(&all(&["a\0b", "--", "https://a.example/"])));
    let text = as_text(&all(&["--dump-single-json", "--no-playlist", "--", "https://a.example/v"])).unwrap();
    assert!(!text.contains("'--'"));
    assert!(as_text(&all(&["-q", "--load-info-json", "a.json"])).is_some());
}

#[test]
fn a_cancel_ends_everything_it_started() {
    let folder = TemporaryFolder::new();
    let program = slow(&folder);
    let (stop, start) = (Stop::new(), Instant::now());
    let seen = Mutex::new(Vec::new());
    let tell = |line: &str| {
        seen.lock().unwrap().push(line.to_owned());
        let stop = stop.clone();
        // A moment later, so that the program in it has begun.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            stop.stop();
        });
        panic!("a mistake of the listener");
    };
    let result = ProgramRunner::new().run(&program, &[], Some(&tell), &stop, false);
    assert!(matches!(result, Err(Error::Stopped)));
    assert_eq!(["begun"][..], *seen.lock().unwrap());
    assert!(start.elapsed() < Duration::from_secs(10));
    // Windows does not delete what a program still holds.
    if cfg!(windows) {
        wait_until_free(&folder.path().join("held.txt"));
    }
}

fn wait_until_free(held: &std::path::Path) {
    let start = Instant::now();
    while let Err(e) = fs::remove_file(held) {
        assert!(start.elapsed() < Duration::from_secs(5), "{e}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_program_that_is_not_there_says_so() {
    let folder = TemporaryFolder::new();
    let nothing = folder.path().join("nothing.exe");
    let runner = ProgramRunner::new();
    runner.prepare(&nothing);
    assert!(matches!(runner.run(&nothing, &[], None, &Stop::new(), true), Err(Error::Start(_))));
}

#[test]
fn much_output_and_the_exit_code_arrive() {
    let folder = TemporaryFolder::new();
    let program = script(
        &folder,
        "much",
        "@for /L %%i in (1,1,5000) do @(echo line %%i& echo error %%i>&2)\r\n@exit /b 7\r\n",
        "#!/bin/sh\ni=0; while [ $i -lt 5000 ]; do i=$((i+1)); echo line $i; echo error $i >&2; done; exit 7\n",
    );
    let result = run(&ProgramRunner::new(), &program, &[]);
    assert_eq!((7, 5000, 4000), (result.exit_code, result.output.len(), result.errors.len()));
    assert_eq!("line 5000", result.output[4999].trim());
    assert_eq!("error 1001", result.errors[0].trim());
}

const FOLDER_OF_THE_APP: &str = "ODD_TOOLS_TEST_APP";

/// Not a test of its own: the app of the test below, which is killed in the middle of its work.
#[test]
fn the_app_that_is_killed() {
    let Some(program) = std::env::var_os(FOLDER_OF_THE_APP) else { return };
    _ = ProgramRunner::new().run(&PathBuf::from(program), &[], None, &Stop::new(), true);
}

#[cfg(windows)]
#[test]
fn programs_end_with_the_app_however_it_ends() {
    let folder = TemporaryFolder::new();
    let program = slow(&folder);
    let mut app = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests::waiting_program_tests::the_app_that_is_killed"])
        .env(FOLDER_OF_THE_APP, &program)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let held = folder.path().join("held.txt");
    let start = Instant::now();
    while fs::metadata(&held).map_or(0, |m| m.len()) == 0 && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(fs::remove_file(&held).is_err(), "it runs");
    app.kill().unwrap();
    app.wait().unwrap();
    wait_until_free(&held);
}
