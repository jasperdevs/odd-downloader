//! How much a file is, in words.

use crate::text::rounded;

/// As the system shows it: Windows counts a megabyte as 1024 × 1024, the others as a million.
pub fn say(bytes: i64) -> String {
    say_with(bytes, ".")
}

/// The same with the sign that stands before tenths in the language of the person. .NET knows it, and Rust does not.
pub fn say_with(bytes: i64, point: &str) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let step = if cfg!(windows) { 1024.0 } else { 1000.0 };
    let mut value = bytes.max(0) as f64;
    let mut unit = 0;
    while value >= step && unit < UNITS.len() - 1 {
        value /= step;
        unit += 1;
    }
    let number = rounded(value, usize::from(unit >= 2 && value < 10.0));
    format!("{} {}", number.replace('.', point), UNITS[unit])
}
