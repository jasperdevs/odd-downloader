//! Settings, updates, helpers, and the window itself.

use crate::rows::{PartRow, PresetRow, SettingRow};
use crate::world::tool_named;
use crate::{World, paths, stop_of};
use odd_base::failure_words::sentence;
use odd_base::failures::FailureKind;
use odd_base::{Named, links, text};
use odd_commands::{Error, Run, files};
use odd_queue::QueueRequest;
use odd_settings::{Log, Preferences, Preset, SettingName, Settings, preset, setting_names};
use odd_tools::{Stop, Tool, ToolProgress, ToolSources, app_folders};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

pub fn settings(run: &Run, world: &World) -> Result<(), Error> {
    let settings = Settings::load(world.data());
    let show = |one: &'static SettingName, settings: &Preferences| {
        let row = SettingRow {
            name: one.name,
            value: one.get(settings, world.terminal()),
            title: one.title,
            values: &one.values,
        };
        let has_name = run.words().is_empty();
        run.result(&row, |row| if has_name { format!("{:19} {}", row.name, row.value) } else { row.value.clone() })
    };

    let now = settings.get();
    let (name, typed) = match run.words() {
        [] => return setting_names::all().iter().try_for_each(|one| show(one, &now)),
        [name, typed @ ..] => (name, typed.first()),
    };
    let setting = setting_names::find(name).ok_or_else(|| Error::mistake(setting_names::no_such(name)))?;
    let Some(typed) = typed else { return show(setting, &now) };

    let value = setting.read(typed).ok_or_else(|| Error::mistake(setting.mistake(typed)))?;
    if setting.name == setting_names::SIGN_IN && value != "off" && now.sign_in_browser.is_none() {
        run.confirm(&format!("yt-dlp will read the sign-ins that {value} has saved, and show them to the site a link leads to. OddDownloader does not keep them. Some sites close accounts that download a lot. Use them?"))?;
    }
    if setting.name == setting_names::TERMINAL {
        if !world.terminal().is_possible() {
            return Err(io::Error::other("This copy has no lasting place, so a terminal could not find it.").into());
        }
        world.terminal().set(value == "on")?;
    }
    let settings =
        in_window_or(run, world, settings, setting_names::SET_IN_WINDOW, &[setting.name, &value], |settings| {
            settings.change(|now| setting.put(now, &value));
        })?;
    show(setting, &settings.get())
}

/// The window has the settings in its memory and would write over the file. So it is asked, when it is open.
fn in_window_or(
    run: &Run,
    world: &World,
    settings: Settings,
    what: &str,
    names: &[&str],
    change: impl FnOnce(&Settings),
) -> Result<Settings, Error> {
    let request = QueueRequest::new(what, names.iter().copied());
    match world.window().ask(&request, &stop_of(run))? {
        None => {
            change(&settings);
            Ok(settings)
        }
        Some(answer) => match answer.problem {
            Some(problem) => Err(io::Error::other(problem).into()),
            None => Ok(Settings::load(world.data())),
        },
    }
}

pub fn presets(run: &Run, world: &World) -> Result<(), Error> {
    let settings = Settings::load(world.data());
    let show = |one: &Preset| {
        run.result(&preset_row(one), |r| format!("{}: {}, {}, {}, {}", r.name, r.kind, r.quality, r.format, r.folder))
    };
    let (save, remove) = (run.has("--save"), run.has("--remove"));

    let Some(name) = run.words().first() else {
        if save || remove {
            return Err(Error::mistake("NAME is missing."));
        }
        let all = settings.get().presets;
        all.iter().try_for_each(show)?;
        if all.is_empty() {
            run.note(NO_PRESETS);
        }
        return Ok(());
    };
    let name = name.trim();
    let what = match (save, remove) {
        (true, _) => preset::SAVE,
        (_, true) => preset::REMOVE,
        _ => preset::USE,
    };
    if what == preset::SAVE {
        if !(1..=preset::LONGEST_NAME).contains(&text::length(name)) {
            return Err(Error::mistake(format!("A name can have 1 to {} letters.", preset::LONGEST_NAME)));
        }
    } else if settings.find_preset(name).is_none() {
        return Err(Error::mistake(format!("There is no preset \"{name}\".")));
    }
    let settings = in_window_or(run, world, settings, what, &[name], |settings| preset::act(settings, what, name))?;
    match settings.find_preset(name) {
        Some(there) => show(&there)?,
        None => run.note(&format!("{name} is gone.")),
    }
    Ok(())
}

