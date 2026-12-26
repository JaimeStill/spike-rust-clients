//! What the contract's rules see a frame by, and nobody else may: what it paints and where it stands, and nothing to change it
//! by.

use crate::ui::{Given, Ui};
use native_interaction::Drawn;
use native_surface::Backend;
use std::hash::Hash;

/// A frame as it was shown, before anything comes of it.
pub struct Shown<'a, I> {
    /// How many fields were written in.
    pub edits: usize,
    /// The control with the focus.
    pub focus: Option<&'a I>,
    /// Whether that is to be marked.
    pub is_marked: bool,
    /// Whether the window put it there, and nobody has met it yet.
    pub is_put: bool,
    /// The active option of the list that is open, with its select.
    pub active: Option<(&'a I, usize)>,
    /// The lists that have more than they show.
    pub scrolled: Vec<&'static str>,
    /// The lists of the page's own that were shown.
    pub lists: Vec<&'static str>,
    /// Where everything was drawn, the topmost last.
    pub drawn: Vec<&'a Drawn<I>>,
}

impl<I: Clone + PartialEq + Hash> Ui<'_, I> {
    /// Has the whole frame shown by `show` on the backend that `eyes` makes of this one's, with what lies over all of it. Gives
    /// that backend back, with the frame as it was shown.
    pub fn show_through<'b, E: Backend>(
        &'b mut self,
        eyes: impl FnOnce(&'b mut dyn Backend) -> E,
        show: impl FnOnce(&mut Ui<'_, I>),
    ) -> (E, Shown<'b, I>) {
        let mut eyes = eyes(&mut *self.backend);
        let mut own = Ui::new(self.given.again(), &mut eyes);
        show(&mut own);
        own.show_over();
        let Given { lent, scene, .. } = &self.given;
        let (edits, scrolled, drawn) = scene.seen();
        let shown = Shown {
            edits,
            focus: lent.focus(),
            is_marked: lent.focus().is_some_and(|id| lent.is_marked(id)),
            is_put: lent.is_put(),
            active: lent.opened().and_then(|it| Some((it.id, it.active?))),
            scrolled,
            lists: scene.lists(),
            drawn,
        };
        (eyes, shown)
    }
}
