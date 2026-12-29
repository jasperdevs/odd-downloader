//! The things of the queue as blocks. Both sides have the fields in the same order: that of the C# type.

use odd_base::choices::{DownloadChoice, Offer, PartChoice};
use odd_base::failures::Failure;
use odd_base::job::{Job, JobProgress};
use odd_base::media_info::MediaInfo;
use odd_base::{Moment, Named};
use odd_border::{Answer, Ask, Kind, Result, Trouble};
use odd_queue::{Followed, OpenLink};

/// One of a few names, as its place among them. It is that of the C# enum too.
pub fn put_named<T: Named>(to: Answer, one: T) -> Answer {
    to.number(T::ALL.iter().position(|other| *other == one).unwrap_or_default() as i64)
}

pub fn named<T: Named>(ask: &mut Ask) -> Result<T> {
    let at = ask.number()?;
    let found = usize::try_from(at).ok().and_then(|at| T::ALL.get(at)).copied();
    found.ok_or_else(|| Trouble::new(Kind::Damaged, format!("{at} is none of the names")))
}

pub fn maybe<T>(to: Answer, value: Option<T>, put: impl FnOnce(Answer, T) -> Answer) -> Answer {
    match value {
        Some(value) => put(to.yes(true), value),
        None => to.yes(false),
    }
}

pub fn read_maybe<'a, T>(ask: &mut Ask<'a>, read: impl FnOnce(&mut Ask<'a>) -> Result<T>) -> Result<Option<T>> {
    if ask.yes()? { read(ask).map(Some) } else { Ok(None) }
}

pub fn put_number(to: Answer, number: Option<impl Into<i64>>) -> Answer {
    maybe(to, number, |to, number| to.number(number.into()))
}

pub fn put_decimal(to: Answer, decimal: Option<f64>) -> Answer {
    maybe(to, decimal, Answer::decimal)
}

pub fn put_text(to: Answer, text: Option<&str>) -> Answer {
    maybe(to, text, Answer::text)
}

pub fn put_texts(to: Answer, texts: &[impl AsRef<str>]) -> Answer {
    to.list(texts.iter(), |to, text| to.text(text.as_ref()))
}

pub fn put_moment(to: Answer, moment: Option<Moment>) -> Answer {
    maybe(to, moment, |to, at| to.number(at.ticks()).number(at.offset().into()))
}

pub fn small(ask: &mut Ask) -> Result<i32> {
    i32::try_from(ask.number()?).map_err(|_| Trouble::new(Kind::Damaged, "the number is too large"))
}

pub fn texts(ask: &mut Ask) -> Result<Vec<String>> {
    ask.list(|ask| ask.text().map(str::to_owned))
}

fn text(ask: &mut Ask) -> Result<String> {
    ask.text().map(str::to_owned)
}

fn moment(ask: &mut Ask) -> Result<Moment> {
    let (ticks, offset) = (ask.number()?, ask.number()?);
    let offset = i16::try_from(offset).ok();
    offset.and_then(|offset| Moment::new(ticks, offset)).ok_or_else(|| Trouble::new(Kind::Damaged, "that is no time"))
}

pub fn put_choice(to: Answer, choice: &DownloadChoice) -> Answer {
    let to = put_number(to.yes(choice.audio_only), choice.max_height).yes(choice.any_codec);
    let to = put_number(put_named(to, choice.audio), choice.audio_rate);
    let to = put_named(put_named(to, choice.video), choice.sponsors);
    let to = put_texts(to, &choice.more).text(&choice.sound_language).yes(choice.only_subtitles);
    maybe(to, choice.part.as_ref(), |to, part| {
        put_texts(put_decimal(put_decimal(to, part.start), part.end), &part.chapters)
    })
}

pub fn read_choice(ask: &mut Ask) -> Result<DownloadChoice> {
    Ok(DownloadChoice {
        audio_only: ask.yes()?,
        max_height: read_maybe(ask, small)?,
        any_codec: ask.yes()?,
        audio: named(ask)?,
        audio_rate: read_maybe(ask, small)?,
        video: named(ask)?,
        sponsors: named(ask)?,
        more: texts(ask)?,
        sound_language: text(ask)?,
        only_subtitles: ask.yes()?,
        part: read_maybe(ask, read_part)?,
    })
}

pub fn read_part(ask: &mut Ask) -> Result<PartChoice> {
    Ok(PartChoice { start: read_maybe(ask, Ask::decimal)?, end: read_maybe(ask, Ask::decimal)?, chapters: texts(ask)? })
}

pub fn put_job(to: Answer, job: &Job) -> Answer {
    let to = put_number(to.text(&job.id).text(&job.link), job.list_item);
    let to = put_text(to.text(&job.media_id).text(&job.site).text(&job.title), job.picture.as_deref());
    let to = put_choice(put_decimal(to, job.seconds), &job.choice);
    let to = put_moment(put_text(to, job.source.as_deref()), job.start_at);
    let to = put_number(put_decimal(to.yes(job.live).yes(job.stopped), job.came), job.height);
    let to = put_number(put_number(to.text(&job.note), job.pick), job.expected_bytes);
    let to = put_number(put_number(to.text(&job.list_title), job.list_number), job.list_count);
    let to = maybe(put_named(to.text(&job.folder), job.state), job.failure, put_named);
    let to = put_texts(put_named(to, job.remedy).text(&job.failure_detail), &job.files);
    put_moment(put_moment(to, Some(job.added_at)), job.ended_at)
}