pub const NO_PRESETS: &str = "There are no presets yet. \"odddownloader presets NAME --save\" makes one.";

fn preset_row(one: &Preset) -> PresetRow {
    let (kind, quality, format) = if one.audio_only {
        ("audio", one.audio_rate.map_or("best".to_owned(), |rate| rate.to_string()), one.audio.name())
    } else {
        let without = if one.any_codec { "best" } else { "plays-everywhere" };
        ("video", one.max_height.map_or(without.to_owned(), |height| height.to_string()), one.video.name())
    };
    let folder = one.folder.clone().filter(|folder| !folder.is_empty());
    PresetRow {
        name: one.name.clone(),
        kind,
        quality,
        format: format.to_ascii_lowercase(),
        folder: folder.unwrap_or_else(|| app_folders::downloads().to_string_lossy().into_owned()),
    }
}

pub fn open(run: &Run) -> Result<(), Error> {
    let links = links_of(run.words())?;
    let window = window_program();
    // Its output is not ours: whoever reads ours would wait until the window is closed.
    let start = start_quietly(&window).args(links).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    start.map(drop).map_err(|e| {
        let here = std::env::current_dir().unwrap_or_default();
        let (window, here, why) = (window.display(), here.display(), files::words(&e));
        let what =
            format!("An error occurred trying to start process '{window}' with working directory '{here}'. {why}");
        io::Error::other(format!("The window did not open: {what}")).into()
    })
}

/// Each word as a link. A mistake says which one is none.
pub fn links_of(words: &[String]) -> Result<Vec<String>, Error> {
    let mut all = Vec::new();
    for word in words {
        let found = links::find(word);
        if found.is_empty() {
            return Err(Error::mistake(format!("\"{word}\" is not a link, and no command.")));
        }
        all.extend(found);
    }
    Ok(all)
}

/// The program with the window.
fn window_program() -> PathBuf {
    let me = std::env::current_exe().unwrap_or_default();
    // An AppImage is unpacked while it runs, so it is the image that has to be started. When this program is not in it,
    // the image is that of the terminal.
    if cfg!(unix)
        && let Some(image) = std::env::var_os("APPIMAGE")
        && std::env::var_os("APPDIR").is_none_or(|folder| me.starts_with(folder))
    {
        return image.into();
    }
    let folder = me.parent().unwrap_or(Path::new(""));
    // This program has a folder of its own beside the app, because Windows takes both names for the same, and so do most
    // Macs.
    let name = if cfg!(windows) { "OddDownloader.exe" } else { "OddDownloader" };
    let above = folder.parent().unwrap_or(folder).join(name);
    let beside = folder.join(name);
    let is_me = || cfg!(unix) && beside.canonicalize().ok() == me.canonicalize().ok();
    if !above.is_file() && beside.is_file() && !is_me() { beside } else { above }
}

fn start_quietly(program: &Path) -> Command {
    let mut start = Command::new(program);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut start, CREATE_NO_WINDOW);
    }
    start.stdin(Stdio::null());
    start
}

const NO_UPDATE: &str = "The update did not work. Check your connection, then try again.";

