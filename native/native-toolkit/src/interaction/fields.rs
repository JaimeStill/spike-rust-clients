//! The fields of text that a frame shows, and what a person has written in them.

use crate::Edited;
use native_interface::aria::NodeId;
use std::collections::HashSet;

/// The fields of one frame, by their nodes, since a backend shows them by those.
///
/// It owns which they are, and what was written in them until that is taken to the program. It derives nothing, keeps no text
/// of a field, which the program has, and is a part of the [frame as it was shown](crate::interaction::scene::Scene).
pub(crate) struct Fields<I> {
    shown: HashSet<NodeId>,
    /// What each says now that a person changed.
    edits: Vec<(I, String)>,
    /// Whether what a person did changed one, or moved its caret.
    is_used: bool,
}

impl<I> Default for Fields<I> {
    fn default() -> Self {
        Self {
            shown: HashSet::new(),
            edits: Vec::new(),
            is_used: false,
        }
    }
}

impl<I> Fields<I> {
    /// Takes in that a field is shown.
    pub fn show(&mut self, field: NodeId) {
        self.shown.insert(field);
    }

    /// Whether this one is shown, or was by now.
    pub fn has(&self, field: NodeId) -> bool {
        self.shown.contains(&field)
    }

    /// Takes in what became of a field, which says this now.
    pub fn write(&mut self, id: &I, edited: Edited, text: &str)
    where
        I: Clone,
    {
        self.is_used |= edited.has_caret_moved || edited.is_changed;
        if edited.is_changed {
            self.edits.push((id.clone(), text.to_owned()));
        }
    }

    /// Takes what was written, for the program.
    pub fn take_edits(&mut self) -> Vec<(I, String)> {
        std::mem::take(&mut self.edits)
    }

    /// Whether what a person did changed a field, or moved its caret, so that it comes into view.
    pub fn is_used(&self) -> bool {
        self.is_used
    }

    /// How many were written in.
    #[cfg(feature = "contract")]
    pub fn count_edits(&self) -> usize {
        self.edits.len()
    }
}
