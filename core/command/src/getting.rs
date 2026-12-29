//! Everything that starts with a link: get, add, and info.

mod convert;
mod follow;
mod get;
mod info;

pub use convert::convert;
pub use follow::unfollow;

use crate::rows::GotRow;
use crate::target::Target;
use crate::teller::Teller;
use crate::world::Programs;
use crate::{World, paths, stop_of, the_app, the_list};
use odd_base::choices::{self, AudioKind, DownloadChoice, PartChoice, SponsorParts, VideoKind};
use odd_base::failure_words::{name, sentence};
use odd_base::failures::Failure;
use odd_base::job::{EngineOptions, Job};
use odd_base::media_info::LiveState;
use odd_base::yt_dlp_args::BROWSERS;
use odd_base::{Moment, Named, Wrong, item_numbers, links, name_pattern, passed_on, text, times};
use odd_commands::{Error, Opt, Run, files};
use odd_queue::{DownloadQueue, FetchError, Fetcher, QueueRequest};
use odd_settings::{Preset, Settings, clock, preferences};
use odd_tools::Stop;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

pub(crate) struct Getting<'a> {
    run: &'a Run<'a>,
    world: &'a World,
    teller: &'a Teller,
    stop: Stop,
    options: EngineOptions,
    choice: DownloadChoice,
    items: Option<BTreeSet<i32>>,
    target: Target,
    name: Option<String>,
    start_at: Option<Moment>,
    fetcher: Arc<Fetcher>,
    _programs: Programs,
}

/// Not every command has every option. For one that it doesn't have, this is None.
fn value<'a>(run: &'a Run, option: &'static str) -> Option<&'a str> {
    if has(run, option) { run.value(option) } else { None }
}

fn has(run: &Run, option: &'static str) -> bool {
    run.has_option(&Opt::new(option, ""))
}

fn wrong(e: Wrong) -> Error {
    Error::Mistake(e.0)
}

fn mistake<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error::mistake(message))
}

impl<'a> Getting<'a> {
    /// Reads all options, so that a mistake is said before anything is done. With `gets` the next yt-dlp is started
    /// ahead.
    pub fn new(
        run: &'a Run<'a>,
        world: &'a World,
        passed_on: &[String],
        gets: bool,
        teller: &'a Teller,
    ) -> Result<Self, Error> {
        let mut settings = Settings::load(world.data()).get();
        let mut preset = None;
        if let Some(wanted) = value(run, "--preset") {
            let Some(found) = settings.find_preset(wanted).cloned() else {
                let names: Vec<_> = settings.presets.iter().map(|one| &*one.name).collect();
                return mistake(match &*names {
                    [] => the_app::NO_PRESETS.to_owned(),
                    all => format!("There is no preset \"{wanted}\". There are: {}.", all.join(", ")),
                });
            };
            // Only here. The window keeps what it has.
            found.put_into(&mut settings);
            preset = Some(found);
        }
        let target = Target::read(value(run, Opt::OUTPUT.name))?;
        let choice = read_choice(run, &target, preset.as_ref())?;
        let start_at =
            match value(run, "--at") {
                Some(at) => Some(clock::next(at).ok_or_else(|| {
                    Error::mistake(format!("--at needs a time of the day such as 23:30, not \"{at}\"."))
                })?),
                None => None,
            };
        let items = value(run, "--items").map(item_numbers::read).transpose().map_err(wrong)?;
        let name = value(run, "--name");
        if name.is_some_and(|name| name.trim().is_empty()) {
            return mistake("--name needs a name.");
        }
        if target.pipe && run.has_option(&Opt::JSON) {
            return mistake("Use either -o - or --json. Both write to the same place.");
        }
        if target.file.is_some() && name.is_some() {
            return mistake("Use either --name or a file behind -o, not both.");
        }

        let plain = has(run, "--plain");
        let browser = value(run, "--sign-in").map(text::lower).or_else(|| settings.sign_in_browser.clone());
        if let Some(browser) = &browser
            && !BROWSERS.contains(&&**browser)
            && let [others @ .., last] = &BROWSERS
        {
            return mistake(format!("--sign-in can be {}, or {last}, not \"{browser}\".", others.join(", ")));
        }
        let languages = value(run, "--subtitles").unwrap_or("").split([',', ' ']).filter(|one| !one.is_empty());
        let languages: Vec<String> = languages.map(str::to_owned).collect();
        let more = passed_on::read(passed_on).map_err(wrong)?;
        let names = value(run, "--names");
        if let Some(wrong) = names.and_then(name_pattern::check) {
            return mistake(format!("--names: {wrong}"));
        }
        let is_single = name.is_some() || target.file.is_some() || target.pipe;
        if names.is_some() && is_single {
            return mistake("Use either a name or a pattern for names, not both.");
        }

        let mut options = settings.to_options();
        if is_single {
            // A name that somebody has given is the name.
            options.names = name_pattern::USUAL.to_owned();
        } else if let Some(names) = names {
            options.names = names.to_owned();
        }
        if let Some(sponsors) = value(run, "--sponsors").and_then(SponsorParts::find) {
            options.sponsors = sponsors;
        }
        match value(run, "--audio-language") {
            None => {}
            Some("original") => options.sound_language.clear(),
            Some(spoken) if preferences::languages(spoken) == [spoken] => options.sound_language = spoken.to_owned(),
            Some(spoken) => {
                return mistake(format!("--audio-language needs a short code such as es, not \"{spoken}\"."));
            }
        }
        if let Some(folder) = &target.folder {
            options.folder.clone_from(folder);
        }
        if has(run, "--at-once") {
            options.at_once = run.number("--at-once", 1, 10)?.unwrap_or(options.at_once);
        }
        if has(run, "--speed") {
            options.speed_limit = run.size("--speed")?;
        }
        if plain {
            (options.details, options.chapters, options.cover, options.subtitles) = (false, false, false, false);
        }
        if !languages.is_empty() {
            (options.subtitles, options.subtitle_languages) = (true, languages);
        }
        options.sign_in_browser = browser;
        // What is typed here comes last, so it wins.
        options.more.extend(more);

        let programs = world.programs();
        let mut fetcher = Fetcher::new(Arc::new(world.tools(&programs)), programs.runner.clone(), world.data());
        if gets && !run.has_option(&Opt::DRY_RUN) {
            fetcher = fetcher.staying_ready();
        }
        let of_fetcher = teller.clone();
        fetcher.on_tool_loading(Arc::new(move |progress| of_fetcher.say(move |run| the_app::loading(run, progress))));
        Ok(Self {
            run,
            world,
            teller,
            stop: stop_of(run),
            options,
            choice,
            items,
            name: name.map(str::to_owned),
            target,
            start_at,
            fetcher: Arc::new(fetcher),
            _programs: programs,
        })
    }