pub fn update(run: &Run, world: &World) -> Result<(), Error> {
    let only_check = run.has("--check");
    let stop = stop_of(run);
    let programs = world.programs();
    let tools = world.tools(&programs);
    let sources = ToolSources::new(world.web());
    for tool in Tool::ALL {
        let before = tools.state(tool).current;
        let part = if only_check {
            sources.latest(tool, false, &stop).map(|release| (before, None, Some(release.version), None))
        } else {
            tools
                .update(tool, false, &|progress| loading(run, progress), &stop)
                .map(|is_new| (tools.state(tool).current, before.filter(|_| is_new), None, Some(is_new)))
        };
        match part {
            Ok((version, before, newest, is_new)) => {
                show_part(run, PartRow { name: tool.name(), version, before, newest, is_new })?;
            }
            Err(odd_tools::Error::Web(_) | odd_tools::Error::Tool { .. }) => run.fail(tool.name(), NO_UPDATE),
            Err(e) => return Err(e.into()),
        }
    }

    // The app itself comes last: it is replaced as soon as this program is over.
    let name = "OddDownloader";
    if !only_check && world.window().is_open() {
        run.fail(name, "Its window is open. Update it there under About, or close it and try again.");
        return Ok(());
    }
    let me = std::process::id().to_string();
    let options: &[&str] = if only_check { &["--look-for-update"] } else { &["--check-update", &me] };
    let lines = ask_app(options, &stop)?;
    let behind =
        |start: &str| lines.iter().find_map(|line| line.strip_prefix(start)).map(|rest| rest.trim().to_owned());
    let installed = behind("Installed:");
    let part = PartRow { name, ..PartRow::default() };
    if installed.as_deref().is_none_or(|installed| installed == "no") {
        run.fail(name, "This copy was not installed, so it can't update itself. The newest one is on https://jasperdevs.github.io/odd-downloader/downloads");
    } else if let Some(made) = behind("Installing:") {
        show_part(run, PartRow { version: Some(made), before: installed, is_new: Some(true), ..part })?;
    } else if let Some(newer) = behind("Available:") {
        show_part(run, PartRow { version: installed, newest: Some(newer), ..part })?;
    } else if lines.iter().any(|line| line.starts_with("This is the newest")) {
        let newest = installed.clone().filter(|_| only_check);
        show_part(run, PartRow { version: installed, newest, is_new: (!only_check).then_some(false), ..part })?;
    } else {
        run.fail(name, NO_UPDATE);
    }
    Ok(())
}

fn show_part(run: &Run, part: PartRow) -> Result<(), Error> {
    run.result(&part, |p| {
        let more = match (&p.before, &p.newest) {
            (Some(before), _) if p.is_new == Some(true) => format!(", new, {before} before"),
            _ if p.is_new == Some(true) => ", new".to_owned(),
            (_, Some(newest)) if Some(newest) != p.version.as_ref() => format!(", {newest} is there"),
            _ => String::new(),
        };
        format!("{:14} {}{more}", p.name, p.version.as_deref().unwrap_or("not there yet"))
    })
}

/// Only the program with the window knows how it was installed. It does this without opening it.
fn ask_app(options: &[&str], stop: &Stop) -> Result<Vec<String>, odd_tools::Error> {
    let mut start = start_quietly(&window_program());
    match start.args(options).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(app) => answer(app, stop),
        Err(_) => Ok(Vec::new()),
    }
}

