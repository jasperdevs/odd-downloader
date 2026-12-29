//! Where each helper comes from: its makers' own releases, with the checksums they publish.

use crate::tool_store::safe_version;
use crate::{Error, Stop, Web, signed_list};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tool {
    YtDlp,
    Ffmpeg,
    Deno,
}

impl Tool {
    pub const ALL: [Self; 3] = [Self::YtDlp, Self::Ffmpeg, Self::Deno];

    /// As its makers write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "FFmpeg",
            Self::Deno => "Deno",
        }
    }

    /// The name of its folder.
    pub fn folder(self) -> &'static str {
        match self {
            Self::YtDlp => "ytdlp",
            Self::Ffmpeg => "ffmpeg",
            Self::Deno => "deno",
        }
    }
}

/// One file to get, and the SHA-256 it must have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolFile {
    pub address: String,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRelease {
    pub tool: Tool,
    pub version: String,
    pub files: Vec<ToolFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    MacOs,
    Linux,
}

impl System {
    pub const HERE: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_vendor = "apple") {
        Self::MacOs
    } else {
        Self::Linux
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    X64,
    X86,
    Arm64,
}

impl Processor {
    /// The one of the computer, also when this program was made for another one.
    #[cfg(windows)]
    pub fn here() -> Self {
        use windows_sys::Win32::System::SystemInformation::{IMAGE_FILE_MACHINE_ARM64, IMAGE_FILE_MACHINE_I386};
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
        let (mut program, mut computer) = (0, 0);
        // SAFETY: both places live through the call, and the handle is always valid.
        let told = unsafe { IsWow64Process2(GetCurrentProcess(), &mut program, &mut computer) } != 0;
        match computer {
            IMAGE_FILE_MACHINE_ARM64 if told => Self::Arm64,
            IMAGE_FILE_MACHINE_I386 if told => Self::X86,
            _ if told => Self::X64,
            _ => Self::of_program(),
        }
    }

    #[cfg(not(windows))]
    pub fn here() -> Self {
        Self::of_program()
    }

    fn of_program() -> Self {
        match std::env::consts::ARCH {
            "aarch64" => Self::Arm64,
            "x86" => Self::X86,
            _ => Self::X64,
        }
    }
}

pub struct ToolSources {
    web: Arc<dyn Web>,
    system: System,
    processor: Processor,
    musl: bool,
}

impl ToolSources {
    /// For this computer.
    pub fn new(web: Arc<dyn Web>) -> Self {
        Self::for_computer(web, System::HERE, Processor::here(), cfg!(target_env = "musl"))
    }

    pub fn for_computer(web: Arc<dyn Web>, system: System, processor: Processor, musl: bool) -> Self {
        Self { web, system, processor, musl }
    }

    /// `daily`: yt-dlp's daily build instead of the monthly one. Its makers recommend it when a site has just changed.
    pub fn latest(&self, tool: Tool, daily: bool, stop: &Stop) -> Result<ToolRelease, Error> {
        match tool {
            Tool::YtDlp => self.yt_dlp(daily, stop),
            Tool::Deno => self.deno(stop),
            Tool::Ffmpeg if self.system == System::Windows => self.ffmpeg_for_windows(stop),
            Tool::Ffmpeg => self.ffmpeg_for_others(stop),
        }
    }

