//! Gives odddownloader.exe the icon and what Windows shows under "Details". Written by hand, because it is only a few
//! numbers, and the tools for it would have to be installed.

use std::path::{Path, PathBuf};
use std::{env, fs};

const ICON: u16 = 3;
const ICONS: u16 = 14;
const VERSION: u16 = 16;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = Path::new(&variable("CARGO_MANIFEST_DIR")).join("../../src/OddDownloader/Assets/odddownloader.ico");
    println!("cargo::rerun-if-changed={}", icon.display());

    // A file of resources begins with an empty one.
    let mut all = Vec::new();
    add(&mut all, 0, 0, &[]);
    add_icon(&mut all, &fs::read(&icon).expect("the icon"));
    add(&mut all, VERSION, 1, &version());
    let file = PathBuf::from(variable("OUT_DIR")).join("details.res");
    fs::write(&file, all).expect("a file for the linker");
    println!("cargo::rustc-link-arg-bins={}", file.display());
}

fn variable(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("Cargo sets {name}"))
}

/// `RESOURCEHEADER` and what belongs to it.
fn add(to: &mut Vec<u8>, kind: u16, number: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    const ENGLISH: u16 = 0x409;
    to.extend((data.len() as u32).to_le_bytes());
    to.extend(HEADER.to_le_bytes());
    // 0xFFFF says that a number comes and no name.
    for word in [0xFFFF, kind, 0xFFFF, number, 0, 0, 0, if kind == 0 { 0 } else { ENGLISH }] {
        add_word(to, word);
    }
    to.extend([0; 8]);
    to.extend(data);
    fill(to);
}

fn add_word(to: &mut Vec<u8>, word: u16) {
    to.extend(word.to_le_bytes());
}

fn fill(to: &mut Vec<u8>) {
    to.resize(to.len().next_multiple_of(4), 0);
}

/// An .ico has a list with the place of each picture. In a program the list has their numbers instead.
fn add_icon(to: &mut Vec<u8>, icon: &[u8]) {
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut list = icon[..6].to_vec();
    for (number, entry) in (1..=count).zip(icon[6..].chunks_exact(16)) {
        let read = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().expect("four bytes")) as usize;
        let (length, place) = (read(8), read(12));
        add(to, ICON, number, &icon[place..place + length]);
        list.extend(&entry[..12]);
        add_word(&mut list, number);
    }
    add(to, ICONS, 1, &list);
}

/// `VS_VERSIONINFO` with the words of Directory.Build.props.
fn version() -> Vec<u8> {
    let version = variable("CARGO_PKG_VERSION");
    let part = |name: &str| variable(&format!("CARGO_PKG_VERSION_{name}")).parse::<u32>().expect("a number");
    let (high, low) = (part("MAJOR") << 16 | part("MINOR"), part("PATCH") << 16);
    let fixed = [0xFEEF_04BD, 0x1_0000, high, low, high, low, 0x3F, 0, 4, 1, 0, 0, 0];
    let four = format!("{version}.0");
    let words = [
        ("CompanyName", "jasperdevs"),
        ("FileDescription", "odddownloader"),
        ("FileVersion", &four),
        ("InternalName", "odddownloader.exe"),
        ("LegalCopyright", "GPL-3.0"),
        ("OriginalFilename", "odddownloader.exe"),
        ("ProductName", "OddDownloader"),
        ("ProductVersion", &version),
    ];
    let words = words.map(|(name, value)| {
        let value = wide(value);
        block(name, 1, value.len() / 2, &value, &[])
    });
    // No language, in Unicode.
    let table = block("000004b0", 1, 0, &[], &words);
    let translation = block("Translation", 0, 4, &[0, 0, 0xb0, 4], &[]);
    let inside = [block("StringFileInfo", 1, 0, &[], &[table]), block("VarFileInfo", 1, 0, &[], &[translation])];
    block("VS_VERSION_INFO", 0, fixed.len() * 4, &fixed.map(u32::to_le_bytes).concat(), &inside)
}

/// One part of it: its length, that of its value, whether that is text, its name, the value, and the parts inside.
fn block(name: &str, is_text: u16, length: usize, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let mut to = vec![0; 2];
    add_word(&mut to, length as u16);
    add_word(&mut to, is_text);
    to.extend(wide(name));
    fill(&mut to);
    to.extend(value);
    for one in inside {
        fill(&mut to);
        to.extend(one);
    }
    let whole = to.len() as u16;
    to[..2].copy_from_slice(&whole.to_le_bytes());
    to
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
