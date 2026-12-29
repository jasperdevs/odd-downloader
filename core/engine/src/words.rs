//! What the window asks while somebody types, or while it draws. None of it waits for anything.

use crate::data::{
    maybe, put_decimal, put_moment, put_text, put_texts, read_choice, read_job, read_maybe, small, texts,
};
use odd_base::choices::{AudioKind, USUAL_HEIGHTS, USUAL_RATES, has_rate};
use odd_base::failures::FailureKind;
use odd_base::name_pattern::{self, NameParts};
use odd_base::yt_dlp_args::{BROWSERS, SEARCHES};
use odd_base::{Named, choices, failure_words, item_numbers, job, languages, links, passed_on, sizes, times};
use odd_border::{Answer, Ask, Call, Kind, Result, Shelf, Trouble};
use odd_queue::{OpenWindow, WindowLine};
use odd_settings::{Log, as_command as command_line, clock, preferences, preset, setting_names};
use odd_tools::app_folders;
use std::process::Command;

/// Everything that never changes, once.
pub fn lists(_: &mut Ask, _: &Call) -> Result<Answer> {
    let numbers = |to: Answer, all: &[i32]| to.list(all.iter(), |to, one| to.number((*one).into()));
    let to = numbers(numbers(Answer::new(), &USUAL_HEIGHTS), &USUAL_RATES);
    let to = to.list(AudioKind::ALL.iter(), |to, kind| to.yes(has_rate(*kind)));
    let to = put_texts(put_texts(to, &BROWSERS), &SEARCHES.map(|(name, _)| name));
    let to = to.list(FailureKind::ALL.iter(), |to, kind| {
        let (title, help) = failure_words::say(*kind);
        to.text(title).text(help)
    });
    let to = to.number(links::MOST as i64).text(name_pattern::USUAL).number(name_pattern::LONGEST as i64);
    Ok(to.number(preset::LONGEST_NAME as i64))
}

pub fn find_links(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_texts(Answer::new(), &links::find(ask.text()?)))
}

pub fn is_video_in_list(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().yes(links::is_video_in_list(ask.text()?)))
}

pub fn read_time(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_decimal(Answer::new(), times::read(ask.text()?)))
}

pub fn say_time(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().text(&times::say(ask.decimal()?)))
}

/// With the decimal point of the window's language.
pub fn say_size(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().text(&sizes::say_with(ask.number()?, ask.text()?)))
}

pub fn next_time(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_moment(Answer::new(), clock::next(ask.text()?)))
}

/// The numbers, or what is wrong with them.
pub fn read_numbers(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(match item_numbers::read(ask.text()?) {
        Ok(all) => Answer::new().yes(true).list(all.iter(), |to, one| to.number((*one).into())),
        Err(wrong) => Answer::new().yes(false).text(&wrong.0),
    })
}

/// Those for subtitles, and what is no language.
pub fn read_languages(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let typed = ask.text()?;
    Ok(put_texts(put_texts(Answer::new(), &preferences::languages(typed)), &languages::read_all(typed).1))
}

/// As they are saved, or none when one of them is no language.
pub fn language_codes(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_text(Answer::new(), setting_names::codes(ask.text()?).as_deref()))
}

pub fn check_name(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_text(Answer::new(), name_pattern::check(ask.text()?).as_deref()))
}

pub fn make_name(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let pattern = ask.text()?;
    let mut next = || ask.text().map(str::to_owned);
    let parts = NameParts {
        title: next()?,
        author: next()?,
        date: next()?,
        site: next()?,
        id: next()?,
        quality: next()?,
        playlist: next()?,
        number: next()?,
    };
    let (folders, name) = name_pattern::make(pattern, &parts);
    Ok(put_texts(Answer::new(), &folders).text(&name))
}

/// What is wrong with options for yt-dlp, or none.
pub fn check_options(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(put_text(Answer::new(), passed_on::try_read(ask.text()?).err().map(|wrong| wrong.0).as_deref()))
}

pub fn extension(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().text(&choices::extension(&read_choice(ask)?)))
}

pub fn make_key(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let (site, id, link) = (ask.text()?, ask.text()?, ask.text()?);
    let item = read_maybe(ask, small)?;
    Ok(Answer::new().text(&job::make_key(site, id, link, item, &read_choice(ask)?)))
}

pub fn as_command(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let job = read_job(ask)?;
    Ok(Answer::new().text(&command_line::line(&job, ask.text()?)))
}

static WINDOWS: Shelf<OpenWindow> = Shelf::new();

/// Says that this program is the window for this data, as long as the number is kept. It has to come before the list is
/// read: from then on the command line asks the window, and no longer writes the list itself. Without a number there is
/// another window, which listens under the name.
pub fn window_open(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let line = WindowLine::new(&ask.path()?);
    let open = line.open()?.map(|window| WINDOWS.put(window));
    Ok(maybe(Answer::new().text(line.name()), open, Answer::number))
}

pub fn window_close(ask: &mut Ask, _: &Call) -> Result<Answer> {
    WINDOWS.remove(ask.number()?);
    Ok(Answer::new())
}

pub fn data_folder(_: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().path(app_folders::data()))
}

pub fn downloads_folder(_: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().path(app_folders::downloads()))
}

pub fn write_log(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let (folder, level, context, message) = (ask.path()?, ask.text()?, ask.text()?, ask.text()?);
    Log::new(&folder).write(level, context, message, None);
    Ok(Answer::new())
}

/// Lets another program go on in the terminal of this one, and gives its exit code. On Linux and macOS it takes the
/// place of this one, so that signals and the terminal itself are its own from then on.
pub fn run_command(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let program = ask.path()?;
    let mut command = Command::new(&program);
    command.args(texts(ask)?);
    #[cfg(unix)]
    let ended: std::io::Result<std::process::ExitStatus> = Err(std::os::unix::process::CommandExt::exec(&mut command));
    #[cfg(not(unix))]
    let ended = command.status();
    let ended = ended.map_err(|e| Trouble { path: Some(program), ..Trouble::new(Kind::from(&e), e.to_string()) })?;
    Ok(maybe(Answer::new(), ended.code(), |to, code| to.number(code.into())))
}
