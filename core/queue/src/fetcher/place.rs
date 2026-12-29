//! Gives finished files their names, and moves them to where they belong.

use super::{disk_full, is_disk_full};
use crate::{FetchError, paths};
use odd_base::failures::{FailureKind, Remedy};
use odd_base::file_names;
use odd_base::job::{EngineOptions, Job};
use odd_base::name_pattern::{self, NameParts};
use odd_base::output::FinishedFile;
use odd_tools::{Error, Stop, safe_file};
use std::path::Path;
use std::time::SystemTime;

/// Returns where they went.
pub(super) fn all(
    job: &Job,
    files: &[FinishedFile],
    options: &EngineOptions,
    stop: &Stop,
) -> Result<Vec<String>, FetchError> {
    let mut placed = Vec::new();
    for file in files {
        let (folders, name) = name_of(job, file, options);
        let folder = folders.iter().fold(Path::new(&job.folder).to_owned(), |all, one| all.join(one));
        let path = one(&file.path, &folder, &name, stop)?;

        // Subtitles beside it have its name, so that players find them.
        if options.subtitle_files && !job.choice.only_subtitles {
            let stem = paths::stem(&file.path);
            let start = format!("{}.", stem.strip_suffix("-made").unwrap_or(stem));
            let from = Path::new(&file.path).parent().unwrap_or(Path::new(""));
            for subtitle in paths::files_in(from)? {
                let subtitle = paths::text(&subtitle);
                let rest = paths::file_name(&subtitle).strip_prefix(&start);
                if rest.is_some_and(|rest| paths::has_end(rest, ".srt")) {
                    let language = &paths::stem(&subtitle)[start.len() - 1..];
                    one(&subtitle, &folder, &format!("{}{language}", paths::stem(&path)), stop)?;
                }
            }
        }
        placed.push(path);
    }
    Ok(placed)
}

/// The folders below the one that was chosen, and the name without its end.
fn name_of(job: &Job, file: &FinishedFile, options: &EngineOptions) -> (Vec<String>, String) {
    let place = match (job.list_number, job.list_count) {
        (Some(number), Some(count)) => {
            format!("{number:0>width$}", number = number.to_string(), width = count.to_string().len())
        }
        _ => String::new(),
    };
    let quality = if job.choice.audio_only {
        paths::extension(&file.path).trim_start_matches('.').to_uppercase()
    } else {
        file.size.map(|size| format!("{size}p")).unwrap_or_default()
    };
    let has_site = !file.site.is_empty() && file.site != "Generic";
    let parts = NameParts {
        title: if job.title.is_empty() { &file.title } else { &job.title }.clone(),
        author: file.author.clone(),
        date: file.date.clone(),
        site: if has_site { &file.site } else { &job.site }.clone(),
        id: file.id.clone(),
        quality,
        playlist: job.list_title.clone(),
        number: place.clone(),
    };
    let (folders, mut name) = name_pattern::make(&options.names, &parts);
    if !place.is_empty() && !name_pattern::uses(&options.names, "number") {
        name = format!("{place} {name}");
    }
    if let Some(part) = job.choice.part.as_ref().filter(|part| !part.is_empty()) {
        let about = if part.chapters.is_empty() {
            let start = file.section_start.or(part.start).unwrap_or(0.0);
            let end = file.section_end.or(part.end).map_or("end".to_owned(), clock);
            format!("{} to {end}", clock(start))
        } else {
            file.section_title.clone()
        };
        if !about.is_empty() {
            let name_part = file_names::from_with(&name, &file.id, 110);
            name = file_names::from(&format!("{name_part} ({})", file_names::from_with(&about, "", 60)), "");
        }
    }
    // "Film.en.srt": players look for the language there.
    if job.choice.only_subtitles {
        name += paths::extension(paths::stem(&file.path));
    }
    (folders, name)
}

pub(super) fn one(from: &str, folder: &Path, name: &str, stop: &Stop) -> Result<String, FetchError> {
    let moved = safe_file::move_into_place(Path::new(from), folder, name, paths::extension(from), stop);
    let path = moved.map_err(|e| match e {
        Error::Io(e) if is_disk_full(&e) => disk_full(&e),
        Error::Io(e) => FetchError::failed(FailureKind::CannotWrite, Remedy::ChooseFolder, e.to_string()),
        e => e.into(),
    })?;
    // The day it was downloaded, so that it is at the top of the folder.
    let open = std::fs::OpenOptions::new().write(true).open(&path);
    _ = open.and_then(|file| file.set_modified(SystemTime::now()));
    Ok(paths::text(&path))
}

/// 1.02.03 or 2.03: a colon cannot be in a file name.
fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0).floor() as i64;
    if whole >= 3600 {
        format!("{}.{:02}.{:02}", whole / 3600, whole / 60 % 60, whole % 60)
    } else {
        format!("{}.{:02}", whole / 60, whole % 60)
    }
}
