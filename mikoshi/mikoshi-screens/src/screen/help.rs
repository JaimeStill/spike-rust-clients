//! The help: the page's keys, from the one list of them that the page hears too.

use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::{BINDINGS, Binding, KeyName};
use native_components::{Cap, Cell, Table};
use native_interface::Control;
use native_interface::aria::Role;
use native_view::Page;

/// What a person who uses a screen reader does to press these keys, as the web client says it.
pub(super) const NOTE: &str = "Screen readers: a screen reader may take a key before the page does. To pass the \
    next key through, press NVDA+F2 in NVDA, JAWS+3 in JAWS, Narrator+3 in Narrator, or VO+Tab in VoiceOver.";

const HEAD: [&str; 2] = ["Keys", "Action"];
/// What stands after a key that the settings turn off.
const OFF: &str = "off";

/// The table of these keys, each with the word that says so where the settings turn it off.
pub(super) fn table(bindings: &[Binding], has_shortcuts: bool) -> Table {
    let row = |binding: &Binding| {
        let caps = binding.keys().map(|key| Cap {
            off: is_off(&key, has_shortcuts).then(|| OFF.to_owned()),
            name: key.name,
        });
        let does = Cell::Words(binding.does.name().to_owned());
        vec![Cell::Keys(caps.collect()), does]
    };
    Table {
        head: HEAD.map(str::to_owned).into(),
        rows: bindings.iter().map(row).collect(),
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
        for (index, binding) in BINDINGS.iter().enumerate() {
            let keys = binding.keys().map(|key| match is_off(&key, has_shortcuts) {
                true => format!("{}, {OFF}", key.name),
                false => key.name,
            });
            let keys: Vec<_> = keys.collect();
            let said = [&*keys.join(" or "), binding.does.name()];
            row(page, index + 1, Role::Cell, said);
        }
        page.close();
        page.add(Id::Region(Region::Note), Control::inert(NOTE, Role::Text));
    }
}
