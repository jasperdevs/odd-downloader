//! One download, from the link to the file in its place.

use super::{Fetcher, Tried, disk_full, is_disk_full, read_failure};
use crate::{FetchError, converter, paths, system};
use odd_base::choices::{self, AudioKind, DownloadChoice, SponsorParts};
use odd_base::failures::{Failure, FailureKind, Remedy};
use odd_base::job::{EngineOptions, Job, JobProgress, Outcome};
use odd_base::media_info::MediaInfo;
use odd_base::output::{self, FinishedFile, ProgressMeter, Step};
use odd_base::yt_dlp_args::{self, DownloadRequest, YtDlpSetup};
use odd_base::{name_pattern, text};
use odd_tools::{Clock, Error, Stop, Tool};
use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Hears how far a download is, on any thread.
pub(crate) type Report<'a> = &'a (dyn Fn(JobProgress) + Sync);

/// Options that say what kind of file it becomes.
const SHAPES: [&str; 3] = ["--remux-video", "--recode-video", "--merge-output-format"];

fn step(step: Step, share: Option<f64>) -> JobProgress {
    JobProgress { step, share, ..JobProgress::default() }
}

impl Fetcher {
    /// Downloads one job into place, or gives a file that is here another form. `report` is called on any thread.
    pub fn download(
        &self,
        job: &Job,
        options: &EngineOptions,
        report: &(dyn Fn(JobProgress) + Sync),
        stop: &Stop,
    ) -> Result<Outcome, FetchError> {
        make_folder(&job.folder)
            .map_err(|e| FetchError::failed(FailureKind::CannotWrite, Remedy::ChooseFolder, e.to_string()))?;
        let work = self.work_folder(job);
        fs::create_dir_all(&work)?;
        check_space(job, &work)?;

        if !self.tools.is_ready(Tool::Ffmpeg) {
            report(JobProgress { note: "helpers".to_owned(), ..step(Step::Loading, None) });
        }
        let ffmpeg = self.need(Tool::Ffmpeg, stop)?;
        if let Some(source) = &job.source {
            return self.convert(job, source, &work, &ffmpeg, report, stop);
        }

        let mut note = String::new();
        // The rest of a recording: it was ended, or the computer went off. The stream itself has gone on, so that is all
        // there is of it.
        let before = if job.live { recorded(&work)? } else { None };
        let mut files = if let Some(before) = before {
            vec![self.keep(job, &before, &work, report, stop)?]
        } else if job.stopped {
            return Err(FetchError::failed(FailureKind::NothingRecorded, Remedy::TryAgain, ""));
        } else {
            self.with_care(&job.link, options, true, stop, &mut |program, setup, stop| {
                note.clear();
                self.get(job, options, &work, report, &mut note, program, setup, stop)
            })?
        };

        // A newer one may have come meanwhile, and then the old one can be gone.
        let ffmpeg = self.tools.program(Tool::Ffmpeg).unwrap_or(ffmpeg);
        // Of the kind that was asked for, also where a site has only another one. Whoever passes on options for that
        // knows best.
        let choice = &job.choice;
        if !choice.audio_only && !choice.only_subtitles && !choice.more.iter().any(|more| SHAPES.contains(&&**more)) {
            let wanted = choices::extension(choice);
            for file in &mut files {
                if text::same(paths::extension(&file.path), &wanted) {
                    continue;
                }
                let made = paths::text(&work.join(format!("{}-made{wanted}", paths::stem(&file.path))));
                let tell = |share| report(step(Step::Converting, share));
                match converter::run(&*self.runner, &ffmpeg, &file.path, &made, choice, false, &tell, stop) {
                    Ok(parts) => {
                        file.path = made;
                        file.size = file.size.or(parts.size);
                    }
                    // The file is good, only not of this kind.
                    Err(Error::Io(e)) if !is_disk_full(&e) => {
                        note = "It could not be converted, so it stays as the site has it.".to_owned();
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }

        report(step(Step::Finishing, Some(0.99)));
        // Many small sites do not say how large the picture is, so the file is asked.
        if !choice.audio_only && !choice.only_subtitles && files[0].size.is_none() {
            match converter::look(&*self.runner, &ffmpeg, &files[0].path, stop) {
                Ok(parts) => files[0].size = parts.size,
                Err(Error::Io(_) | Error::Start(_)) => {}
                Err(e) => return Err(e.into()),
            }
        }
        if note.is_empty() && files[0].date.is_empty() && name_pattern::uses(&options.names, "date") {
            note = "The site gives no date for this one, so the name has none.".to_owned();
        }
        stop.check()?;
        let placed = super::place::all(job, &files, options, stop)?;
        self.forget(job);
        // The file is there, also when this can't be noted.
        _ = self.tools.prove(Tool::Ffmpeg);
        Ok(Outcome { files: placed, height: files[0].size, note })
    }

    /// Lets one yt-dlp download it into the work folder.
    #[expect(clippy::too_many_arguments, reason = "it is one step of the one above")]
    fn get(
        &self,
        job: &Job,
        options: &EngineOptions,
        work: &Path,
        report: Report,
        note: &mut String,
        program: &Path,
        setup: &YtDlpSetup,
        stop: &Stop,
    ) -> Tried<Vec<FinishedFile>> {
        let mut request = request(job, options, work);
        // They are for the whole video, and would come at the wrong moments.
        let is_part = request.choice.part.as_ref().is_some_and(|part| !part.is_empty());
        let has_subtitles = request.embed_subtitles || request.subtitle_files;
        if has_subtitles && is_part && !request.choice.audio_only && !request.choice.only_subtitles {
            without_subtitles(&mut request);
            *note = "Subtitles were left out, because this is only a part.".to_owned();
        }

        let finished = RefCell::new(Vec::new());
        let meter = RefCell::new(ProgressMeter::new(job.expected_bytes));
        let read = |line: &str| {
            if let Some(load) = output::try_load(line) {
                if job.live {
                    return;
                }
                let mut meter = meter.borrow_mut();
                meter.add(load);
                let progress = JobProgress {
                    bytes: meter.bytes(),
                    bytes_per_second: meter.bytes_per_second(),
                    seconds_left: meter.seconds_left(),
                    ..step(Step::Loading, meter.share())
                };
                drop(meter);
                report(progress);
            } else if let Some((begun, started)) = output::try_step(line) {
                if started {
                    let (share, bytes) = (meter.borrow().share(), meter.borrow().bytes());
                    report(JobProgress { bytes, ..step(begun, share) });
                }
            } else if let Some(file) = output::try_file(line) {
                finished.borrow_mut().push(file);
            }
        };
        let only_subtitles = request.choice.only_subtitles;
        // Those that are really there, when it ended well.
        let those_there = |exit_code: i32| -> Result<Option<Vec<FinishedFile>>, FetchError> {
            let mut all = finished.take();
            if only_subtitles && !all.is_empty() {
                let about = all.swap_remove(0);
                all = subtitles(work)?.into_iter().map(|path| FinishedFile { path, ..about.clone() }).collect();
            }
            all.retain(|file| paths::is_file(&file.path));
            Ok((exit_code == 0 && !all.is_empty()).then_some(all))
        };

        let said = if job.list_item.is_none() { self.answers.find(&job.link) } else { None };
        let mut has = String::new();
        if only_subtitles && let Some(said) = &said {
            let there = MediaInfo::parse(said)?.subtitle_languages;
            has = if there.is_empty() {
                " This video has none that somebody wrote.".to_owned()
            } else {
                format!(" This video has: {}.", there[..there.len().min(40)].join(", "))
            };
        }

        let live = job.live.then_some(work);
        let watched = watch(live, &*self.clock, report, || -> Tried<Vec<FinishedFile>> {
            // The site was asked a moment ago. When that is not good enough, it is asked again below.
            if let Some(answer) = said.filter(|_| options.sign_in_browser.is_none()) {
                stop.check()?;
                let file = work.join("answer.json");
                if fs::write(&file, &*answer).is_ok() {
                    let request = DownloadRequest { answer_file: Some(paths::text(&file)), ..request.clone() };
                    let quick = yt_dlp_args::download(&request, setup)
                        .map_err(FetchError::from)
                        .and_then(|args| Ok(self.runner.run(program, &args, Some(&read), stop, false)?));
                    _ = fs::remove_file(&file);
                    if let Some(files) = those_there(quick?.exit_code)? {
                        return Ok(Ok(files));
                    }
                    self.answers.forget(&job.link);
                }
            }

            let result = loop {
                let arguments = yt_dlp_args::download(&request, setup)?;
                let result = self.runner.run(program, &arguments, Some(&read), stop, false)?;
                if let Some(files) = those_there(result.exit_code)? {
                    return Ok(Ok(files));
                }
                // The video is worth more than what comes with it.
                let about =
                    |what| result.errors.iter().any(|line| line.starts_with("ERROR:") && text::contains(line, what));
                if request.choice.sponsors != SponsorParts::Keep && about("SponsorBlock") {
                    request.choice.sponsors = SponsorParts::Keep;
                    *note = "SponsorBlock did not answer, so the sponsor parts are still in it.".to_owned();
                } else if (request.embed_subtitles || request.subtitle_files) && about("subtitle") {
                    without_subtitles(&mut request);
                    *note = "The site did not give the subtitles.".to_owned();
                } else {
                    break result;
                }
            };
            Ok(Err(if result.exit_code != 0 {
                read_failure(&result.errors)
            } else if only_subtitles {
                let detail = format!("Looked for: {}.{has}", request.subtitle_languages.join(", "));
                Failure { kind: FailureKind::NoSubtitles, remedy: Remedy::None, detail }
            } else {
                // The one thing that makes yt-dlp end well without a file is our filter for streams that still run.
                let detail = "Still live.".to_owned();
                Failure { kind: FailureKind::LiveNow, remedy: Remedy::WaitUntilOver, detail }
            }))
        })?;
        // The stream broke off. What came before is worth keeping, and trying again would only get what comes later.
        if watched.is_err()
            && job.live
            && let Some(part) = recorded(work)?
        {
            return Ok(Ok(vec![self.keep(job, &part, work, report, stop)?]));
        }
        Ok(watched)
    }

    /// Makes the file that was asked for of what was recorded.
    fn keep(
        &self,
        job: &Job,
        recorded: &str,
        work: &Path,
        report: Report,
        stop: &Stop,
    ) -> Result<FinishedFile, FetchError> {
        report(step(Step::Converting, None));
        let program = self.need(Tool::Ffmpeg, stop)?;
        let parts = converter::look(&*self.runner, &program, recorded, stop).map_err(|e| match e {
            Error::Io(e) => FetchError::failed(FailureKind::NothingRecorded, Remedy::TryAgain, e.to_string()),
            e => e.into(),
        })?;
        let mut choice = job.choice.clone();
        if !choice.audio_only && parts.video.is_empty() {
            choice = DownloadChoice { audio_only: true, audio: AudioKind::Original, ..choice };
        }
        let known = choices::extension(&choice);
        let kind = match &*parts.audio {
            _ if !known.is_empty() => &*known,
            "aac" => ".m4a",
            "mp3" => ".mp3",
            "opus" => ".opus",
            _ => ".mka",
        };
        let made = paths::text(&work.join(format!("kept{kind}")));
        let tell = |share| report(step(Step::Converting, share));
        let parts = converter::run(&*self.runner, &program, recorded, &made, &choice, false, &tell, stop)
            .map_err(|e| cannot_convert(e, Remedy::TryAgain))?;
        Ok(FinishedFile {
            path: made,
            title: job.title.clone(),
            id: job.media_id.clone(),
            site: job.site.clone(),
            size: parts.size,
            date: system::today(),
            ..FinishedFile::default()
        })
    }

    fn convert(
        &self,
        job: &Job,
        source: &str,
        work: &Path,
        ffmpeg: &Path,
        report: Report,
        stop: &Stop,
    ) -> Result<Outcome, FetchError> {
        if !paths::is_file(source) {
            let detail = format!("It is not there any more: {source}");
            return Err(FetchError::failed(FailureKind::FileGone, Remedy::None, detail));
        }
        let made = paths::text(&work.join(format!("made{}", choices::extension(&job.choice))));
        report(step(Step::Converting, None));
        let tell = |share| report(step(Step::Converting, share));
        let parts = converter::run(&*self.runner, ffmpeg, source, &made, &job.choice, true, &tell, stop).map_err(
            |e| match e {
                Error::Start(e) => FetchError::failed(FailureKind::CannotConvert, Remedy::None, e.to_string()),
                e => cannot_convert(e, Remedy::None),
            },
        )?;
        report(step(Step::Finishing, Some(0.99)));
        stop.check()?;
        let placed = super::place::one(&made, Path::new(&job.folder), paths::stem(source), stop)?;
        self.forget(job);
        let height = if job.choice.audio_only { None } else { parts.size };
        Ok(Outcome { files: vec![placed], height, note: String::new() })
    }

    /// Removes what a download left behind. Only for one that is not going on.
    pub fn forget(&self, job: &Job) {
        // Only a name: with nothing in it, or with a way out of the folder, others would go too.
        if job.id.trim_matches(['.', ' ']).is_empty() || job.id.contains(['/', '\\', ':']) {
            return;
        }
        let beside = Path::new(&job.folder).join(BESIDE);
        for folder in [self.data_folder.join("work"), beside.clone()] {
            _ = fs::remove_dir_all(folder.join(&job.id));
        }
        // Only when nothing else is in it.
        _ = fs::remove_dir(beside);
    }

    /// On the disk the file is going to, so that it does not have to be copied and a small system disk does not fill up.
    fn work_folder(&self, job: &Job) -> PathBuf {
        let folder = Path::new(&job.folder);
        if system::has_own_disk(folder, &self.data_folder)
            && let Ok(there) = std::path::absolute(folder.join(BESIDE))
            && fs::create_dir_all(&there).is_ok()
        {
            _ = system::hide(&there);
            return there.join(&job.id);
        }
        self.data_folder.join("work").join(&job.id)
    }
}

/// What is half done on another disk than the data folder.
const BESIDE: &str = ".odddownloader";

fn make_folder(folder: &str) -> io::Result<()> {
    if folder.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "There is no folder."));
    }
    fs::create_dir_all(folder)
}

