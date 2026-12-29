//! Times as people type them: 90, 1:30, 1:02:03, 1:30.5.

pub fn read(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.0;
    for (at, part) in parts.iter().enumerate() {
        let value = number(part, at + 1 == parts.len())?;
        if at > 0 && value >= 60.0 {
            return None;
        }
        total = total * 60.0 + value;
    }
    (total < 1_000_000.0).then_some(total)
}

/// Only digits, and in the last part a point. .NET takes "-Infinity" too.
fn number(text: &str, last: bool) -> Option<f64> {
    let text = text.trim_end_matches('\0');
    if text.eq_ignore_ascii_case("-infinity") {
        return Some(f64::NEG_INFINITY);
    }
    let good = text.bytes().all(|b| b.is_ascii_digit() || last && b == b'.');
    if good { text.parse().ok() } else { None }
}

pub fn say(seconds: f64) -> String {
    let whole = seconds.max(0.0).round_ties_even() as i64;
    if whole >= 3600 {
        format!("{}:{:02}:{:02}", whole / 3600, whole / 60 % 60, whole % 60)
    } else {
        format!("{}:{:02}", whole / 60, whole % 60)
    }
}
