//! What the rules read of the toolkit that nobody else does: a frame as it was shown, and nothing to change it by.

use crate::interaction::Drawn;
use crate::view::Given;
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
    pub(super) fn of(given: &'a Given<'_, I>) -> Self {
        let Given { lent, scene, .. } = given;
        let (edits, scrolled, drawn) = scene.seen();
        Self {
            edits,
            focus: lent.focus(),
            is_marked: lent.is_marked(),
            active: lent.active(),
            unreached: lent.unreached(),
            scrolled,
            drawn,
        }
    }
}
