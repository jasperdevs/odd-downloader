//! Files as `File.ReadAllText` reads them.

use std::fs::OpenOptions;
use std::io::{self, Read};
use std::path::Path;

pub fn read(path: &Path) -> io::Result<String> {
    let mut how = OpenOptions::new();
    how.read(true);
    // As .NET: not while somebody is still writing into it.
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(
        &mut how,
        windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ,
    );
    let mut bytes = Vec::new();
    how.open(path)?.read_to_end(&mut bytes)?;
    Ok(decode(&bytes))
}

/// UTF-8, or what the mark at the start says. What is no letter becomes "�".
pub fn decode(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, 0, 0, rest @ ..] => wide(rest, u32::from_le_bytes),
        [0, 0, 0xFE, 0xFF, rest @ ..] => wide(rest, u32::from_be_bytes),
        [0xFF, 0xFE, rest @ ..] => pairs(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => pairs(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn pairs(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let (units, rest) = bytes.as_chunks();
    let mut text = String::from_utf16_lossy(&units.iter().map(|two| unit(*two)).collect::<Vec<_>>());
    if !rest.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    text
}

fn wide(bytes: &[u8], unit: fn([u8; 4]) -> u32) -> String {
    let (units, rest) = bytes.as_chunks();
    let letter = |four: &[u8; 4]| char::from_u32(unit(*four)).unwrap_or(char::REPLACEMENT_CHARACTER);
    let mut text: String = units.iter().map(letter).collect();
    if !rest.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    text
}
