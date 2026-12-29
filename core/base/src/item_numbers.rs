//! Which videos of a list: "1-5,8".

use crate::text::read_whole;
use crate::{Wrong, wrong};
use std::collections::BTreeSet;

pub fn read(text: &str) -> Result<BTreeSet<i32>, Wrong> {
    let mut numbers = BTreeSet::new();
    for piece in text.split(',').map(str::trim).filter(|piece| !piece.is_empty()) {
        let (first, last) = piece.split_once('-').unwrap_or((piece, piece));
        match (read_whole(first), read_whole(last)) {
            (Some(first @ 1..), Some(last @ ..=100_000)) if first <= last => numbers.extend(first..=last),
            _ => return wrong(format!("\"{text}\" is not a list of numbers such as 1-5,8.")),
        }
    }
    if numbers.is_empty() { wrong("Numbers such as 1-5,8 are needed.") } else { Ok(numbers) }
}