    fn is_single(&self) -> bool {
        self.name.is_some() || self.target.file.is_some() || self.target.pipe
    }

    fn has(&self, option: &'static str) -> bool {
        has(self.run, option)
    }

    fn links(&self) -> Result<Vec<String>, Error> {
        let mut all = Vec::new();
        let from = |file: &str| {
            let lines = files::read_lines(self.run.open_read(file)?)?;
            // Line by line: one text is only searched for the first 500.
            let found: Vec<_> = lines.iter().flat_map(|line| links::find(line)).collect();
            match (found.is_empty(), file) {
                (false, _) => Ok(found),
                (_, "-") => mistake("There is no link in what came through the pipe."),
                _ => mistake(format!("There is no link in {file}.")),
            }
        };
        for word in self.run.words() {
            all.extend(if word == "-" { from("-")? } else { the_app::links_of(std::slice::from_ref(word))? });
        }
        if let Some(list) = value(self.run, Opt::FILES_FROM.name) {
            all.extend(from(list)?);
        }
        let mut seen = HashSet::new();
        all.retain(|link| seen.insert(link.clone()));
        if self.is_single() && all.len() > 1 {
            return mistake(format!("One name is for one video, and these are {} links. Use a folder.", all.len()));
        }
        Ok(all)
    }

    // ── What a link leads to ─────────────────────────────────────

