//! What every backend's field does alike: where its text stands, and what a key takes of a letter that is several
//! characters, and where the caret is once the program has changed the text.
//!
//! What is erased is as in Chrome, measured on 2026-12-22. Delete takes a whole letter. Backspace takes a whole emoji,
//! however many characters it is, and of any other letter only its last character: a mark, or a sound of a syllable, may
//! be all that was mistyped.

use crate::Rect;

/// Between a field's side and its text.
const SIDE: f32 = 8.0;

/// Where the text of a field stands, whose lines are this high: as many whole lines as the field has room for, in its
/// middle, so that none shows in part. A field that doesn't take several has one.
pub fn text_place(field: Rect, line: f32, has_lines: bool) -> Rect {
    let count = if has_lines {
        // A little more than its height, so that no rounding costs it a line.
        ((field.height() + 0.1) / line).floor().max(1.0)
    } else {
        1.0
    };
    field.inset(SIDE, ((field.height() - count * line) / 2.0).max(0.0))
}

/// Whether a character makes the letter that it is in an emoji.
fn is_of_emoji(letter: char) -> bool {
    matches!(letter,
        '\u{20E3}' | '\u{FE0F}' | '\u{1F1E6}'..='\u{1F1FF}' | '\u{1F000}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}'
    )
}

/// How much Backspace takes of the end of the letter before the caret, in bytes. The backend knows its text's letters.
pub fn taken_back(letter: &str) -> usize {
    if letter.contains(is_of_emoji) {
        letter.len()
    } else {
        letter.chars().next_back().map_or(0, char::len_utf8)
    }
}

/// Where the caret goes that was at `at` of a text, once the program shows another in its place, in bytes. Where only
/// what stands before the text came or went, as a message that is given back does, it stays at its letters. Else it goes to
/// the end, as a browser's does.
pub fn caret_after(was: &str, now: &str, at: usize) -> usize {
    let after = was.len().saturating_sub(at);
    if now.ends_with(was) || was.ends_with(now) {
        now.len().saturating_sub(after)
    } else {
        now.len()
    }
}