fn check_space(job: &Job, work: &Path) -> Result<(), FetchError> {
    let Some(expected) = job.expected_bytes.filter(|bytes| *bytes > 0) else { return Ok(()) };
    match system::free_bytes(work) {
        // Picture and sound are put together into a second file before the first two go.
        Some(free) if (free as f64) < expected as f64 * 2.05 => {
            Err(FetchError::failed(FailureKind::DiskFull, Remedy::FreeSpace, format!("{free} bytes free.")))
        }
        _ => Ok(()),
    }
}

fn request(job: &Job, options: &EngineOptions, work: &Path) -> DownloadRequest {
    let mut request = DownloadRequest {
        link: job.link.clone(),
        list_item: job.list_item,
        work_folder: paths::text(work),
        choice: job.choice.clone(),
        answer_file: None,
        live: job.live,
        embed_details: options.details,
        embed_chapters: options.chapters,
        embed_cover: options.cover,
        embed_subtitles: options.subtitles,
        subtitle_files: options.subtitle_files,
        auto_subtitles: options.auto_subtitles,
        subtitle_languages: options.subtitle_languages.clone(),
        speed_limit: options.speed_limit,
    };
    if job.pick.is_some() {
        request.choice.max_height = job.pick;
    }
    // Nobody has written any of these for something that is happening now.
    if job.live {
        without_subtitles(&mut request);
        request.choice.sponsors = SponsorParts::Keep;
    }
    request
}

