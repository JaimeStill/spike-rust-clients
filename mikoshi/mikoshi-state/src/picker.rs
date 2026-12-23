//! Choosing a context in a tree of its own, as the one to move another into.
//!
//! What is chosen is named from the tree, as the tree has it now, so another client's rename shows in it, and a context
//! that is deleted meanwhile is chosen no more. Neither is one whose new name puts it beyond what the tree has read, since
//! nobody can see there what it is called.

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

    /// Whether the tree has a context, so that it can be chosen.
    pub(crate) fn has(&self, id: ContextId) -> bool {
        self.tree.contents(id).is_some()
    }

    /// Chooses a context that the tree [has](Self::has), which becomes its current row.
    pub(crate) fn choose(&mut self, id: ContextId) {
        self.chosen = Some(id);
        self.tree.go_to(RowKey::Context(id));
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
