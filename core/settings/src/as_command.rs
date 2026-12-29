//! "Copy as command": a download as the line that gets the same thing again.

use odd_base::choices::{SponsorParts, VideoKind};
use odd_base::job::Job;
use odd_base::{Named, text, times};

pub const PROGRAM: &str = "odddownloader";

pub fn line(job: &Job, usual_folder: &str) -> String {
    odd_commands::quote(PROGRAM, words(job, usual_folder))
}

pub fn words(job: &Job, usual_folder: &str) -> Vec<String> {
    let choice = &job.choice;
    let kind = if choice.audio_only { choice.audio.name() } else { choice.video.name() }.to_ascii_lowercase();
    let mut words = Vec::new();
    let mut add = |all: &[&str]| words.extend(all.iter().map(|&word| word.to_owned()));
    let rate = choice.audio_rate.filter(|_| choice.audio_only).map(|rate| rate.to_string());

    if let Some(file) = &job.source {
        add(&["convert", file, "--to", &kind]);
        if let Some(rate) = &rate {
            add(&["--audio-quality", rate]);
        }
        return words;
    }
    add(&[&job.link]);
    if let Some(item) = job.list_item {
        add(&["--items", &item.to_string()]);
    }
    if choice.only_subtitles {
        add(&["--only-subtitles"]);
    } else if choice.audio_only {
        add(&["--audio", &kind]);
        if let Some(rate) = &rate {
            add(&["--audio-quality", rate]);
        }
    } else if let Some(height) = choice.max_height {
        add(&["--quality", &height.to_string()]);
    } else if choice.any_codec {
        add(&["--quality", "best"]);
    }
    if !choice.audio_only && !choice.only_subtitles && choice.video != VideoKind::Mp4 {
        add(&["--format", &kind]);
    }
    if choice.sponsors != SponsorParts::Keep {
        add(&["--sponsors", &choice.sponsors.name().to_ascii_lowercase()]);
    }
    if !choice.sound_language.is_empty() {
        add(&["--audio-language", &choice.sound_language]);
    }
    if let Some(part) = &choice.part {
        for chapter in &part.chapters {
            add(&["--chapter", chapter]);
        }
        if part.chapters.is_empty() {
            for (option, time) in [("--from", part.start), ("--to", part.end)] {
                if let Some(time) = time {
                    add(&[option, &exact(time)]);
                }
            }
        }
    }
    if job.folder != usual_folder {
        add(&["--output", &job.folder]);
    }
    if !choice.more.is_empty() {
        add(&["--"]);
        choice.more.iter().for_each(|word| add(&[word]));
    }
    words
}

/// 1:20 when it is a whole second, else 80.5.
fn exact(seconds: f64) -> String {
    if seconds == seconds.floor() { times::say(seconds) } else { thousandths(seconds) }
}

/// "0.###" of .NET: from 15 digits, and a half goes away from zero.
fn thousandths(value: f64) -> String {
    let written = format!("{:.14e}", value.abs());
    let Some((digits, power)) = written.split_once('e') else { return text::number(value) };
    let (Ok(digits), Ok(power)) = (digits.replace('.', "").parse::<u64>(), power.parse::<i32>()) else {
        return text::number(value);
    };
    // The number is `digits` with 14 places behind the point, times ten to the `power`.
    let cut = (11 - power).max(0) as u32;
    let whole = match 10_u64.checked_pow(cut) {
        Some(unit) => (digits + unit / 2) / unit,
        None => 0,
    };
    let text = format!("{}.{:03}", whole / 1000, whole % 1000);
    let sign = if value < 0.0 { "-" } else { "" };
    format!("{sign}{}", text.trim_end_matches('0').trim_end_matches('.'))
}
