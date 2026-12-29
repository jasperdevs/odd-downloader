use crate::{Error, Stop, Tool};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};

/// Unpacks what is needed of a helper. Nothing gets out of the folder.
pub(crate) fn unpack(package: &Path, target: &Path, tool: Tool, stop: &Stop) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(BufReader::with_capacity(1 << 17, File::open(package)?)).map_err(unreadable)?;
    let mut buffer = vec![0; 1 << 18];
    for i in 0..zip.len() {
        stop.check()?;
        let mut entry = zip.by_index(i).map_err(unreadable)?;
        let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
        if name.ends_with('/') || !is_needed(tool, &name) {
            continue;
        }
        let wanted = if tool == Tool::Ffmpeg { last_part(&name) } else { &name };
        let path = inside(target, wanted)
            .ok_or_else(|| Error::tool(format!("A file that wants to leave its folder: {name}")))?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = create(&path, entry.unix_mode())?;
        loop {
            let read = entry.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
        }
    }
    Ok(())
}

fn unreadable(e: zip::result::ZipError) -> Error {
    match e {
        zip::result::ZipError::Io(e) => Error::Io(e),
        e => Error::Io(io::Error::new(io::ErrorKind::InvalidData, e.to_string())),
    }
}

#[cfg_attr(windows, allow(unused_variables))]
fn create(path: &Path, mode: Option<u32>) -> io::Result<File> {
    let mut how = fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if let Some(mode) = mode.map(|m| m & 0o777).filter(|m| *m != 0) {
        std::os::unix::fs::OpenOptionsExt::mode(&mut how, mode);
    }
    how.open(path)
}

fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or_default()
}

/// Where a name of an archive belongs, or None when that is not below the folder.
pub(crate) fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    let is_cut = |c| c == '/' || cfg!(windows) && c == '\\';
    // From the root, on another disk, or a hidden second part of a file.
    if name.starts_with(is_cut) || name.contains('\0') || cfg!(windows) && name.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in name.split(is_cut) {
        match part {
            "" | "." => {}
            ".." => _ = parts.pop()?,
            // Windows takes dots and spaces off the end, so this could become one of the two above.
            part if cfg!(windows) && part.trim_end_matches(['.', ' ']).is_empty() => return None,
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| folder.join(parts.iter().collect::<PathBuf>()))
}

/// Of FFmpeg only the two programs and their libraries: not the player, the manual and the headers.
fn is_needed(tool: Tool, name: &str) -> bool {
    if tool != Tool::Ffmpeg {
        return true;
    }
    let file = last_part(name);
    matches!(file, "ffmpeg" | "ffprobe" | "ffmpeg.exe" | "ffprobe.exe" | "LICENSE.txt")
        || name.contains("/bin/") && file.to_ascii_lowercase().ends_with(".dll")
}
