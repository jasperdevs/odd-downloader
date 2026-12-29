//! get: one link is looked at after the other, and those that are known are downloaded meanwhile.

use super::{Getting, did_not_work};
use crate::commands::was_stopped;
use crate::rows::{GotRow, PlanRow};
use crate::teller::Teller;
use crate::{paths, the_list};
use odd_base::failures::{Failure, FailureKind};
use odd_base::job::{EngineOptions, Job, JobProgress, JobState};
use odd_base::output::Step;
use odd_base::{Named, sizes, times};
use odd_commands::{Error, Opt, Output, Run, files};
use odd_queue::{DownloadQueue, OwnList};
use odd_tools::Stop;
use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the threads of the queue need to say how it goes.
#[derive(Default)]
struct Going {
    /// The name that somebody has given the file.
    wanted: Option<String>,
    /// When there is one, the files go in here instead of being shown.
    quietly: Option<Mutex<Vec<String>>>,
    count: Mutex<Count>,
}

#[derive(Default)]
struct Count {
    all: usize,
    over: usize,
    titles: HashMap<String, String>,
}

impl Getting<'_> {
    pub fn get(&self) -> Result<(), Error> {
        let links = self.links()?;
        if !self.target.pipe {
            return self.download(&links, &self.options, false).map(drop);
        }
        // The pipe is only opened for a whole file: what reads it could not tell that the rest is missing.
        self.run.save("-", |to| {
            let folder = PipeFolder(self.world.data().join("work").join(format!("pipe-{}", twelve_letters())));
            let options = EngineOptions { folder: folder.0.to_string_lossy().into_owned(), ..self.options.clone() };
            for file in self.download(&links, &options, true)? {
                copy(&file, to, &self.stop)?;
            }
            Ok(folder.remove()?)
        })
    }

    /// With `quietly` the files are only returned.
    fn download(&self, links: &[String], options: &EngineOptions, quietly: bool) -> Result<Vec<String>, Error> {
        // A list of its own: the window and other command lines may be running at the same time.
        let data = self.world.data();
        let own = OwnList::start(data)?;
        let queue = DownloadQueue::new(self.fetcher.clone(), own.folder(), options.clone());
        for old in queue.jobs() {
            queue.remove(&old.id);
        }
        queue.learn_from(data);
        for other in OwnList::all(data).iter().filter(|other| *other != own.folder()) {
            queue.learn_from(other);
        }

        let going = Arc::new(Going {
            wanted: self.target.file.clone(),
            quietly: quietly.then(Mutex::default),
            count: Mutex::default(),
        });
        let (tell_free, free) = channel();
        let (of_progress, of_end) = (going.clone(), going.clone());
        let (progress_teller, end_teller): (Teller, Teller) = (self.teller.clone(), self.teller.clone());
        queue.on_progress(Arc::new(move |id, progress| {
            let (going, id, progress) = (of_progress.clone(), id.to_owned(), progress.clone());
            progress_teller.say(move |run| going.progress(run, &id, &progress));
        }));
        let of_stop = tell_free.clone();
        queue.on_ended(Arc::new(move |job| {
            let (going, job) = (of_end.clone(), job.clone());
            end_teller.say(move |run| going.ended(run, &job));
            _ = tell_free.send(());
        }));
        // Whoever waits for the next one also wakes up when it is stopped.
        let _on_stop = self.stop.on_stop(move || _ = of_stop.send(()));

        let ended = self.get_all(links, options, &queue, &going, &free);
        let jobs = queue.jobs();
        let is_recording = |job: &Arc<Job>| job.live && job.state == JobState::Running;
        match ended {
            Ok(()) => queue.close(),
            Err(e) if was_stopped(&e) && jobs.iter().any(is_recording) => {
                // This is how a recording ends. The file is made of what there is, and the rest is dropped.
                for job in &jobs {
                    if is_recording(job) {
                        queue.finish(&job.id);
                    } else if job.state != JobState::Done {
                        queue.remove(&job.id);
                    }
                }
                while queue.is_busy() {
                    _ = free.recv_timeout(Duration::from_millis(200));
                }
                let were_all_live = queue.jobs().iter().all(|job| job.live);
                queue.close();
                if !were_all_live {
                    return Err(e);
                }
            }
            Err(e) => {
                queue.close();
                for job in queue.jobs() {
                    queue.remove(&job.id);
                }
                return Err(e);
            }
        }
        Ok(going.quietly.as_ref().map(|files| lock(files).clone()).unwrap_or_default())
    }

    /// Ends when all of them have ended.
    fn get_all(
        &self,
        links: &[String],
        options: &EngineOptions,
        queue: &DownloadQueue,
        going: &Going,
        free: &Receiver<()>,
    ) -> Result<(), Error> {
        let mut count = 0;
        for link in links {
            let mut jobs = Vec::new();
            for job in self.look_up(link, queue)? {
                let there = if self.has("--again") { None } else { queue.already_there(&job.key()) };
                let there = there.filter(|there| self.is_asked_for(there, &job, options));
                if self.run.has_option(&Opt::DRY_RUN) {
                    self.plan(&job, there.is_some())?;
                } else if let Some(there) = there {
                    self.run.note("Already there:");
                    going.got(self.run, &job, &[there], true);
                } else {
                    jobs.push(job);
                }
            }
            if jobs.is_empty() {
                continue;
            }
            if let Some(file) = self.target.file.as_deref().filter(|file| paths::is_file(file)) {
                self.run.confirm(&format!("Replace {file}?"))?;
            }
            count += jobs.len();
            {
                let mut known = lock(&going.count);
                known.all += jobs.len();
                known.titles.extend(jobs.iter().map(|job| (job.id.clone(), job.title.clone())));
            }
            if let Some(at) = self.start_at {
                let at = the_list::on_the_wall(at);
                self.run.note(&format!("It starts at {at}. This command has to go on running until then."));
            }
            queue.add(jobs);
        }
        for _ in 0..count {
            self.stop.check()?;
            _ = free.recv();
        }
        // The last one to wake this up may have been the stop.
        Ok(self.stop.check()?)
    }

    /// Only when it is where it was asked for: a script that wants it in another folder gets it there.
    fn is_asked_for(&self, there: &str, job: &Job, options: &EngineOptions) -> bool {
        match &self.target.file {
            Some(file) => there == file,
            None => {
                paths::folder_of(there).as_deref() == Some(paths::trimmed(&job.folder))
                    || options.names.contains('/') && paths::is_below(there, &job.folder)
            }
        }
    }

    fn plan(&self, job: &Job, is_there: bool) -> Result<(), Error> {
        let choice = &self.choice;
        let quality = if choice.audio_only {
            let rate = choice.audio_rate.map(|rate| format!(" {rate}")).unwrap_or_default();
            format!("{}{rate}", choice.audio.name().to_ascii_lowercase())
        } else if let Some(height) = choice.max_height {
            format!("{height}p")
        } else {
            if choice.any_codec { "best" } else { "plays everywhere" }.to_owned()
        };
        let row = PlanRow {
            link: job.link.clone(),
            title: job.title.clone(),
            folder: job.folder.clone(),
            quality,
            bytes: job.expected_bytes,
            seconds: job.seconds,
            already_there: is_there,
        };
        self.run.result(&row, |p| {
            let start = if is_there { "Is there already" } else { "Would get" };
            let bytes = p.bytes.map(|bytes| format!(", about {}", sizes::say(bytes))).unwrap_or_default();
            format!("{start}: {}, {}{bytes}, in {}", p.title, p.quality, p.folder)
        })
    }
}

