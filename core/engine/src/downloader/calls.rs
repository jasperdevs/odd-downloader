//! What can be asked of a downloader. Its number always comes first.

use super::{Downloader, OPEN, hear};
use crate::data::*;
use crate::settings;
use odd_base::choices;
use odd_base::job::Job;
use odd_base::json;
use odd_base::media_info::{MediaEntry, MediaInfo};
use odd_border::{Answer, Ask, Call, Kind, Result, Shelf, Trouble};
use odd_queue::{DownloadQueue, FetchError};
use odd_tools::{Error, Stop, Tool, ToolProgress};
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::{Arc, PoisonError};

static STOPS: Shelf<Stop> = Shelf::new();
static INFOS: Shelf<MediaInfo> = Shelf::new();

/// The settings, the folder, and whether a test plays the web, and the programs.
pub fn open(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let settings = settings::get(ask)?;
    let folder = ask.path()?;
    Ok(Answer::new().number(OPEN.put(Downloader::open(folder, settings, ask.yes()?, ask.yes()?))))
}

/// Stops all of it, and comes back when it has stopped. After that there is still the list to look at.
pub fn close(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Downloader::get(ask)?.close();
    Ok(Answer::new())
}

pub fn forget(ask: &mut Ask, _: &Call) -> Result<Answer> {
    OPEN.remove(ask.number()?);
    Ok(Answer::new())
}

/// Stays open and gives the news in parts, until the downloader is closed.
pub fn listen(ask: &mut Ask, call: &Call) -> Result<Answer> {
    let news = Downloader::get(ask)?.news.clone();
    news.tell(call)?;
    Ok(Answer::new())
}

pub fn answer_commands(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Downloader::get(ask)?.answer_commands()?;
    Ok(Answer::new())
}

// ── Stopping ─────────────────────────────────────────────────────

/// A number to stop one piece of work with. It is also stopped when the downloader is closed.
pub fn stop_new(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().number(STOPS.put(Downloader::get(ask)?.over.child())))
}

pub fn stop(ask: &mut Ask, _: &Call) -> Result<Answer> {
    STOPS.get(ask.number()?)?.stop();
    Ok(Answer::new())
}

pub fn stop_forget(ask: &mut Ask, _: &Call) -> Result<Answer> {
    STOPS.remove(ask.number()?);
    Ok(Answer::new())
}

/// Why it did not work, as the window tells it apart: each has its own exception there.
fn outcome<T>(result: std::result::Result<T, FetchError>, put: impl FnOnce(Answer, T) -> Answer) -> Result<Answer> {
    let to = Answer::new();
    let error = match result {
        Ok(value) => return Ok(put(to.number(0), value)),
        Err(FetchError::Stopped | FetchError::Other(Error::Stopped)) => {
            return Err(Trouble::new(Kind::Canceled, String::new()));
        }
        Err(FetchError::Failed(failure)) => return Ok(put_failure(to.number(1), &failure)),
        Err(FetchError::Other(error)) => error,
    };
    Ok(match &error {
        Error::Tool { message, inner } => put_text(to.number(3).text(message), inner.as_deref()),
        Error::Start(e) => to.number(4).number(e.raw_os_error().unwrap_or_default().into()).text(&e.to_string()),
        Error::Io(e) => to.number(5).number(Kind::from(e) as i64).text(&e.to_string()),
        error => to.number(2).text(&error.to_string()),
    })
}

// ── What a link leads to ─────────────────────────────────────────

fn put_shelved(to: Answer, info: MediaInfo) -> Answer {
    let to = put_info(to, &info);
    to.number(INFOS.put(info))
}

pub fn look_up(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let stop = STOPS.get(ask.number()?)?;
    let (link, whole_list) = (ask.text()?, ask.yes()?);
    outcome(me.fetcher.look_up(link, whole_list, &me.queue().options(), &stop), put_shelved)
}

pub fn search(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let stop = STOPS.get(ask.number()?)?;
    let (words, site, most) = (ask.text()?, ask.text()?, small(ask)?);
    outcome(me.fetcher.search(words, site, most, &me.queue().options(), &stop), put_shelved)
}

/// Starts yt-dlp ahead. Does not wait for it.
pub fn get_ready(ask: &mut Ask, _: &Call) -> Result<Answer> {
    drop(Downloader::get(ask)?.fetcher.get_ready());
    Ok(Answer::new())
}