    /// The folder builds: they start faster than the single file, which unpacks itself into the temp folder every time
    /// and is what antivirus programs complain about.
    pub(crate) fn yt_dlp_asset(&self) -> &'static str {
        match (self.system, self.processor, self.musl) {
            (System::MacOs, ..) => "yt-dlp_macos.zip",
            (System::Windows, Processor::Arm64, _) => "yt-dlp_win_arm64.zip",
            (System::Windows, Processor::X86, _) => "yt-dlp_win_x86.zip",
            (System::Windows, ..) => "yt-dlp_win.zip",
            (System::Linux, Processor::Arm64, false) => "yt-dlp_linux_aarch64.zip",
            (System::Linux, Processor::Arm64, true) => "yt-dlp_musllinux_aarch64.zip",
            (System::Linux, _, false) => "yt-dlp_linux.zip",
            (System::Linux, _, true) => "yt-dlp_musllinux.zip",
        }
    }

    fn yt_dlp(&self, daily: bool, stop: &Stop) -> Result<ToolRelease, Error> {
        let home =
            if daily { "https://github.com/yt-dlp/yt-dlp-nightly-builds" } else { "https://github.com/yt-dlp/yt-dlp" };
        let latest = self.web.redirect(&format!("{home}/releases/latest"), stop)?;
        let version = last_part(&latest);
        if !is_yt_dlp_version(version) {
            return Err(Error::tool(format!("Not a version of yt-dlp: {version}")));
        }

        let folder = format!("{home}/releases/download/{version}/");
        let sums = self.web.bytes(&format!("{folder}SHA2-256SUMS"), stop)?;
        let signature = self.web.bytes(&format!("{folder}SHA2-256SUMS.sig"), stop)?;
        if !signed_list::is_from_yt_dlp(&sums, &signature) {
            return Err(Error::tool("The checksums of yt-dlp are not signed by its key."));
        }

        let asset = self.yt_dlp_asset();
        let hash = hash_of(&String::from_utf8_lossy(&sums), asset)?;
        let files = vec![ToolFile { address: folder + asset, hash }];
        Ok(ToolRelease { tool: Tool::YtDlp, version: version.into(), files })
    }

    fn deno(&self, stop: &Stop) -> Result<ToolRelease, Error> {
        const HOME: &str = "https://github.com/denoland/deno";
        let latest = self.web.redirect(&format!("{HOME}/releases/latest"), stop)?;
        let version = last_part(&latest);
        let number =
            version.strip_prefix('v').filter(|n| has_numbers(n, &[1..=usize::MAX, 1..=usize::MAX, 1..=usize::MAX]));
        let number = number.ok_or_else(|| Error::tool(format!("Not a version of Deno: {version}")))?;

        let processor = if self.processor == Processor::Arm64 { "aarch64" } else { "x86_64" };
        let system = match self.system {
            System::Windows => "pc-windows-msvc",
            System::MacOs => "apple-darwin",
            System::Linux => "unknown-linux-gnu",
        };
        let address = format!("{HOME}/releases/download/{version}/deno-{processor}-{system}.zip");
        // On Windows this file is what PowerShell prints, elsewhere the usual "hash  name". Both hold one hash.
        let hash = self.only_hash_at(&format!("{address}.sha256sum"), stop)?;
        Ok(ToolRelease { tool: Tool::Deno, version: number.into(), files: vec![ToolFile { address, hash }] })
    }

    fn ffmpeg_for_windows(&self, stop: &Stop) -> Result<ToolRelease, Error> {
        // yt-dlp's own builds. The one with libraries is less than half the download of the other.
        const FOLDER: &str = "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/";
        let asset = match self.processor {
            Processor::Arm64 => "ffmpeg-master-latest-winarm64-gpl-shared.zip",
            Processor::X86 => "ffmpeg-master-latest-win32-gpl-shared.zip",
            Processor::X64 => "ffmpeg-master-latest-win64-gpl-shared.zip",
        };
        let sums = self.web.bytes(&format!("{FOLDER}checksums.sha256"), stop)?;
        let hash = hash_of(&String::from_utf8_lossy(&sums), asset)?;
        // These files keep their names and are replaced every day, so the hash is the version.
        let version = hash[..12].to_owned();
        Ok(ToolRelease {
            tool: Tool::Ffmpeg,
            version,
            files: vec![ToolFile { address: format!("{FOLDER}{asset}"), hash }],
        })
    }

    fn ffmpeg_for_others(&self, stop: &Stop) -> Result<ToolRelease, Error> {
        // yt-dlp makes no builds for the Mac, and those for Linux come in a format .NET could not open.
        const HOME: &str = "https://ffmpeg.martin-riedl.de/";
        let system = if self.system == System::MacOs { "macos" } else { "linux" };
        let processor = if self.processor == Processor::Arm64 { "arm64" } else { "amd64" };
        let mut files = Vec::new();
        let mut version = String::new();
        for name in ["ffmpeg.zip", "ffprobe.zip"] {
            let latest = format!("{HOME}redirect/latest/{system}/{processor}/release/{name}");
            let address = self.web.redirect(&latest, stop)?;
            if !address.starts_with(HOME) {
                return Err(Error::tool(format!("FFmpeg moved to {address}")));
            }
            let hash = self.only_hash_at(&format!("{address}.sha256"), stop)?;
            version = address.rsplit('/').nth(1).unwrap_or_default().to_owned();
            files.push(ToolFile { address, hash });
        }
        Ok(ToolRelease { tool: Tool::Ffmpeg, version: safe_version(&version)?, files })
    }

    fn only_hash_at(&self, address: &str, stop: &Stop) -> Result<String, Error> {
        only_hash(&String::from_utf8_lossy(&self.web.bytes(address, stop)?))
    }
}

fn last_part(address: &str) -> &str {
    address.rsplit('/').next().unwrap_or_default()
}

/// "2026.12.12", and for a daily one "2026.12.22.232701".
fn is_yt_dlp_version(version: &str) -> bool {
    has_numbers(version, &[4..=4, 1..=2, 1..=2]) || has_numbers(version, &[4..=4, 1..=2, 1..=2, 1..=6])
}

/// Numbers with dots between them, each with this many digits.
fn has_numbers(text: &str, digits: &[std::ops::RangeInclusive<usize>]) -> bool {
    let parts: Vec<_> = text.split('.').collect();
    parts.len() == digits.len()
        && parts.iter().zip(digits).all(|(p, d)| d.contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

pub(crate) fn hash_of(list: &str, name: &str) -> Result<String, Error> {
    let found = list.split('\n').filter_map(|line| line.trim().split_once(' ')).find(|(hash, file)| {
        file.trim().trim_start_matches('*') == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
    });
    found.map(|(hash, _)| hash.to_ascii_lowercase()).ok_or_else(|| Error::tool(format!("No checksum for {name}")))
}

pub(crate) fn only_hash(text: &str) -> Result<String, Error> {
    let runs = text.split(|c: char| !c.is_ascii_hexdigit());
    let found: Vec<_> = runs.flat_map(|run| (0..run.len() / 64).map(move |i| &run[i * 64..][..64])).collect();
    match found[..] {
        [one] => Ok(one.to_ascii_lowercase()),
        _ => Err(Error::tool(format!("Not one checksum but {}", found.len()))),
    }
}
