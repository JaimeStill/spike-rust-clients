//! Characters that show nothing themselves and change how the rest shows, such as one that turns the direction of what
//! follows, by which `cod.exe` can show as `exe.doc`. What comes from outside is shown with each of them marked.

/// Whether a character is such a one, or a control character.
pub fn is_hidden(it: char) -> bool {
    it.is_control()
        || matches!(it, '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
            | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
            | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E0FFF}')
}

/// Whether one is hidden and does nothing but join letters or pick their form, as names in several scripts and emoji need.
fn joins(it: char) -> bool {
    matches!(it, '\u{34F}' | '\u{180B}'..='\u{180D}' | '\u{180F}' | '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}'
        | '\u{E0100}'..='\u{E01EF}')
}

/// A name as it can be shown: whole and on one line, with a mark in the place of each hidden character but those that
/// join letters or pick their form.
pub fn marked(name: &str) -> String {
    let mark = |it| {
        if is_hidden(it) && !joins(it) {
            char::REPLACEMENT_CHARACTER
        } else {
            it
        }
    };
    name.chars().map(mark).collect()
}
