//! What scrolls as one row: the open dialog's body, and the main view where it shows no conversation.

use super::Id;
use native_components::{Theme, ring};
use native_toolkit::{Backend, List, Rect, Ui};

/// What of the open dialog scrolls, as one row.
pub(super) struct Body {
    pub(super) list: List<u8, ()>,
    height: f32,
    /// What had the focus in the last frame, and where it was from the body's top: what moves, by a choice or by the text
    /// growing, or what is in a body that changed its height, is brought into view as the focus going to it is. What a
    /// person has just pressed isn't, as in a browser: it would leave the pointer before they let go.
    focus: Option<(Id, (f32, f32))>,
    /// Whether that showed as the last frame ended. What a person has scrolled away from isn't brought back by a change
    /// of what is around it.
    was_shown: bool,
}

pub(super) const BODY: &str = "dialog";
/// The main view's controls, which scroll as one where they are taller than the window.
pub(super) const VIEW: &str = "view";
/// The text of an item, with all that is said of the item over it and under it.
pub(super) const TEXT: &str = "content";
/// The items of a context.
pub(super) const ITEMS: &str = "items";
/// The sessions of a context, beneath the message that starts one.
pub(super) const LISTED: &str = "sessions";

impl Body {
    /// A body with nothing in it yet, scrolling under `name`.
    pub(super) fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
            height: 0.0,
            focus: None,
            was_shown: true,
        }
    }

    /// Shows what the body has beside what scrolls in it: the scroll bar, and, while the body itself has the keyboard, a
    /// ring around it, inside the `edges` at its left and right.
    pub(super) fn frame(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        id: &Id,
        (view, edges): (Rect, f32),
    ) {
        let (_, track) = List::<u8, ()>::divide(view);
        self.list.paint_bar(ui, track);
        if ui.is_marked(id) {
            ring(ui, theme, view.inset(edges, 0.0));
        }
    }

    /// Fits the body to its view, with a control that the focus has just gone to in it. Returns where its top is.
    pub(super) fn settle(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        height: f32,
        focus: Option<(f32, f32)>,
    ) -> f32 {
        let (has_grown, wanted) = self.wanted(ui, height, focus);
        if has_grown {
            let old = self.list.rows().len();
            self.list.replace(0..old, vec![(0, height, (0.0, 0.0))], 0);
        }
        let look = theme.look(view.width());
        let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.scroll(ui, view);
        if let Some(part) = wanted {
            self.list.reveal(ui.budget(), 0, &mut lay, |()| Some(part));
        }
        self.list.settle(ui.budget(), view, &look, &mut lay);
        let top = self.list.top(0);
        self.leave(top, view);
        top
    }
}

impl Body {
    /// Whether what scrolls, this high now, has another height than in the last frame, and the place of the focus where it
    /// comes into view. [`Self::leave`] says where all of it then came to be.
    pub(super) fn wanted(
        &mut self,
        ui: &Ui<'_, Id>,
        height: f32,
        focus: Option<(f32, f32)>,
    ) -> (bool, Option<(f32, f32)>) {
        let has_grown = self.height.to_bits() != height.to_bits();
        self.height = height;
        let now = ui.focus().cloned().zip(focus);
        let has_moved = match (&self.focus, &now) {
            (Some((old, before)), Some((own, now))) => old == own && bits(*before) != bits(*now),
            _ => false,
        };
        self.focus = now;
        let wanted = focus.filter(|_| ui.has_gone() || self.was_shown && (has_moved || has_grown));
        (has_grown, wanted)
    }

    /// Takes in where the top of what scrolls is on the screen as a frame ends, for the next.
    pub(super) fn leave(&mut self, top: f32, view: Rect) {
        self.was_shown = self.focus.as_ref().is_none_or(|(_, (first, last))| {
            let shows = (top + last).min(view.bottom) - (top + first).max(view.top);
            // One higher than the view never shows whole.
            shows > 0.0 && (shows > last - first - 1.0 || last - first > view.height())
        });
    }
}

/// A place's edges as bits, to tell whether it moved.
fn bits((top, bottom): (f32, f32)) -> (u32, u32) {
    (top.to_bits(), bottom.to_bits())
}
