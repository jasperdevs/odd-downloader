//! For "Copy as command" in the window.

use crate::word::WORD;

/// A line that can be pasted: for PowerShell on Windows, for bash, zsh, and fish elsewhere.
pub fn line<T: AsRef<str>>(program: &str, words: impl IntoIterator<Item = T>) -> String {
    line_for(program, words, cfg!(windows))
}

/// The same for the one or the other, on every system.
pub fn line_for<T: AsRef<str>>(program: &str, words: impl IntoIterator<Item = T>, powershell: bool) -> String {
    let mut to = program.to_owned();
    for word in words {
        let word = word.as_ref();
        to.push(' ');
        if is_plain(word) {
            to += word;
            continue;
        }
        to.push('\'');
        for letter in word.chars() {
            match letter {
                // PowerShell takes the curly ones for quotes as well.
                '\'' | '‘' | '’' | '‚' | '‛' if powershell => to.extend([letter, letter]),
                '\'' => to += "'\\''",
                _ => to.push(letter),
            }
        }
        to.push('\'');
    }
    to
}

fn is_plain(word: &str) -> bool {
    // As in C#, where "$" also stands before a last \n.
    let word = word.strip_suffix('\n').unwrap_or(word);
    !word.is_empty() && word.chars().all(|letter| "./:=+-".contains(letter) || is_word(letter))
}

fn is_word(letter: char) -> bool {
    if letter.is_ascii() {
        return letter.is_ascii_alphanumeric() || letter == '_';
    }
    let Ok(unit) = u16::try_from(u32::from(letter)) else { return false };
    let place = WORD.partition_point(|(_, last)| *last < unit);
    WORD.get(place).is_some_and(|(first, _)| *first <= unit)
}