/// For tests: from what yt-dlp would say.
pub fn info_read(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let info = MediaInfo::parse(ask.text()?).map_err(|wrong| Trouble::new(Kind::Damaged, wrong.0))?;
    Ok(put_shelved(Answer::new(), info))
}

pub fn info_forget(ask: &mut Ask, _: &Call) -> Result<Answer> {
    INFOS.remove(ask.number()?);
    Ok(Answer::new())
}

fn info(ask: &mut Ask) -> Result<Arc<MediaInfo>> {
    INFOS.get(ask.number()?)
}

pub fn info_offers(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().list(choices::video_offers(&*info(ask)?).iter(), put_offer))
}

/// Which of the offers this choice gets, or -1.
pub fn info_expected(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let offers = choices::video_offers(&*info(ask)?);
    let expected = choices::expected(&offers, &read_choice(ask)?);
    let at = expected.and_then(|one| offers.iter().position(|other| std::ptr::eq(one, other)));
    Ok(Answer::new().number(at.map_or(-1, |at| at as i64)))
}

pub fn info_audio_bytes(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let info = info(ask)?;
    Ok(put_number(Answer::new(), choices::audio_bytes(&info, &read_choice(ask)?)))
}

pub fn info_part_share(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let info = info(ask)?;
    let part = read_maybe(ask, read_part)?;
    Ok(Answer::new().decimal(choices::part_share(&info, part.as_ref())))
}

// ── The helpers ──────────────────────────────────────────────────

fn tool(ask: &mut Ask) -> Result<Tool> {
    let at = usize::try_from(ask.number()?).ok();
    let found = at.and_then(|at| Tool::ALL.into_iter().nth(at));
    found.ok_or_else(|| Trouble::new(Kind::Damaged, "there is no such helper"))
}

fn put_tool_progress(to: Answer, progress: ToolProgress) -> Answer {
    let count = |count: u64| i64::try_from(count).unwrap_or(i64::MAX);
    put_number(to.number(progress.tool as i64).number(count(progress.bytes)), progress.total.map(count))
        .yes(progress.unpacking)
}

/// Everything about them at this moment.
pub fn helpers_now(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let Some(helpers) = Downloader::get(ask)?.helpers() else {
        return Ok(Answer::new().yes(false).yes(false).yes(false).yes(false).yes(false).yes(false));
    };
    let to = Answer::new().yes(helpers.are_here()).yes(helpers.is_getting()).yes(helpers.is_asking());
    let to = to.yes(helpers.hold_up_links()).yes(helpers.did_not_work());
    Ok(maybe(to, helpers.progress(), put_tool_progress))
}

/// Gets them, stops that, or goes on with what was wanted before.
pub fn helpers_do(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let what = ask.number()?;
    if let Some(helpers) = me.helpers() {
        match what {
            0 => helpers.get(),
            1 => helpers.cancel(),
            _ => helpers.go_on(),
        }
    }
    Ok(Answer::new().number(me.news.helpers_turn()))
}

pub fn tool_state(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let state = me.tools.state(tool(ask)?);
    let to = put_text(put_text(Answer::new(), state.current.as_deref()), state.previous.as_deref()).yes(state.proven);
    let to = put_moment(put_texts(to, &state.bad), state.checked_at.map(Into::into));
    Ok(put_moment(to, state.installed_at.map(Into::into)))
}

pub fn tool_is_ready(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(Answer::new().yes(me.tools.is_ready(tool(ask)?)))
}

pub fn tool_can_go_back(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(Answer::new().yes(me.tools.can_go_back(tool(ask)?)))
}

pub fn tool_go_back(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    outcome(me.tools.go_back(tool(ask)?).map_err(Into::into), Answer::yes)
}

/// Gives how far it is in parts.
pub fn tool_update(ask: &mut Ask, call: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let stop = STOPS.get(ask.number()?)?;
    let (tool, daily) = (tool(ask)?, ask.yes()?);
    // When nobody listens any more it is stopped anyway.
    let progress = |progress| _ = call.send(put_tool_progress(Answer::new(), progress));
    outcome(me.tools.update(tool, daily, &progress, &stop).map_err(Into::into), Answer::yes)
}

/// Looks for newer helpers when it is time. Quiet: without a connection the ones that are here go on working.
pub fn refresh_helpers(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    for tool in Tool::ALL {
        if me.over.is_stopped() || !me.tools.is_ready(tool) || !me.tools.is_due(tool) {
            continue;
        }
        if let Err(e) = me.tools.update(tool, false, &|_| {}, &me.over) {
            me.log().write("WARN", "helpers", &format!("{} was not updated.", tool.name()), Some(&e));
        }
    }
    Ok(Answer::new())
}