    /// The downloads behind a link. What is not there is said, and the rest goes on.
    fn look_up(&self, link: &str, queue: &DownloadQueue) -> Result<Vec<Job>, Error> {
        let run = self.run;
        run.progress(0, 0, &format!("Looking at {link}"));
        let info = match self.fetcher.look_up(link, self.has("--playlist"), &self.options, &self.stop) {
            Ok(info) => info,
            Err(FetchError::Failed(failure)) => {
                did_not_work(run, link, "", &failure);
                return Ok(Vec::new());
            }
            Err(e) => return Err(e.into()),
        };
        let choice = &self.choice;
        if !info.is_list && info.live == LiveState::LiveNow && !run.has_option(&Opt::DRY_RUN) {
            run.note("This is live. It is recorded until the stream is over, or until you press Ctrl+C.");
        }
        if info.is_list {
            let mut chosen = info.entries.clone();
            chosen.retain(|entry| self.items.as_ref().is_none_or(|items| items.contains(&entry.number)));
            if chosen.is_empty() {
                let items = value(run, "--items").unwrap_or_default();
                let message = format!("There is no video {items} in this list. It has {}.", info.entries.len());
                missing(run, link, &info.list_title, "no-such-item", &message, "");
            }
            return self.named(queue.make_jobs(&info, &chosen, choice));
        }
        let chapters: Vec<&str> = info.chapters.iter().map(|chapter| &*chapter.title).collect();
        let wanted = choice.part.iter().flat_map(|part| &part.chapters);
        if let Some(wanted) = wanted.into_iter().find(|wanted| !chapters.contains(&&***wanted)) {
            let message = match &*chapters {
                [] => "This video has no chapters.".to_owned(),
                all => format!("There is no chapter \"{wanted}\". There are: {}.", all.join(", ")),
            };
            missing(run, link, &info.title, "no-such-chapter", &message, "");
            return Ok(Vec::new());
        }
        let offers = if choice.audio_only { Vec::new() } else { choices::video_offers(&info) };
        let offer = choices::expected(&offers, choice);
        if let (false, Some(asked), Some(there)) = (choice.audio_only, choice.max_height, offer.and_then(|o| o.height))
            && there != asked
            && value(run, "--quality").is_some()
        {
            let what = if there < asked { "best" } else { "smallest" };
            run.note(&format!("{}: There is no {asked}p. The {what} it has is {there}p.", info.title));
        }
        let bytes = if choice.audio_only { choices::audio_bytes(&info, choice) } else { offer.and_then(|o| o.bytes) };
        let bytes = bytes.map(|bytes| (bytes as f64 * choices::part_share(&info, choice.part.as_ref())) as i64);
        self.named(vec![queue.make_job(&info, choice, bytes)])
    }

    fn named(&self, mut jobs: Vec<Job>) -> Result<Vec<Job>, Error> {
        for job in &mut jobs {
            job.start_at = self.start_at;
        }
        if !self.is_single() {
            return Ok(jobs);
        }
        if jobs.len() > 1 {
            return mistake(format!(
                "One name is for one video, and this link has {}. Use a folder, or choose one with --items.",
                jobs.len()
            ));
        }
        if let [job] = &mut *jobs
            && let Some(name) = self.name.as_deref().or_else(|| self.target.file.as_deref().map(paths::stem))
        {
            job.title = name.to_owned();
        }
        Ok(jobs)
    }

    // ── add ──────────────────────────────────────────────────────

    pub fn add(&self) -> Result<(), Error> {
        if self.target.file.is_some() || self.target.pipe {
            return mistake("The list of the window needs a folder, not a file.");
        }
        let links = self.links()?;
        let queue = self.list();
        for link in links {
            let mut jobs = self.look_up(&link, &queue)?;
            jobs.retain(|job| {
                let key = job.key();
                let is_new = self.has("--again") || queue.already_there(&key).is_none() && !queue.is_queued(&key);
                if !is_new {
                    let title = &job.title;
                    self.run.note(&format!("{title}: You have it, or it is in the list. --again adds it anyway."));
                }
                is_new
            });
            if !jobs.is_empty() {
                the_list::show(self.run, &the_list::ask(self.world, QueueRequest::add(jobs), &self.stop)?.rows)?;
            }
        }
        self.say_when();
        Ok(())
    }

    fn say_when(&self) {
        if !self.world.window().is_open() {
            self.run.note("The window gets them when it is open: odddownloader open");
        }
    }

    /// The list of the window, only to look into it.
    fn list(&self) -> Arc<DownloadQueue> {
        DownloadQueue::only_list(self.fetcher.clone(), self.world.data(), self.options.clone())
    }
}

fn did_not_work(run: &Run, link: &str, title: &str, failure: &Failure) {
    missing(run, link, title, &name(failure.kind), &sentence(failure.kind), &failure.detail);
}

fn missing(run: &Run, link: &str, title: &str, error: &str, message: &str, detail: &str) {
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    if run.has_option(&Opt::JSON) {
        let (error, message) = (some(error), some(message));
        let (link, title, detail) = (link.to_owned(), some(title), some(detail));
        // Nothing in it can fail to become JSON.
        _ = run.result(&GotRow { link, title, error, message, detail, ..GotRow::default() }, |_| String::new());
    }
    run.fail(if title.is_empty() { link } else { title }, message);
    if !detail.is_empty() {
        run.note(&format!("  {detail}"));
    }
}

