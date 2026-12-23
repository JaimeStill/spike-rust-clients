//! The tree of contexts that `mikoshi-state` holds, as the toolkit's rows.
//!
//! **Owns** nothing: each row, its words, and its place in the hierarchy (level, position, expanded) are the state's
//! tree's, read at each frame.

use mikoshi_domain::contexts::Contents;
use mikoshi_state::focus::Offer;
use mikoshi_state::state::State;
use mikoshi_state::tree::{Rest, RowKey, Shows, Tree, TreeId};
use native_components::{Rows, Tone, Words};
use native_toolkit::controls::{Key, Kind, Place, route};
use native_toolkit::{Branch, Control, Many, node_id};
use std::borrow::Cow;

/// One of the state's trees as controls.
#[derive(Clone, Copy)]
pub struct Contexts<'a, I, C> {
    state: &'a State,
    which: TreeId,
    tree: &'a Tree,
    /// What a row is called on the screen, and which row a name is.
    name: fn(RowKey) -> I,
    key: fn(&I) -> Option<RowKey>,
    wrap: fn(Offer) -> C,
}

/// What a row is called on the screen, and which row a name is.
type Names<I> = (fn(RowKey) -> I, fn(&I) -> Option<RowKey>);

impl<'a, I, C> Contexts<'a, I, C> {
    /// The tree `which` of `state`, its rows named by `name` and read back by `key`, each offer wrapped by
    /// `wrap`; `None` while the state has no such tree.
    pub fn new(
        (state, which): (&'a State, TreeId),
        (name, key): Names<I>,
        wrap: fn(Offer) -> C,
    ) -> Option<Self> {
        let tree = state.tree(which)?;
        Some(Self {
            state,
            which,
            tree,
            name,
            key,
            wrap,
        })
    }
}

/// One of the state's controls as the toolkit has it. What can't be used now says why.
fn control<C>(control: mikoshi_state::focus::Control, wrap: fn(Offer) -> C) -> Control<C> {
    let Kind::Row {
        activate,
        moves,
        acts,
    } = control.kind
    else {
        return Control::inert(control.label, native_toolkit::controls::aria::Role::Unknown);
    };
    let refused = match &activate {
        Some(Err(refusal)) => Some(refusal.to_string()),
        _ => None,
    };
    let row = Kind::Row {
        activate,
        moves,
        acts,
    };
    Control {
        refused,
        ..Control::new(control.label, row.map(wrap))
    }
}

impl<I, C> Many<I, C> for Contexts<'_, I, C> {
    fn count(&self) -> usize {
        self.tree.count()
    }

    fn id(&self, index: usize) -> I {
        let row = self.tree.row(index);
        (self.name)(row.map_or(self.tree.current(), |row| row.key))
    }

    fn index(&self, id: &I) -> Option<usize> {
        self.tree.index((self.key)(id)?)
    }

    fn control(&self, index: usize) -> Control<C> {
        let mut rows = self.state.row_controls(self.which, index..index + 1);
        let Some((_, own)) = rows.pop() else {
            return Control::inert("", native_toolkit::controls::aria::Role::Unknown);
        };
        Control {
            branch: Some(self.branch(index)),
            ..control(own, self.wrap)
        }
    }

    fn version(&self) -> u64 {
        let chosen = self.state.marked(self.which);
        node_id(&(self.tree.version(), chosen)).0
    }

    fn stop(&self) -> Option<usize> {
        self.tree.index(self.tree.current())
    }

    fn nests(&self) -> bool {
        true
    }
}

impl<I, C: Clone> Contexts<'_, I, C> {
    /// What a key means on the row with the focus, for a bench.
    pub fn press(&self, key: Key) -> Option<C> {
        let row = self.control(self.stop()?);
        let place = Place {
            kind: row.kind,
            leave: None,
            hears_shortcuts: false,
        };
        route(&key.into(), &place, &[])
    }
}

impl<I, C> Rows<I, C> for Contexts<'_, I, C> {
    fn words(&self, index: usize) -> Words<'_> {
        let quiet = |name: &'static str, tone| Words {
            name: name.into(),
            note: "",
            tone,
        };
        let Some(row) = self.tree.row(index) else {
            return quiet("", Tone::Note);
        };
        match row.shows {
            Shows::Context { name, contents, .. } => Words {
                name: name.into(),
                note: match contents {
                    Contents::Explicit => "explicit",
                    Contents::Query(_) => "query",
                    Contents::Unknown(word) => word.as_str(),
                },
                tone: Tone::Thing,
            },
            Shows::More(Rest::Reading(_)) => quiet("Reading more", Tone::Note),
            Shows::More(Rest::Failed(_, error)) => Words {
                name: Cow::Owned(format!("Try again: {error}")),
                note: "",
                tone: Tone::Trouble,
            },
            Shows::More(_) => quiet("More", Tone::More),
            Shows::Unreadable(unreadable) => Words {
                name: Cow::Owned(unreadable.to_string()),
                note: "",
                tone: Tone::Note,
            },
        }
    }

    fn branch(&self, index: usize) -> Branch {
        let row = self.tree.row(index);
        row.map_or_else(Branch::default, |row| {
            let chosen = self.state.marked(self.which).map(RowKey::Context);
            Branch {
                level: row.level,
                position: row.position,
                siblings: row.siblings,
                is_open: match row.shows {
                    Shows::Context { is_open, .. } => is_open,
                    _ => None,
                },
                is_chosen: chosen == Some(row.key),
            }
        })
    }
}
