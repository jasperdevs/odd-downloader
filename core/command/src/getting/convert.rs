//! convert: gives files that are here another form, beside the first ones.

use super::mistake;
use crate::rows::GotRow;
use crate::teller::with_teller;
use crate::{World, paths, stop_of, target, the_app};
use odd_base::choices::{self, DownloadChoice};
use odd_base::failure_words::{name, sentence};
use odd_base::failures::Failure;
use odd_base::text;
use odd_commands::{Error, Opt, Run, files};
use odd_queue::{DownloadQueue, FetchError, Fetcher};
use odd_settings::Settings;
use std::fs;
use std::sync::Arc;

pub fn convert(run: &Run, world: &World) -> Result<(), Error> {
    let Some(to) = run.value("--to") else {
        return mistake("--to is missing: mp4, mkv, webm, mp3, m4a, opus, flac, or wav.");
    };
    let end = format!(".{to}");
    let mut choice = DownloadChoice::default();
    if let Some(audio) = target::kind(&end) {
        (choice.audio_only, choice.audio) = (true, audio);
        choice.audio_rate = run.number("--audio-quality", 32, 512)?;
    } else {
        choice.video = target::kind(&end).unwrap_or_default();
    }
    if run.has("--audio-quality") && !(choice.audio_only && choices::has_rate(choice.audio)) {
        return mistake("--audio-quality is for mp3, m4a, and opus.");
    }
    let folder = run.value(Opt::OUTPUT.name).map(files::full_path).transpose()?;
    let all = run.files(0)?.iter().map(|file| files::full_path(file)).collect::<Result<Vec<_>, _>>()?;

    let stop = stop_of(run);
    let programs = world.programs();
    let fetcher = Arc::new(Fetcher::new(Arc::new(world.tools(&programs)), programs.runner.clone(), world.data()));
    let options = Settings::load(world.data()).get().to_options();
    let queue = DownloadQueue::only_list(fetcher.clone(), world.data(), options.clone());
    with_teller(run, |teller| {
        let teller = teller.clone();
        fetcher.on_tool_loading(Arc::new(move |progress| teller.say(move |run| the_app::loading(run, progress))));
        for (at, file) in all.iter().enumerate() {
            if text::same(paths::extension(file), &end) {
                run.note(&format!("{file} is one already."));
                continue;
            }
            let mut job = queue.make_conversion(file, &choice, None);
            if let Some(folder) = &folder {
                job.folder.clone_from(folder);
            }
            let place = if all.len() > 1 { format!("{} of {}  ", at + 1, all.len()) } else { String::new() };
            let what = format!("{place}{}", paths::file_name(file));
            let made = fetcher.download(
                &job,
                &options,
                &|p| match p.share {
                    Some(share) => run.progress((share * 1000.0) as i64, 1000, &what),
                    None => run.progress(0, 0, &what),
                },
                &stop,
            );
            fetcher.forget(&job);
            match made {
                Ok(made) => {
                    let output = made.files.into_iter().next().unwrap_or_default();
                    let bytes = fs::metadata(&output).ok().map(|about| about.len());
                    let (title, output) = (Some(job.title), Some(output));
                    run.result(&GotRow { title, output, bytes, ..GotRow::default() }, |r| {
                        r.output.clone().unwrap_or_default()
                    })?;
                }
                Err(FetchError::Failed(failure)) => did_not_work(run, file, &failure)?,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    })
}

fn did_not_work(run: &Run, file: &str, failure: &Failure) -> Result<(), Error> {
    let message = sentence(failure.kind);
    if run.has_option(&Opt::JSON) {
        let row = GotRow {
            title: Some(file.to_owned()),
            error: Some(name(failure.kind)),
            message: Some(message.clone()),
            detail: Some(failure.detail.clone()),
            ..GotRow::default()
        };
        run.result(&row, |_| String::new())?;
    }
    run.fail(file, &message);
    if !failure.detail.is_empty() {
        run.note(&format!("  {}", failure.detail));
    }
    Ok(())
}
