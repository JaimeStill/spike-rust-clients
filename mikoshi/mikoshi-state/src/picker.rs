//! Choosing a context in a tree of its own: the one to move another into, to upload into, or that a tool rule is about.
//!
//! What is [chosen](Picker::chosen) is named from the tree, as the tree has it now, so another client's rename shows in it,
//! and a context that is deleted meanwhile is chosen no more. The tree keeps what is chosen where a person closes a branch
//! above it: closing one takes back no choice. Neither is one whose new name puts it beyond what the tree
//! has read, since nobody can see there what it is called. One that it
//! opened on is chosen before the tree has read as far as that, by the names it had then.

use mikoshi_domain::contexts::Path;
use mikoshi_domain::id::ContextId;

use crate::dialog::Subject;
use crate::tree::{RowKey, Tree};

/// A tree to choose one context from, and the one chosen so far.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    tree: Tree,
    chosen: Option<ContextId>,
    /// The chosen one as it was called when the tree opened on it, for as long as the tree hasn't had it yet.
    unread: Option<Subject>,
    /// The chosen one as it was called last, while the tree hasn't it and is still reading, so that it may come yet.
    missing: Option<Subject>,
}

impl Picker {
    /// One with nothing chosen, whose tree reads the root's children.
    pub fn new() -> Self {
        Self {
            tree: Tree::new(),
            chosen: None,
            unread: None,
            missing: None,
        }
    }

    /// One that opens on `context`, which is chosen, in a tree that has read something already. It is opened down to where
    /// `path` ends.
    pub(crate) fn on(context: Subject, mut tree: Tree, path: Option<&Path>) -> Self {
        if let Some(path) = path {
            tree.reveal(path);
        }
        tree.keep(Some(context.id));
        tree.go_to(RowKey::Context(context.id));
        let is_read = tree.contents(context.id).is_some();
        Self {
            tree,
            chosen: Some(context.id),
            unread: (!is_read).then_some(context),
            missing: None,
        }
    }

    /// The tree.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The chosen context, by the way down to it, once one is chosen and while it is there.
    pub fn chosen(&self) -> Option<Subject> {
        if self.unread.is_some() {
            return self.unread.clone();
        }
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
        (self.chosen, self.unread, self.missing) = (Some(id), None, None);
        self.tree.keep(Some(id));
        self.tree.go_to(RowKey::Context(id));
    }

    /// Chooses none. The tree stays where it was.
    pub(crate) fn unchoose(&mut self) {
        (self.chosen, self.unread, self.missing) = (None, None, None);
        self.tree.keep(None);
    }

    /// Changes the tree. Once it has what it opened on, that is chosen for as long as the tree has it. It returns what was
    /// chosen and is so no more: it was deleted, or put where the tree hasn't read. One that was moved leaves its branch
    /// before the other is read, so that is known only once nothing is being read.
    #[must_use = "a person is to be told"]
    pub(crate) fn with_tree(&mut self, change: impl FnOnce(&mut Tree)) -> Option<Subject> {
        let before = self.chosen();
        change(&mut self.tree);
        let is_read = |it: &mut Subject| self.tree.contents(it.id).is_some();
        _ = self.unread.take_if(is_read);
        if self.chosen().is_some() {
            self.missing = None;
            return None;
        }
        self.missing = before.or(self.missing.take());
        let lost = self
            .missing
            .take_if(|_| self.tree.waits_for().next().is_none())?;
        self.unchoose();
        Some(lost)
    }
}

impl Default for Picker {
    fn default() -> Self {
        Self::new()
    }
}