// ── What is followed ─────────────────────────────────────────────

pub fn followed(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().list(Downloader::get(ask)?.following.all().iter(), put_followed))
}

pub fn is_followed(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(Answer::new().yes(me.following.has(ask.text()?)))
}

pub fn follow(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let list = info(ask)?;
    let choice = read_choice(ask)?;
    me.following.add(&list, &choice, ask.text()?);
    Ok(Answer::new().number(me.news.following_turn()))
}

pub fn unfollow(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    me.following.remove(ask.text()?);
    Ok(Answer::new().number(me.news.following_turn()))
}

/// Gets what is new in the lists that are followed, and says how many that were, or -1 when it did not work.
pub fn look_at_followed(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let stop = STOPS.get(ask.number()?)?;
    let (all, queue) = (ask.yes()?, me.queue());
    let mut count = 0;
    // Each list goes into the queue before it is noted as seen, so that nothing is lost when the app is ended here.
    let looked = me.following.look_and(&me.fetcher, &queue, all, &stop, &mut |jobs| {
        count += jobs.len() as i64;
        queue.add(jobs);
        Ok(())
    });
    if let Err(e) = looked {
        me.log().write("WARN", "following", "Could not look for new videos.", Some(&e));
        count = -1;
    }
    Ok(Answer::new().number(count))
}

// ── Links that are not in the list yet ───────────────────────────

pub fn links_load(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().list(Downloader::get(ask)?.links.load().iter(), put_open_link))
}

pub fn links_save(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    me.links.save(&ask.list(read_open_link)?);
    Ok(Answer::new())
}

// ── The list ─────────────────────────────────────────────────────

/// The list, but only what is new in it since the one with this number: where each job was in that one, or -1, and then
/// the jobs that were not. A step of a download in a list of thousands is a few bytes this way.
pub fn queue_jobs(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let seen = ask.number()?;
    let mut sent = me.sent();
    // Before the list: when it changes right now, the window looks once more.
    let turn = me.news.queue_turn();
    if seen == sent.number && seen > 0 && turn == sent.turn {
        return Ok(Answer::new().number(seen).yes(false));
    }
    let jobs = me.queue().jobs();
    let before = if seen == sent.number { std::mem::take(&mut sent.jobs) } else { Vec::new() };
    let places = places(&before, &jobs);
    let block: Vec<u8> = places.iter().flat_map(|at| at.to_le_bytes()).collect();
    let fresh = places.iter().zip(&jobs).filter(|(at, _)| **at < 0).map(|(_, job)| job);
    let to = Answer::new().number(sent.number + 1).yes(true).bytes(&block).count(fresh.clone().count());
    let to = fresh.fold(to, |to, job| put_job(to, job));
    // Kept, so that a job that changes is another one in the memory: that is how the next call sees it.
    (sent.number, sent.turn, sent.jobs) = (sent.number + 1, turn, jobs);
    Ok(to)
}

/// Where each job was before, as the very same one, or -1.
fn places(before: &[Arc<Job>], now: &[Arc<Job>]) -> Vec<i32> {
    let mut all = None;
    let mut shift = 0;
    let place = |(at, job): (usize, &Arc<Job>)| {
        // Mostly it is where it was, or moved with those before it.
        let near = at.checked_add_signed(shift).filter(|near| before.get(*near).is_some_and(|b| Arc::ptr_eq(b, job)));
        let found = near.or_else(|| {
            let all = all.get_or_insert_with(|| {
                before.iter().enumerate().map(|(at, job)| (Arc::as_ptr(job), at)).collect::<HashMap<_, _>>()
            });
            all.get(&Arc::as_ptr(job)).copied()
        });
        if let Some(found) = found {
            shift = found as isize - at as isize;
        }
        found.map_or(-1, |at| at as i32)
    };
    now.iter().enumerate().map(place).collect()
}

pub fn queue_progress(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let progress = Downloader::get(ask)?.queue().progress(ask.text()?);
    Ok(maybe(Answer::new(), progress.as_ref(), put_progress))
}

pub fn queue_is_busy(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(Answer::new().yes(Downloader::get(ask)?.queue().is_busy()))
}

