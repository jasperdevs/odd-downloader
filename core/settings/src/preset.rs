//! Choices under a name: "Podcast" is the sound as M4A, in the folder for podcasts.

use crate::read_json::{at, flag, maybe, named, number, object, text};
use crate::{Preferences, Settings};
use odd_base::choices::{AudioKind, SponsorParts, VideoKind};
use odd_base::{Named, Wrong};
use serde::ser::{SerializeStruct, Serializer};

pub const MOST: usize = 50;
pub const LONGEST_NAME: usize = 60;

// What a command can ask an open window to do with one.
pub const SAVE: &str = "save-preset";
pub const REMOVE: &str = "remove-preset";
pub const USE: &str = "use-preset";

/// Does one of these. Without a preset of this name, only [`SAVE`] does something.
pub fn act(settings: &Settings, what: &str, name: &str) {
    if what == SAVE {
        return settings.save_preset(name);
    }
    let Some(one) = settings.find_preset(name) else { return };
    settings.change(|s| if what == REMOVE { s.presets.retain(|p| *p != one) } else { one.put_into(s) });
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preset {
    pub name: String,
    pub audio_only: bool,
    pub max_height: Option<i32>,
    pub any_codec: bool,
    pub video: VideoKind,
    pub only_subtitles: bool,
    pub audio: AudioKind,
    pub audio_rate: Option<i32>,
    pub sponsors: SponsorParts,
    /// None when the file does not say. That counts as empty, and is written as it was.
    pub yt_dlp_options: Option<String>,
    /// As in the settings: empty for the Downloads folder. None as above.
    pub folder: Option<String>,
    /// Numbers for which there is no name (yet), for video, audio and sponsors. They count as the usual ones, and stay in
    /// the file.
    unknown: [Option<i32>; 3],
}

impl Preset {
    /// One for sound says nothing about videos, and one for videos nothing about sound.
    pub fn of(s: &Preferences, name: &str) -> Self {
        let one = Self {
            name: name.to_owned(),
            audio_only: s.audio_only,
            sponsors: s.sponsors,
            yt_dlp_options: Some(s.yt_dlp_options.clone()),
            folder: Some(s.folder.clone()),
            ..Default::default()
        };
        if s.audio_only {
            Self { audio: s.audio, audio_rate: s.audio_rate, ..one }
        } else {
            Self {
                max_height: s.max_height,
                any_codec: s.any_codec,
                video: s.video,
                only_subtitles: s.only_subtitles,
                ..one
            }
        }
    }

    pub fn put_into(&self, s: &mut Preferences) {
        s.audio_only = self.audio_only;
        s.sponsors = self.sponsors;
        s.yt_dlp_options = self.yt_dlp_options.clone().unwrap_or_default();
        s.folder = self.folder.clone().unwrap_or_default();
        if self.audio_only {
            s.audio = self.audio;
            s.audio_rate = self.audio_rate;
        } else {
            s.max_height = self.max_height;
            s.any_codec = self.any_codec;
            s.video = self.video;
            s.only_subtitles = self.only_subtitles;
        }
    }

    pub(crate) fn read(raw: &str) -> Result<Self, Wrong> {
        let mut one = Self::default();
        object(raw, |name, raw| {
            match name {
                "name" => one.name = text(raw)?.unwrap_or_default(),
                "audioOnly" => one.audio_only = flag(raw)?,
                "maxHeight" => one.max_height = maybe(raw, number)?,
                "anyCodec" => one.any_codec = flag(raw)?,
                "video" => (one.video, one.unknown[0]) = known(raw)?,
                "onlySubtitles" => one.only_subtitles = flag(raw)?,
                "audio" => (one.audio, one.unknown[1]) = known(raw)?,
                "audioRate" => one.audio_rate = maybe(raw, number)?,
                "sponsors" => (one.sponsors, one.unknown[2]) = known(raw)?,
                "ytDlpOptions" => one.yt_dlp_options = text(raw)?,
                "folder" => one.folder = text(raw)?,
                _ => {}
            }
            Ok(())
        })?;
        Ok(one)
    }
}

fn known<T: Named + Default>(raw: &str) -> Result<(T, Option<i32>), Wrong> {
    let number = named::<T>(raw)?;
    let is_known = usize::try_from(number).is_ok_and(|at| at < T::ALL.len());
    Ok((at(number), (!is_known).then_some(number)))
}

impl serde::Serialize for Preset {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        fn choice<S: SerializeStruct, T: Named + Default>(
            to: &mut S,
            name: &'static str,
            one: T,
            unknown: Option<i32>,
        ) -> Result<(), S::Error> {
            match unknown.filter(|_| one == T::default()) {
                Some(number) => to.serialize_field(name, &number),
                None => to.serialize_field(name, one.name()),
            }
        }
        fn some<S: SerializeStruct, T: serde::Serialize>(
            to: &mut S,
            name: &'static str,
            value: &Option<T>,
        ) -> Result<(), S::Error> {
            value.as_ref().map_or(Ok(()), |value| to.serialize_field(name, value))
        }
        let mut to = to.serialize_struct("Preset", 11)?;
        to.serialize_field("name", &self.name)?;
        to.serialize_field("audioOnly", &self.audio_only)?;
        some(&mut to, "maxHeight", &self.max_height)?;
        to.serialize_field("anyCodec", &self.any_codec)?;
        choice(&mut to, "video", self.video, self.unknown[0])?;
        to.serialize_field("onlySubtitles", &self.only_subtitles)?;
        choice(&mut to, "audio", self.audio, self.unknown[1])?;
        some(&mut to, "audioRate", &self.audio_rate)?;
        choice(&mut to, "sponsors", self.sponsors, self.unknown[2])?;
        some(&mut to, "ytDlpOptions", &self.yt_dlp_options)?;
        some(&mut to, "folder", &self.folder)?;
        to.end()
    }
}