impl Going {
    fn got(&self, run: &Run, job: &Job, files: &[String], before: bool) {
        if let Some(quietly) = &self.quietly {
            return lock(quietly).extend_from_slice(files);
        }
        for file in files {
            let row = GotRow {
                link: job.link.clone(),
                title: Some(job.title.clone()),
                output: Some(file.clone()),
                bytes: fs::metadata(file).ok().map(|about| about.len()),
                seconds: job.seconds,
                already_there: before.then_some(true),
                ..GotRow::default()
            };
            _ = run.result(&row, |_| file.clone());
        }
    }

    fn progress(&self, run: &Run, id: &str, p: &JobProgress) {
        let (title, place) = {
            let count = lock(&self.count);
            let place = format!("{} of {}  ", (count.over + 1).min(count.all), count.all);
            (count.titles.get(id).cloned().unwrap_or_default(), if count.all > 1 { place } else { String::new() })
        };
        match p.share.filter(|_| p.step == Step::Loading) {
            Some(share) => {
                let speed = p.bytes_per_second.map(|speed| format!("{}/s  ", sizes::say(speed as i64)));
                let left = p.seconds_left.map(|left| format!("{} left  ", times::say(left)));
                let (speed, left) = (speed.unwrap_or_default(), left.unwrap_or_default());
                run.progress((share * 1000.0) as i64, 1000, &format!("{place}{speed}{left}{title}"));
            }
            None => run.progress(0, 0, &format!("{place}{}  {title}", say(p))),
        }
    }