/// What the program says, up to the line that answers. Not up to the end: the updater it starts keeps the same output
/// open and waits for this command, so both would wait for each other.
pub fn answer(mut app: Child, stop: &Stop) -> Result<Vec<String>, odd_tools::Error> {
    const ANSWERS: [&str; 4] = ["Installed: no", "Installing:", "Available:", "This is the newest"];
    // Nobody reads what it says there, but it must not wait for that.
    if let Some(mut errors) = app.stderr.take() {
        std::thread::spawn(move || errors.read_to_end(&mut Vec::new()));
    }
    let (tell, told) = channel();
    let of_stop = tell.clone();
    let _on_stop = stop.on_stop(move || _ = of_stop.send(None));
    if let Some(output) = app.stdout.take() {
        std::thread::spawn(move || {
            let mut output = BufReader::new(output);
            let mut line = Vec::new();
            while matches!(output.read_until(b'\n', &mut line), Ok(1..)) {
                if tell.send(Some(String::from_utf8_lossy(&line).trim().to_owned())).is_err() {
                    return;
                }
                line.clear();
            }
            _ = tell.send(None);
        });
    }
    let mut lines: Vec<String> = Vec::new();
    while let Ok(Some(line)) = told.recv() {
        let is_answer = ANSWERS.iter().any(|answer| line.starts_with(answer));
        lines.push(line);
        if is_answer {
            break;
        }
    }
    while app.try_wait()?.is_none() {
        if stop.wait(Duration::from_millis(5)) {
            _ = app.kill();
            _ = app.wait();
        }
    }
    stop.check()?;
    Ok(lines)
}

pub fn loading(run: &Run, progress: ToolProgress) {
    let what = if progress.unpacking { "Unpacking" } else { "Getting" };
    let count = |bytes: u64| if progress.unpacking { 0 } else { i64::try_from(bytes).unwrap_or(i64::MAX) };
    run.progress(
        count(progress.bytes),
        count(progress.total.unwrap_or(0)),
        &format!("{what} {}", progress.tool.name()),
    );
}

pub fn helpers(run: &Run, world: &World) -> Result<(), Error> {
    let tools = world.tools(&world.programs());
    Tool::ALL.into_iter().try_for_each(|tool| {
        let state = tools.state(tool);
        let row = PartRow {
            name: tool.name(),
            version: state.current.filter(|_| tools.is_ready(tool)),
            before: state.previous.filter(|_| tools.can_go_back(tool)),
            ..PartRow::default()
        };
        run.result(&row, |p| {
            let version = p.version.as_deref().unwrap_or("comes with the first download that needs it");
            let before = p.before.as_ref().map(|before| format!(", {before} before"));
            format!("{:7} {version}{}", p.name, before.unwrap_or_default())
        })
    })
}

pub fn go_back(run: &Run, world: &World) -> Result<(), Error> {
    let typed = run.words().first().map_or("yt-dlp", String::as_str);
    let tool = tool_named(typed).ok_or_else(|| {
        Error::mistake(format!("There is no helper \"{typed}\". There are yt-dlp, ffmpeg, and deno."))
    })?;
    let tools = world.tools(&world.programs());
    let before = tools.state(tool).current;
    if !tools.go_back(tool)? {
        run.fail(tool.name(), "There is no earlier version to go back to.");
        return Ok(());
    }
    let row = PartRow { name: tool.name(), version: tools.state(tool).current, before, ..PartRow::default() };
    run.result(&row, |p| format!("{} {}", p.name, p.version.as_deref().unwrap_or_default()))
}

pub fn log(run: &Run, world: &World) -> Result<(), Error> {
    let file = Log::new(world.data()).file().to_string_lossy().into_owned();
    if !paths::is_file(&file) {
        run.note("Nothing went wrong yet.");
        return Ok(());
    }
    let mut bytes = Vec::new();
    files::open(&file)?.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes));
    if !text.is_empty() {
        // A Run only writes whole lines, and brings the last end of a line itself.
        run.write_line(text.strip_suffix(crate::NEW_LINE).unwrap_or(&text));
    }
    Ok(())
}

/// Words for what the web and the helpers say.
pub fn explain(e: &odd_tools::Error) -> Option<String> {
    match e {
        odd_tools::Error::Web(_) => Some(sentence(FailureKind::NoNetwork)),
        odd_tools::Error::Tool { message, .. } => Some(format!("{} {message}", sentence(FailureKind::HelperMissing))),
        odd_tools::Error::Io(e) | odd_tools::Error::Start(e) => Some(files::words(e)),
        odd_tools::Error::Stopped => None,
    }
}
