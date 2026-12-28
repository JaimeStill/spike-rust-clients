//! The help: the page's keys, from the one list of them that the page hears too.

use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::{BINDINGS, KeyName};
use native_components::{Cap, Cell, Table};
use native_interface::aria::Role;
use native_interface::{Control, STEERS};
use native_view::Page;

/// What a person who uses a screen reader does to press these keys, as the web client says it.
pub(super) const NOTE: &str = "Screen readers: a screen reader may take a key before the page does. To pass the \
    next key through, press NVDA+F2 in NVDA, JAWS+3 in JAWS, Narrator+3 in Narrator, or VO+Tab in VoiceOver.";

const HEAD: [&str; 2] = ["Keys", "Action"];
/// What stands after a key that the settings turn off.
const OFF: &str = "off";

/// What the letters that stand for arrows do.
const STEER: &str = "Left, down, up or right, as the arrows, where nothing is typed";

/// The keys that the help lists, each act's in one row, and what they do: those of the page, and then the letters that stand for
/// arrows.
fn rows() -> impl Iterator<Item = (Vec<KeyName>, &'static str)> {
    let own = BINDINGS.iter();
    let own = own.map(|it| (it.keys().collect(), it.does.name()));
    let letters = STEERS.map(|(letter, _)| KeyName {
        name: letter.to_uppercase().to_string(),
        is_character: true,
    });
    own.chain([(letters.into(), STEER)])
}

/// The table of the keys, each with the word that says so where the settings turn it off.
pub(super) fn table(has_shortcuts: bool) -> Table {
    let row = |(keys, does): (Vec<KeyName>, &str)| {
        let caps = keys.into_iter().map(|key| Cap {
            off: is_off(&key, has_shortcuts).then(|| OFF.to_owned()),
            name: key.name,
        });
        vec![Cell::Keys(caps.collect()), Cell::Words(does.to_owned())]
    };
    Table {
        head: HEAD.map(str::to_owned).into(),
        rows: rows().map(row).collect(),
        is_striped: false,
    }
}

/// Whether the settings turn a key off.
fn is_off(key: &KeyName, has_shortcuts: bool) -> bool {
    key.is_character && !has_shortcuts
}

impl<F: Feed> Screen<F> {
    /// Declares the help's table, each key a row that says what it does, and the note under it.
    pub(super) fn declare_help(&self, page: &mut Page<'_, Id, Command>) {
        let has_shortcuts = self.feed.state().settings().has_shortcuts;
        let table = Control::inert("Keys of the page", Role::Table);
        page.open(Id::Region(Region::Keys), table, Vec::new());
        let row = |page: &mut Page<'_, Id, Command>, at, role, [key, name]: [&str; 2]| {
            let said = Control::inert(format!("{key}: {name}"), Role::Row);
            page.open(Id::Key(at, None), said, Vec::new());
            for (column, text) in [key, name].into_iter().enumerate() {
                page.add(Id::Key(at, Some(column)), Control::inert(text, role));
            }
            page.close();
        };
        row(page, 0, Role::ColumnHeader, HEAD);
        for (index, (keys, does)) in rows().enumerate() {
            let keys = keys
                .into_iter()
                .map(|key| match is_off(&key, has_shortcuts) {
                    true => format!("{}, {OFF}", key.name),
                    false => key.name,
                });
            let keys: Vec<_> = keys.collect();
            let said = [&*keys.join(" or "), does];
            row(page, index + 1, Role::Cell, said);
        }
        page.close();
        page.add(Id::Region(Region::Note), Control::inert(NOTE, Role::Text));
    }
}
