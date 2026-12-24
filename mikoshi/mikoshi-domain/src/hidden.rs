//! Characters that show nothing themselves and change how the rest shows, such as one that turns the direction of what
//! follows, by which `cod.exe` can show as `exe.doc`. What comes from outside is shown with each of them marked.
//!
//! Which they are is Unicode's to say, by the tables of the ICU data that the build has: so they follow its version, and no
//! list here has to.

use icu_properties::props::{DefaultIgnorableCodePoint, GeneralCategory};
use icu_properties::{CodePointMapData, CodePointSetData};

/// How many spaces in a row are more than a text needs. More can put what follows at the start of a line, as if it were a
/// new one, and of the client's own words.
const SPACES: usize = 16;

/// Whether a character is such a one, a control character, or a space other than the common one, which looks the same or
/// like nothing.
pub fn is_hidden(it: char) -> bool {
    use GeneralCategory as Is;
    if it.is_ascii() {
        return it.is_ascii_control();
    }
    let category = CodePointMapData::<GeneralCategory>::new().get(it);
    let is_blank = matches!(
        category,
        Is::Control | Is::Format | Is::LineSeparator | Is::ParagraphSeparator | Is::SpaceSeparator
    );
    // The empty pattern of Braille is a symbol to Unicode, and shows nothing.
    is_blank
        || it == '\u{2800}'
        || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(it)
}

/// How many spaces `text` begins with, where they are more than a text needs.
pub(crate) fn long_space(text: &str) -> Option<usize> {
    let count = text.bytes().take_while(|it| *it == b' ').count();
    (count > SPACES).then_some(count)
}

/// Whether one is hidden and does nothing but join letters or pick their form, as names in several scripts and emoji need.
fn joins(it: char) -> bool {
    matches!(it, '\u{34F}' | '\u{180B}'..='\u{180D}' | '\u{180F}' | '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}'
        | '\u{E0100}'..='\u{E01EF}')
}

/// Whether it is a space, of whatever width.
fn is_space(it: char) -> bool {
    CodePointMapData::<GeneralCategory>::new().get(it) == GeneralCategory::SpaceSeparator
}

/// A name that a person or their computer gave, such as a file's, as it can be shown: whole and on one line. A space of any
/// width shows as the common one, since macOS itself puts a narrow one in a screenshot's name. A mark stands in the place of
/// each other hidden character but those that join letters or pick their form, and of each long run of spaces.
pub fn marked(name: &str) -> String {
    let as_common = |it| if is_space(it) { ' ' } else { it };
    marked_strictly(&name.chars().map(as_common).collect::<String>())
}

/// The same for a name that is to be told from every other, such as a tool's or an agent's where a person decides on what it
/// does: a space other than the common one has a mark too.
pub fn marked_strictly(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(letter) = rest.chars().next() {
        if let Some(count) = long_space(rest) {
            out.push(char::REPLACEMENT_CHARACTER);
            rest = &rest[count..];
            continue;
        }
        let is_marked = is_hidden(letter) && !joins(letter);
        out.push(if is_marked {
            char::REPLACEMENT_CHARACTER
        } else {
            letter
        });
        rest = &rest[letter.len_utf8()..];
    }
    out
}
