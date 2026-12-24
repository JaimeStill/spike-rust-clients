//! The fields of text that a frame shows, and what a person has written in them.

use crate::Edited;
use native_controls::aria::NodeId;
use std::collections::HashSet;

/// The fields that are shown, by their nodes, since a backend shows them by those.
///
/// It owns which fields the frame has shown and which the one before had, and what was written in them until that is taken
/// to the program. It derives nothing, and keeps no text of a field: the program has that.
pub(crate) struct Fields<I> {
    /// Those of the frame that is being shown, and those of the last that was.
    showing: HashSet<NodeId>,
    shown: HashSet<NodeId>,
    written: Written<I>,
}

/// What a person did in the fields of a frame.
pub(crate) struct Written<I> {
    /// What each says now that they changed.
    pub edits: Vec<(I, String)>,
    /// Whether what was typed moved the caret.
    pub has_caret_moved: bool,
}

impl<I> Default for Written<I> {
    fn default() -> Self {
        Self {
            edits: Vec::new(),
            has_caret_moved: false,
        }
    }
}

impl<I> Default for Fields<I> {
    fn default() -> Self {
        Self {
            showing: HashSet::new(),
            shown: HashSet::new(),
            written: Written::default(),
        }
    }
}

impl<I> Fields<I> {
    /// Takes in that a field is shown now. Says whether it is new: the last frame didn't show it.
    pub fn show(&mut self, field: NodeId) -> bool {
        self.showing.insert(field);
        !self.shown.contains(&field)
    }

    /// Whether this one is shown so far, in the frame that is being shown.
    pub fn is_showing(&self, field: NodeId) -> bool {
        self.showing.contains(&field)
    }

    /// Takes in what became of a field, which says this now.
    pub fn write(&mut self, id: &I, edited: Edited, text: &str)
    where
        I: Clone,
    {
        self.written.has_caret_moved |= edited.has_caret_moved;
        if edited.is_changed {
            self.written.edits.push((id.clone(), text.to_owned()));
        }
    }

    /// Takes in that all of the frame is shown.
    pub fn end_showing(&mut self) {
        self.shown = std::mem::take(&mut self.showing);
    }

    /// Whether the last frame that was shown whole had this field.
    pub fn has(&self, field: NodeId) -> bool {
        self.shown.contains(&field)
    }

    /// Takes what was written, for the program.
    pub fn take(&mut self) -> Written<I> {
        std::mem::take(&mut self.written)
    }

    /// How many were written in.
    #[cfg(feature = "contract")]
    pub fn count_edits(&self) -> usize {
        self.written.edits.len()
    }
}