pub fn queue_can_pause_all(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Ok(maybe(Answer::new(), Downloader::get(ask)?.queue().can_pause_all(), Answer::yes))
}

pub fn queue_already_there(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(put_text(Answer::new(), me.queue().already_there(ask.text()?).as_deref()))
}

pub fn queue_is_queued(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(Answer::new().yes(me.queue().is_queued(ask.text()?)))
}

pub fn queue_whole(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(put_choice(Answer::new(), &me.queue().whole(&read_choice(ask)?)))
}

/// What the page says now, for the next download.
pub fn choice(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    Ok(put_choice(Answer::new(), &me.queue().whole(&me.settings.settings.get().to_choice())))
}

pub fn queue_make_conversion(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let (file, choice, from) = (ask.text()?, read_choice(ask)?, read_maybe(ask, read_job)?);
    Ok(put_job(Answer::new(), &me.queue().make_conversion(file, &choice, from.as_ref())))
}

pub fn queue_make_job(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let (info, choice, bytes) = (info(ask)?, read_choice(ask)?, read_maybe(ask, Ask::number)?);
    Ok(put_job(Answer::new(), &me.queue().make_job(&info, &choice, bytes)))
}

/// The chosen ones come as their numbers.
pub fn queue_make_jobs(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let (list, choice, chosen) = (info(ask)?, read_choice(ask)?, ask.list(small)?);
    let all: HashMap<i32, &MediaEntry> = list.entries.iter().map(|entry| (entry.number, entry)).collect();
    let chosen: Vec<_> = chosen.iter().filter_map(|number| all.get(number).copied().cloned()).collect();
    Ok(Answer::new().list(me.queue().make_jobs(&list, &chosen, &choice).iter(), put_job))
}

pub fn queue_add(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    me.queue().add(ask.list(read_job)?);
    Ok(Answer::new().number(me.news.queue_turn()))
}

/// The buttons: a number for which, and the job when it is about one.
pub fn queue_do(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let (what, id, queue) = (ask.number()?, ask.text()?, me.queue());
    match what {
        0 => queue.pump(),
        1 => queue.pause(id),
        2 => queue.pause_all(),
        3 => queue.finish(id),
        4 => queue.resume(id),
        5 => queue.resume_all(),
        6 => queue.remove(id),
        7 => queue.start_all_now(),
        8 => queue.move_to_front(id),
        _ => return Err(Trouble::new(Kind::Damaged, "there is no such button")),
    }
    Ok(Answer::new().number(me.news.queue_turn()))
}

pub fn queue_clear_ended(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let failed = ask.yes()?;
    let only = read_maybe(ask, texts)?.map(|ids| ids.into_iter().collect::<HashSet<_>>());
    me.queue().clear_ended(failed, only.as_ref());
    Ok(Answer::new().number(me.news.queue_turn()))
}

/// Jobs as they are, for the tests of the windows. The queue has no way in for those, so it is closed, they are written
/// into its file, and it is opened again.
pub fn queue_put(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    let jobs = ask.list(read_job)?;
    if me.stage.is_none() {
        return Err(Trouble::new(Kind::Other, "only for tests"));
    }
    {
        let mut queue = me.queue.write().unwrap_or_else(PoisonError::into_inner);
        let options = queue.options();
        queue.close();
        put_into_file(&me.folder.join("queue.json"), &jobs)?;
        *queue = DownloadQueue::new(me.fetcher.clone(), &me.folder, (*options).clone());
        hear(&queue, &me.news);
    }
    me.queue().pump();
    me.news.queue_changed();
    Ok(Answer::new().number(me.news.queue_turn()))
}

fn put_into_file(path: &std::path::Path, jobs: &[Job]) -> io::Result<()> {
    let mut all: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    let list = all.get_mut("jobs").and_then(serde_json::Value::as_array_mut);
    let list = list.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    for job in jobs {
        list.push(serde_json::to_value(job)?);
    }
    std::fs::write(path, json::to_string(&all)?)
}

/// Stops the downloads and waits for that. What was running goes on after the next start.
pub fn queue_close(ask: &mut Ask, _: &Call) -> Result<Answer> {
    Downloader::get(ask)?.queue().close();
    Ok(Answer::new())
}

pub fn forget_done(ask: &mut Ask, _: &Call) -> Result<Answer> {
    let me = Downloader::get(ask)?;
    me.forget_done();
    Ok(Answer::new().number(me.news.queue_turn()))
}