    fn ended(&self, run: &Run, job: &Job) {
        if !job.note.is_empty() {
            run.note(&format!("{}: {}", job.title, job.note));
        }
        if job.state == JobState::Done {
            self.got(run, job, &self.put_in_place(run, &job.files), false);
        } else {
            let kind = job.failure.unwrap_or(FailureKind::Unknown);
            let failure = Failure { kind, remedy: job.remedy, detail: job.failure_detail.clone() };
            did_not_work(run, &job.link, &job.title, &failure);
        }
        lock(&self.count).over += 1;
    }

    /// The engine never writes over a file, and gives it a number instead. Whoever named the file has said yes to that.
    fn put_in_place(&self, run: &Run, files: &[String]) -> Vec<String> {
        let (Some(wanted), [file]) = (&self.wanted, files) else { return files.to_vec() };
        if file == wanted {
            return files.to_vec();
        }
        let end = paths::extension(wanted);
        if !odd_base::text::same(paths::extension(file), end) {
            run.note(&format!("This one does not fit into a {end} file."));
            return files.to_vec();
        }
        match fs::rename(file, wanted) {
            Ok(()) => vec![wanted.clone()],
            Err(e) => {
                // .NET only names the path for some of them.
                run.fail(wanted, &files::trouble(e, "").to_string());
                files.to_vec()
            }
        }
    }
}

fn say(progress: &JobProgress) -> String {
    let known = match progress.step {
        Step::Joining => "Joining",
        Step::MakingAudio => "Making the sound file",
        Step::WritingDetails => "Writing the details",
        Step::Cutting => "Cutting",
        Step::Converting => "Converting",
        Step::Finishing => "Finishing",
        Step::Recording if progress.bytes == 0 => "Waiting for the stream",
        Step::Recording => {
            let time = times::say(progress.recorded.unwrap_or(0.0).floor());
            return format!("Recording  {time}  {}", sizes::say(progress.bytes));
        }
        Step::Loading if progress.bytes > 0 => return sizes::say(progress.bytes),
        Step::Loading => "Starting",
    };
    known.to_owned()
}

/// Where the file is until it has gone through the pipe.
struct PipeFolder(PathBuf);

impl PipeFolder {
    fn remove(&self) -> std::io::Result<()> {
        if self.0.is_dir() { fs::remove_dir_all(&self.0) } else { Ok(()) }
    }
}

impl Drop for PipeFolder {
    fn drop(&mut self) {
        _ = self.remove();
    }
}

fn copy(file: &str, to: &mut Output, stop: &Stop) -> Result<(), Error> {
    let mut from = files::open(file)?;
    let mut piece = vec![0; 128 * 1024];
    loop {
        stop.check()?;
        match from.read(&mut piece)? {
            0 => return Ok(()),
            count => to.write_all(&piece[..count])?,
        }
    }
}

fn twelve_letters() -> String {
    format!("{:016x}", RandomState::new().hash_one(std::process::id()))[..12].to_owned()
}