fn without_subtitles(request: &mut DownloadRequest) {
    request.embed_subtitles = false;
    request.subtitle_files = false;
}

fn cannot_convert(e: Error, remedy: Remedy) -> FetchError {
    match e {
        Error::Io(e) if is_disk_full(&e) => disk_full(&e),
        Error::Io(e) => FetchError::failed(FailureKind::CannotConvert, remedy, e.to_string()),
        e => e.into(),
    }
}

/// The subtitles in the work folder, by name.
fn subtitles(work: &Path) -> io::Result<Vec<String>> {
    let mut all: Vec<String> = paths::files_in(work)?.iter().map(|path| paths::text(path)).collect();
    all.retain(|path| paths::has_end(path, ".srt"));
    all.sort_unstable();
    Ok(all)
}

/// What there is of a recording that did not come to its end, or None.
fn recorded(work: &Path) -> io::Result<Option<String>> {
    let mut best = (0, None);
    for path in paths::files_in(work)? {
        let path = paths::text(&path);
        let name = paths::file_name(&path);
        let is_film = matches!(paths::extension(name), ".part" | ".mp4" | ".mkv" | ".webm" | ".ts" | ".m4a");
        if !is_film || name.starts_with("kept.") || name.contains(".temp.") {
            continue;
        }
        let length = real_length(&path);
        if length > best.0 {
            best = (length, Some(path));
        }
    }
    Ok(best.1)
}

