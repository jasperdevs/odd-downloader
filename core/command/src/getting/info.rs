//! info and search: they only show something.

use super::{Getting, did_not_work, value};
use crate::NEW_LINE;
use crate::rows::{ChapterRow, FoundRow, InfoRow, QualityRow, VideoRow};
use odd_base::choices;
use odd_base::failure_words::{name, sentence};
use odd_base::media_info::MediaInfo;
use odd_base::{sizes, text, times};
use odd_commands::{Error, Opt};
use odd_queue::FetchError;

impl Getting<'_> {
    pub fn info(&self) -> Result<(), Error> {
        let run = self.run;
        for link in self.links()? {
            run.progress(0, 0, &format!("Looking at {link}"));
            let failure = match self.fetcher.look_up(&link, self.has("--playlist"), &self.options, &self.stop) {
                Ok(info) => {
                    self.show(&link, &info)?;
                    continue;
                }
                Err(FetchError::Failed(failure)) => failure,
                Err(e) => return Err(e.into()),
            };
            let message = sentence(failure.kind);
            if run.has_option(&Opt::JSON) {
                let row = InfoRow {
                    link: link.clone(),
                    error: Some(name(failure.kind)),
                    message: Some(message.clone()),
                    detail: Some(failure.detail.clone()),
                    ..InfoRow::default()
                };
                run.result(&row, |_| String::new())?;
            }
            run.fail(&link, &message);
            if !failure.detail.is_empty() {
                run.note(&format!("  {}", failure.detail));
            }
        }
        Ok(())
    }

    fn show(&self, link: &str, info: &MediaInfo) -> Result<(), Error> {
        let offers = choices::video_offers(info);
        let or = |text: &str, other: &str| if text.is_empty() { other } else { text }.to_owned();
        let videos = info.entries.iter().map(|entry| VideoRow {
            number: entry.number,
            title: entry.title.clone(),
            link: or(&entry.link, &info.link),
            seconds: entry.seconds,
        });
        let qualities = offers.iter().map(|offer| QualityRow {
            height: offer.height,
            frames_per_second: offer.frames_per_second,
            codec: offer.codec,
            bytes: offer.bytes,
            plays_everywhere: offer.plays_everywhere,
        });
        let chapters =
            info.chapters.iter().map(|one| ChapterRow { title: one.title.clone(), start: one.start, end: one.end });
        let is_video = !info.is_list;
        let row = InfoRow {
            link: or(&info.link, link),
            title: Some(info.title.clone()),
            site: Some(info.site.clone()),
            by: Some(info.uploader.clone()),
            seconds: info.seconds,
            live: Some(name(info.live)),
            videos: info.is_list.then(|| videos.collect()),
            qualities: is_video.then(|| qualities.collect()),
            chapters: is_video.then(|| chapters.collect()),
            subtitles: is_video.then(|| info.subtitle_languages.clone()),
            ..InfoRow::default()
        };
        self.run.result(&row, |_| {
            let count = if info.is_list { format!("{} videos", info.entries.len()) } else { String::new() };
            let about =
                [info.uploader.clone(), info.site.clone(), info.seconds.map_or(String::new(), times::say), count];
            let about: Vec<_> = about.into_iter().filter(|part| !part.is_empty()).collect();
            let mut lines = vec![info.title.clone(), format!("  {}", about.join(", "))];
            lines.extend(info.entries.iter().map(|entry| {
                let length = entry.seconds.map(|seconds| format!("  {}", times::say(seconds)));
                format!("  {:4}  {}{}", entry.number, entry.title, length.unwrap_or_default())
            }));
            lines.extend(offers.iter().map(|offer| {
                let height = offer.height.map_or("Video".to_owned(), |height| format!("{height}p"));
                let speed = offer.frames_per_second.filter(|speed| *speed > 30).map(|speed| format!("{speed} fps"));
                let guess = if offer.size_is_guess { "about " } else { "" };
                let bytes = offer.bytes.map(|bytes| format!("{guess}{}", sizes::say(bytes)));
                let warning = if offer.plays_everywhere { "" } else { "  may not play on older devices" };
                let (speed, bytes) = (speed.unwrap_or_default(), bytes.unwrap_or_default());
                format!("  {height:7}{speed:8}{:7}{bytes}{warning}", offer.codec)
            }));
            lines.extend(info.chapters.iter().map(|one| format!("  {:>7}  {}", times::say(one.start), one.title)));
            if !info.subtitle_languages.is_empty() {
                lines.push(format!("  Subtitles: {}", info.subtitle_languages.join(", ")));
            }
            lines.iter().map(|line| line.trim_end()).collect::<Vec<_>>().join(NEW_LINE)
        })
    }

    pub fn search(&self) -> Result<(), Error> {
        let run = self.run;
        let words = run.words().join(" ");
        let site = value(run, "--on").map_or("youtube".to_owned(), text::lower);
        run.progress(0, 0, "Searching");
        let most = run.number("--most", 1, 100)?.unwrap_or(10);
        let found = match self.fetcher.search(&words, &site, most, &self.options, &self.stop) {
            Ok(found) => found.entries,
            Err(FetchError::Failed(failure)) => {
                did_not_work(run, &words, "", &failure);
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };
        if found.is_empty() {
            run.note("Nothing was found.");
        }
        found.into_iter().try_for_each(|one| {
            let row = FoundRow {
                number: one.number,
                title: one.title,
                link: one.link,
                by: Some(one.uploader).filter(|by| !by.is_empty()),
                seconds: one.seconds,
                picture: one.picture,
            };
            run.result(&row, |r| {
                let by = r.by.as_ref().map(|by| format!(", {by}")).unwrap_or_default();
                let length = r.seconds.map(|seconds| format!("  {}", times::say(seconds))).unwrap_or_default();
                format!("{:3}  {}{by}{length}{NEW_LINE}     {}", r.number, r.title, r.link)
            })
        })
    }
}
