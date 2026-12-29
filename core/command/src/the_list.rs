//! The list of the window. An open window changes it itself. Without one it is changed on the disk.

use crate::{World, stop_of};
use odd_base::Moment;
use odd_commands::{Error, Opt, Run};
use odd_queue::{DownloadQueue, Fetcher, OwnList, QueueAnswer, QueueRequest, QueueRow, queue_control};
use odd_settings::{Settings, clock};
use odd_tools::Stop;
use std::io;
use std::sync::Arc;

pub fn ask(world: &World, request: QueueRequest, stop: &Stop) -> Result<QueueAnswer, odd_tools::Error> {
    let answer = match world.window().ask(&request, stop)? {
        Some(answer) => answer,
        None => {
            let programs = world.programs();
            let fetcher = Fetcher::new(Arc::new(world.tools(&programs)), programs.runner.clone(), world.data());
            let options = Settings::load(world.data()).get().to_options();
            queue_control::answer(&DownloadQueue::only_list(Arc::new(fetcher), world.data(), options), request)
        }
    };
    match answer.problem {
        Some(problem) => Err(io::Error::other(problem).into()),
        None => Ok(answer),
    }
}

/// `what` is one of the words of [`queue_control`].
pub fn change(run: &Run, world: &World, what: &str) -> Result<(), Error> {
    let stop = stop_of(run);
    if what == queue_control::REMOVE {
        let wanted = ask(world, QueueRequest::new(queue_control::SHOW, run.words()), &stop)?.rows;
        if !wanted.is_empty() && run.has_option(&Opt::DRY_RUN) {
            return show(run, &wanted);
        }
        // What is finished keeps its file. Only of the others something goes.
        let open: Vec<_> = wanted.iter().filter(|row| row.state != "done").collect();
        match &*open {
            [] => {}
            [one] => run.confirm(&format!("Take \"{}\" off the list, with what is half done?", name(one)))?,
            all => {
                run.confirm(&format!("Take {} downloads off the list, with what is half done?", all.len()))?;
            }
        }
    }

    let answer = ask(world, QueueRequest::new(what, run.words()), &stop)?;
    show(run, &answer.rows)?;
    for name in &answer.unknown {
        run.fail(name, "That is not in the list. \"odddownloader queue\" shows it.");
    }
    if answer.rows.is_empty() && answer.unknown.is_empty() {
        run.note(if what == queue_control::SHOW { "The list is empty." } else { "There was nothing to change." });
    }
    if what == queue_control::RESUME && !answer.rows.is_empty() && !world.window().is_open() {
        run.note("It goes on as soon as the window is open: odddownloader open");
    }
    Ok(())
}

pub fn show(run: &Run, rows: &[QueueRow]) -> Result<(), Error> {
    rows.iter().try_for_each(|row| run.result(row, |row| format!("{:3}  {:8}  {}", row.number, state(row), name(row))))
}

pub fn forget(run: &Run, world: &World) -> Result<(), Error> {
    OwnList::forget_all(world.data())?;
    ask(world, QueueRequest { what: queue_control::FORGET.to_owned(), ..Default::default() }, &stop_of(run))?;
    run.note("Forgotten. The files are still there.");
    Ok(())
}

fn name(row: &QueueRow) -> &str {
    if row.title.is_empty() { &row.link } else { &row.title }
}

fn state(row: &QueueRow) -> String {
    match (row.progress, row.starts_at) {
        (Some(share), _) if row.state == "running" => format!("{} %", (share * 100.0).round()),
        (_, Some(at)) => on_the_wall(at),
        _ => row.state.clone(),
    }
}

/// "23:30" on the clock of this place, whatever clock has written it.
pub fn on_the_wall(at: Moment) -> String {
    const MINUTE: i64 = 60 * 10_000_000;
    const DAY: i64 = 24 * 60 * MINUTE;
    let say = |offset: i16| {
        let minutes = (at.ticks() / MINUTE + i64::from(offset)).rem_euclid(24 * 60);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    // `clock` only says when a time comes next, with how far this place is ahead then. On the day when the clocks
    // change that is one of two, and the right one leads back to the same minute.
    let before = |time: i64| Moment::new(at.ticks() - time, 0);
    let ahead = [DAY, 0].into_iter().filter_map(|time| Some(clock::next_after("0:00", before(time)?)?.offset()));
    let is_right = |text: &String| {
        let next = before(MINUTE).and_then(|start| clock::next_after(text, start));
        next.is_some_and(|next| next.ticks() / MINUTE == at.ticks() / MINUTE)
    };
    ahead.map(say).find(is_right).unwrap_or_else(|| say(at.offset()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_shown_on_the_clock_of_this_place() {
        for text in ["0:00", "9:05", "23:59"] {
            let at = clock::next(text).unwrap();
            for offset in [at.offset(), 0, -300, 345] {
                assert_eq!(on_the_wall(at.at_offset(offset).unwrap()), format!("{text:0>5}"));
            }
        }
    }
}