/// The folder does not know how large a file is that is still being written.
fn real_length(file: &str) -> u64 {
    fs::File::open(file).and_then(|open| open.metadata()).map_or(0, |about| about.len())
}

/// Runs this, and tells meanwhile how much of a stream has been recorded. FFmpeg does that and says little, so its file
/// shows how far it is.
fn watch<T>(live: Option<&Path>, clock: &dyn Clock, report: Report, run: impl FnOnce() -> T) -> T {
    struct AtEnd<'a>(&'a Stop);
    impl Drop for AtEnd<'_> {
        fn drop(&mut self) {
            self.0.stop();
        }
    }

    let Some(work) = live else { return run() };
    let over = Stop::new();
    std::thread::scope(|threads| {
        let _over = AtEnd(&over);
        threads.spawn(|| {
            let mut begun = None;
            while clock.wait(Duration::from_secs(1), &over).is_ok() {
                // The folder is gone when it is over.
                let Ok(file) = recorded(work) else { continue };
                let bytes = file.map_or(0, |file| real_length(&file));
                if bytes > 0 && begun.is_none() {
                    begun = Some(Instant::now());
                }
                let recorded = begun.map(|begun| begun.elapsed().as_secs_f64());
                let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
                report(JobProgress { bytes, recorded, ..step(Step::Recording, None) });
            }
        });
        run()
    })
}
