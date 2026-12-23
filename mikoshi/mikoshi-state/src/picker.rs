//! Choosing a context in a tree of its own: the one to move another into, to upload into, or that a tool rule is about.
//!
//! What is [chosen](Picker::chosen) is named from the tree, as the tree has it now, so another client's rename shows in it,
//! and a context that is deleted meanwhile is chosen no more. Neither is one whose new name puts it beyond what the tree
//! has read, since nobody can see there what it is called. An upload and a rule go by what was
//! [picked](Picker::picked), whatever became of it.

use mikoshi_domain::contexts::Path;
use mikoshi_domain::id::ContextId;

use crate::dialog::Subject;
use crate::tree::{RowKey, Tree};

/// A tree to choose one context from, and the one chosen so far.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    tree: Tree,
    chosen: Option<ContextId>,
}

impl Picker {
    /// One with nothing chosen, whose tree reads the root's children.
    pub fn new() -> Self {
        Self {
            tree: Tree::new(),
            chosen: None,
        }
    }

    /// One that opens on `id`, which is chosen, in a tree that has read something already. It is opened down to where
    /// `path` ends.
    pub(crate) fn on(id: ContextId, mut tree: Tree, path: Option<&Path>) -> Self {
        if let Some(path) = path {
            tree.reveal(path);
        }
        let mut picker = Self { tree, chosen: None };
        picker.choose(id);
        picker
    }

    /// The tree.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The chosen context, by the way down to it, once one is chosen and while it is there.
    pub fn chosen(&self) -> Option<Subject> {
        let id = self.chosen?;
        let names = self.tree.names(id).filter(|_| self.has(id))?;
        Some(Subject { id, names })
    }

    /// The context that was chosen last, whether or not the tree has it now.
    pub fn picked(&self) -> Option<ContextId> {
        self.chosen
    }

    /// Whether the tree has a context, so that it can be chosen.
    pub(crate) fn has(&self, id: ContextId) -> bool {
        self.tree.contents(id).is_some()
    }

    /// Chooses a context that the tree [has](Self::has), which becomes its current row.
    pub(crate) fn choose(&mut self, id: ContextId) {
        self.chosen = Some(id);
        self.tree.go_to(RowKey::Context(id));
    }

    /// Chooses none. The tree stays where it was.
    pub(crate) fn unchoose(&mut self) {
        self.chosen = None;
    }

    pub(crate) fn tree_mut(&mut self) -> &mut Tree {
        &mut self.tree
    }
}

impl Default for Picker {
    fn default() -> Self {
        Self::new()
    }
}