pub fn read_job(ask: &mut Ask) -> Result<Job> {
    Ok(Job {
        id: text(ask)?,
        link: text(ask)?,
        list_item: read_maybe(ask, small)?,
        media_id: text(ask)?,
        site: text(ask)?,
        title: text(ask)?,
        picture: read_maybe(ask, text)?,
        seconds: read_maybe(ask, Ask::decimal)?,
        choice: read_choice(ask)?,
        source: read_maybe(ask, text)?,
        start_at: read_maybe(ask, moment)?,
        live: ask.yes()?,
        stopped: ask.yes()?,
        came: read_maybe(ask, Ask::decimal)?,
        height: read_maybe(ask, small)?,
        note: text(ask)?,
        pick: read_maybe(ask, small)?,
        expected_bytes: read_maybe(ask, Ask::number)?,
        list_title: text(ask)?,
        list_number: read_maybe(ask, small)?,
        list_count: read_maybe(ask, small)?,
        folder: text(ask)?,
        state: named(ask)?,
        failure: read_maybe(ask, named)?,
        remedy: named(ask)?,
        failure_detail: text(ask)?,
        files: texts(ask)?,
        added_at: read_maybe(ask, moment)?.unwrap_or_default(),
        ended_at: read_maybe(ask, moment)?,
    })
}

pub fn put_progress(to: Answer, progress: &JobProgress) -> Answer {
    let to = put_decimal(put_named(to, progress.step), progress.share).number(progress.bytes);
    let to = put_decimal(put_decimal(to, progress.bytes_per_second), progress.seconds_left);
    put_decimal(to.text(&progress.note), progress.recorded)
}

pub fn put_failure(to: Answer, failure: &Failure) -> Answer {
    put_named(put_named(to, failure.kind), failure.remedy).text(&failure.detail)
}

fn read_failure(ask: &mut Ask) -> Result<Failure> {
    Ok(Failure { kind: named(ask)?, remedy: named(ask)?, detail: text(ask)? })
}

/// Of the formats only what the window looks at. The rest stays here with the whole.
pub fn put_info(to: Answer, info: &MediaInfo) -> Answer {
    let to = to.text(&info.id).text(&info.title).text(&info.link).text(&info.site).text(&info.uploader);
    let to = put_decimal(put_text(to, info.picture.as_deref()), info.seconds);
    let to = put_named(to, info.live).yes(info.is_list).text(&info.list_title);
    let to = to.list(info.entries.iter(), |to, entry| {
        let to = put_number(to.number(entry.number.into()), entry.list_item).yes(entry.is_list);
        let to = to.text(&entry.id).text(&entry.title).text(&entry.link).text(&entry.site).text(&entry.uploader);
        put_named(put_decimal(put_text(to, entry.picture.as_deref()), entry.seconds), entry.live)
    });
    let to = to.list(info.formats.iter(), |to, format| to.yes(format.has_video()).yes(format.has_audio()));
    let to = to
        .list(info.chapters.iter(), |to, chapter| to.text(&chapter.title).decimal(chapter.start).decimal(chapter.end));
    put_texts(to, &info.subtitle_languages).yes(info.has_automatic_subtitles)
}

pub fn put_offer(to: Answer, offer: &Offer) -> Answer {
    let to = put_number(put_number(put_choice(to, &offer.choice), offer.height), offer.name);
    let to = put_number(put_number(to, offer.frames_per_second).text(offer.codec), offer.bytes);
    to.yes(offer.size_is_guess).yes(offer.plays_everywhere).yes(offer.hdr)
}

pub fn put_followed(to: Answer, one: &Followed) -> Answer {
    let to = put_choice(to.text(&one.id).text(&one.link).text(&one.title), &one.choice).text(&one.folder);
    maybe(put_moment(to, one.looked_at), one.problem, put_named)
}

pub fn put_open_link(to: Answer, link: &OpenLink) -> Answer {
    let to = put_moment(maybe(to.text(&link.link), link.choice.as_ref(), put_choice), link.start_at);
    maybe(to.yes(link.whole_list).yes(link.together).yes(link.draft), link.problem.as_ref(), put_failure)
}

pub fn read_open_link(ask: &mut Ask) -> Result<OpenLink> {
    Ok(OpenLink {
        link: text(ask)?,
        choice: read_maybe(ask, read_choice)?,
        start_at: read_maybe(ask, moment)?,
        whole_list: ask.yes()?,
        together: ask.yes()?,
        draft: ask.yes()?,
        problem: read_maybe(ask, read_failure)?,
    })
}
