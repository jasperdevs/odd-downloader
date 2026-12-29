use super::{COMMAND, TerminalCommand};
use crate::file_text;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const MARK: &str = "# Made by OddDownloader";
const PROFILE_LINE: &str = "export PATH=\"$HOME/.local/bin:$PATH\" # Made by OddDownloader";

/// On Linux and macOS it is a small script in ~/.local/bin. Not a link, because the same program opens the window: the
/// script tells it that somebody is at a terminal.
pub struct Script {
    /// The app as a file that stays: an AppImage is somewhere else each time it runs.
    pub program: Option<String>,
    pub folder: PathBuf,
    pub profile: PathBuf,
}

impl Script {
    #[cfg(not(windows))]
    pub fn here() -> Self {
        let home = std::env::home_dir().unwrap_or_default();
        let app_image = std::env::var_os("APPIMAGE").map(|path| path.to_string_lossy().into_owned());
        let program = app_image.or_else(|| {
            let program = std::env::current_exe().ok()?.to_string_lossy().into_owned();
            is_installed_on_mac(&program).then_some(program)
        });
        Self { program, folder: home.join(".local").join("bin"), profile: home.join(".zprofile") }
    }

    fn file(&self) -> PathBuf {
        self.folder.join(COMMAND)
    }

    fn profile_text(&self) -> String {
        if self.profile.is_file() { file_text::read(&self.profile).unwrap_or_default() } else { String::new() }
    }
}

/// Not while it runs from the disk image, or from where a Mac puts an app that was not moved yet.
#[cfg(any(not(windows), test))]
pub(crate) fn is_installed_on_mac(program: &str) -> bool {
    program.contains(".app/Contents/") && !program.starts_with("/Volumes/") && !program.contains("/AppTranslocation/")
}

fn is_ours(file: &Path) -> bool {
    // Its second line. An own program with this name can be large, but not so large that it matters.
    file.is_file()
        && file_text::read(file).is_ok_and(|text| text.replace("\r\n", "\n").split(['\n', '\r']).nth(1) == Some(MARK))
}

impl TerminalCommand for Script {
    fn is_possible(&self) -> bool {
        self.program.is_some()
    }

    fn is_on(&self) -> bool {
        is_ours(&self.file())
    }

    fn set(&self, on: bool) -> io::Result<()> {
        let file = self.file();
        if !on {
            if is_ours(&file) {
                fs::remove_file(&file)?;
            }
            let text = self.profile_text();
            if text.contains(PROFILE_LINE) {
                let text = text.replace(&format!("{PROFILE_LINE}\n"), "").replace(PROFILE_LINE, "");
                fs::write(&self.profile, text)?;
            }
            return Ok(());
        }

        let Some(program) = &self.program else { return Ok(()) };
        fs::create_dir_all(&self.folder)?;
        if file.is_file() && !is_ours(&file) {
            return Err(io::Error::other(format!("{} is something else already.", file.display())));
        }
        let program = program.replace('\'', "'\\''");
        fs::write(&file, format!("#!/bin/sh\n{MARK}\nexec '{program}' cli \"$@\"\n"))?;
        #[cfg(unix)]
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        Ok(())
    }

    // Linux looks in ~/.local/bin by itself, once the folder is there.
    fn needs_profile(&self) -> bool {
        cfg!(target_os = "macos") && !self.profile_text().contains(".local/bin")
    }

    fn add_to_profile(&self) -> io::Result<()> {
        let text = self.profile_text();
        if text.contains(PROFILE_LINE) {
            return Ok(());
        }
        let start = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
        let mut profile = OpenOptions::new().append(true).create(true).open(&self.profile)?;
        profile.write_all(format!("{start}{PROFILE_LINE}\n").as_bytes())
    }
}
