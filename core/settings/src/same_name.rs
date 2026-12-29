use unicode_normalization::char::decompose_compatible;

/// Whether two names are the same for a person, whatever their case. .NET asks the rules of the language for this
/// (`CurrentCultureIgnoreCase`). Here these are the ones that all languages share.
pub fn same_name(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() && !a.bytes().chain(b.bytes()).any(|b| b.is_ascii_control()) {
        return a.eq_ignore_ascii_case(b);
    }
    key(a) == key(b)
}

fn key(name: &str) -> String {
    let mut plain = String::with_capacity(name.len());
    for letter in name.chars().filter(|letter| !is_nothing(*letter)) {
        // Narrow and wide forms, and the long s, are others for .NET.
        if matches!(letter, '\u{17F}' | '\u{3000}' | '\u{FF01}'..='\u{FFEE}') {
            plain.push(letter);
        } else {
            decompose_compatible(letter, |part| plain.push(part));
        }
    }
    plain.chars().flat_map(char::to_lowercase).map(|letter| if letter == 'ς' { 'σ' } else { letter }).collect()
}

/// What nobody can see, and marks that .NET counts for nothing.
fn is_nothing(letter: char) -> bool {
    matches!(letter, '\0'..='\u{8}' | '\u{E}'..='\u{1F}' | '\u{7F}'..='\u{84}' | '\u{86}'..='\u{9F}' | '\u{AD}'
        | '\u{34F}' | '\u{591}'..='\u{5AF}' | '\u{610}'..='\u{61A}' | '\u{61C}' | '\u{640}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}')
}