fn read_choice(run: &Run, target: &Target, preset: Option<&Preset>) -> Result<DownloadChoice, Error> {
    let small = |kind: &str| kind.to_ascii_lowercase();
    let mut audio = value(run, "--audio").and_then(AudioKind::find);
    if let Some(file) = &target.file {
        if let Some(audio) = audio.filter(|audio| Some(*audio) != target.audio()) {
            let (kind, end) = (small(audio.name()), paths::extension(file));
            return mistake(format!("--audio {kind} does not make a {end} file."));
        }
        audio = target.audio();
    }
    const OF_THE_VIDEO: [&str; 7] =
        ["--audio", "--audio-quality", "--quality", "--format", "--from", "--to", "--chapter"];
    let only_subtitles = has(run, "--only-subtitles");
    if only_subtitles && (target.file.is_some() || target.pipe || OF_THE_VIDEO.iter().any(|option| has(run, option))) {
        return mistake(
            "--only-subtitles is for the whole video, and leaves the video out. It goes with a folder behind -o.",
        );
    }
    let mut video = value(run, "--format").and_then(VideoKind::find);
    if let Some(video) = video {
        if audio.is_some() {
            return mistake("--format is for a video, and this is only the sound. Use --audio.");
        }
        if target.video().is_some_and(|end| end != video) {
            let (kind, end) = (small(video.name()), paths::extension(target.file.as_deref().unwrap_or_default()));
            return mistake(format!("--format {kind} does not make a {end} file."));
        }
    }
    video = video.or(target.video());

    // What the command does not say comes from the preset, and without one it is a video that plays everywhere.
    let quality = value(run, "--quality");
    if let (None, None, None, Some(Preset { audio_only: true, audio: of_preset, .. })) = (audio, video, quality, preset)
    {
        audio = Some(*of_preset);
    }
    let mut rate = preset.and_then(|preset| preset.audio_rate);
    if has(run, "--audio-quality") {
        rate = run.number("--audio-quality", 32, 512)?;
        if !audio.is_some_and(choices::has_rate) {
            return mistake("--audio-quality is for --audio mp3, m4a, or opus.");
        }
    }
    let (max_height, any_codec) = match (quality, preset) {
        (Some(_), _) if audio.is_some() => {
            return mistake("--quality is for a video, and this is only the sound.");
        }
        (Some("best"), _) => (None, true),
        (Some(quality), _) => (Some(height(quality)?), false),
        (None, Some(preset)) => (preset.max_height, preset.any_codec),
        (None, None) => (None, false),
    };

    let time = |option: &'static str| match value(run, option) {
        None => Ok(None),
        Some(text) => match times::read(text) {
            None => mistake(format!("{option} needs a time such as 1:20, not \"{text}\".")),
            time => Ok(time),
        },
    };
    let (start, end) = (time("--from")?, time("--to")?);
    let chapters = if has(run, "--chapter") { run.values("--chapter").to_vec() } else { Vec::new() };
    if !chapters.is_empty() && (start.is_some() || end.is_some()) {
        return mistake("Use either times or chapters, not both.");
    }
    if end.is_some_and(|end| end <= start.unwrap_or(0.0)) {
        return mistake("--to has to be later than --from.");
    }
    let says_nothing = audio.is_none() && quality.is_none() && value(run, "--format").is_none();
    if only_subtitles || says_nothing && preset.is_some_and(|preset| preset.only_subtitles && !preset.audio_only) {
        return Ok(DownloadChoice { only_subtitles: true, ..DownloadChoice::default() });
    }
    Ok(DownloadChoice {
        audio_only: audio.is_some(),
        audio: audio.unwrap_or_default(),
        audio_rate: rate.filter(|_| audio.is_some()),
        video: video.or(preset.map(|preset| preset.video)).unwrap_or_default(),
        max_height,
        any_codec,
        part: Some(PartChoice { start, end, chapters }).filter(|part| !part.is_empty()),
        ..DownloadChoice::default()
    })
}

/// "720" or "720p".
fn height(quality: &str) -> Result<i32, Error> {
    let digits = quality.trim_end_matches(['p', 'P']);
    let lines = if digits.bytes().all(|b| b.is_ascii_digit()) { digits.parse().ok() } else { None };
    lines
        .filter(|lines| (100..=9999).contains(lines))
        .ok_or_else(|| Error::mistake(format!("--quality can be a height such as 720, or best, not \"{quality}\".")))
}
