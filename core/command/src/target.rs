use crate::paths;
use odd_base::choices::{AudioKind, VideoKind};
use odd_base::{Named, text};
use odd_commands::{Error, files};
use std::path::{Path, is_separator};

const OTHERS: [&str; 7] = [".ogg", ".aac", ".mov", ".avi", ".wma", ".flv", ".ts"];

/// Where the result goes: a folder, one file under its own name, or a pipe.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Target {
    pub folder: Option<String>,
    pub file: Option<String>,
    pub pipe: bool,
}

/// The kind of file that this end stands for.
pub(crate) fn kind<T: Named>(file: &str) -> Option<T> {
    // "Original" is a choice, but no end of a name.
    paths::extension(file).strip_prefix('.').and_then(T::find).filter(|kind| kind.name() != "Original")
}

impl Target {
    /// What the end of the name says about the sound, or None for a video.
    pub fn audio(&self) -> Option<AudioKind> {
        self.file.as_deref().and_then(kind)
    }

    pub fn video(&self) -> Option<VideoKind> {
        self.file.as_deref().and_then(kind)
    }

    pub fn read(typed: Option<&str>) -> Result<Self, Error> {
        let Some(typed) = typed else { return Ok(Self::default()) };
        if typed == "-" {
            return Ok(Self { pipe: true, ..Self::default() });
        }
        let in_folder = |folder: String| Self { folder: Some(folder), ..Self::default() };
        let path = files::full_path(typed)?;
        if typed.ends_with(is_separator) || Path::new(&path).is_dir() {
            return Ok(in_folder(paths::trimmed(&path).to_owned()));
        }
        if kind::<AudioKind>(&path).is_some() || kind::<VideoKind>(&path).is_some() {
            return Ok(Self { folder: paths::folder_of(&path), file: Some(path), pipe: false });
        }
        let end = paths::extension(&path);
        if OTHERS.contains(&&*text::lower(end)) {
            return Err(Error::mistake(format!(
                "A file can end in .mp4, .mkv, .webm, .mp3, .m4a, .opus, .flac, or .wav, not in {end}. For the original sound use --audio original and a folder."
            )));
        }
        Ok(in_folder(path))
    }
}
