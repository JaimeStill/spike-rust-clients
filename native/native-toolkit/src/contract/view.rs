//! What the rules read of the toolkit that nobody else does: a frame as it was shown, and nothing to change it by.

use crate::Toolkit;
use crate::toolkit::Drawn;
use std::hash::Hash;

/// What the toolkit knows of the frame that is shown, before anything comes of it.
pub(super) struct View<'a, I> {
    /// How many fields were written in.
    pub edits: usize,
    /// The control with the focus, and whether it is to be marked.
    pub focus: Option<&'a I>,
    pub is_marked: bool,
    /// The active option of the list that is open, with its select.
    pub active: Option<(&'a I, usize)>,
    /// The lists whose regions are stops, and those that have more than they show.
    pub unreached: &'a [&'static str],
    pub scrolled: Vec<&'static str>,
    /// Where everything was drawn, the topmost last.
    pub drawn: Vec<&'a Drawn<I>>,
}

impl<'a, I: Clone + PartialEq + Hash> View<'a, I> {
    pub(super) fn of(toolkit: &'a Toolkit<I>) -> Self {
        Self {
            edits: toolkit.fields.count_edits(),
            focus: toolkit.focus.id(),
            is_marked: toolkit.focus.is_marked(),
            active: toolkit.active_option(),
            unreached: &toolkit.unreached,
            scrolled: toolkit.ends.iter().map(|(list, _)| *list).collect(),
            drawn: toolkit.drawn().collect(),
        }
    }
}
