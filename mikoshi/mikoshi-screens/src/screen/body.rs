//! What scrolls as one row: the open dialog's body, and the main view where it shows no conversation.

use super::{Feed, Id, Screen};
use mikoshi_state::details::Tab;
use native_components::{Body, Scrolled, Theme};
use native_surface::Rect;
use native_view::Ui;

pub(super) const BODY: &str = "dialog";
/// The main view's controls, which scroll as one where they are taller than the window.
pub(super) const VIEW: &str = "view";
/// The text of an item, with all that is said of the item over it and under it.
pub(super) const TEXT: &str = "content";
/// The items of a context.
pub(super) const ITEMS: &str = "items";
/// The sessions of a context, beneath the message that starts one.
pub(super) const LISTED: &str = "sessions";
/// The events of the signal flow, in their dialog.
pub(super) const EVENTS: &str = "events";
/// What the tabs of an item's details have, by [`Tab`].
pub(super) const DETAILS: [&str; 2] = ["metadata", "what happened"];
/// The messages that stand over the one to send.
pub(super) const BESIDE: &str = "unsent";

/// What stands in the place of a body while that is shown.
const OUT: &str = "out";

/// The bodies of a screen.
#[derive(Clone, Copy)]
pub(super) enum Which {
    /// The open dialog's.
    Dialog,
    /// The main view, where it shows no conversation or is too low for one.
    View,
    /// What scrolls by itself in the main view.
    Listed,
    /// The messages that stand over the one to send.
    Beside,
    /// What this tab of an item's details has.
    Details(Tab),
}

impl<F: Feed> Screen<F> {
    /// Shows a body, as [`Body::show`] does, its ring inside the `edges` at its left and right. `paint` has the screen, all but
    /// that body, which is out of its place until it is shown.
    pub(super) fn show_body(
        &mut self,
        which: Which,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (id, view, edges): (&Id, Rect, f32),
        scrolled: Scrolled<'_, Id>,
        paint: impl FnOnce(&mut Self, &mut Ui<'_, Id>, f32),
    ) {
        let mut body = std::mem::replace(self.body_of(which), Body::new(OUT));
        debug_assert!(
            body.name() != OUT,
            "a body is shown from inside its own paint"
        );
        let place = (id, view, (edges, 0.0));
        body.show(ui, theme, place, scrolled, |ui, top| paint(self, ui, top));
        *self.body_of(which) = body;
    }

    fn body_of(&mut self, which: Which) -> &mut Body<Id> {
        match which {
            Which::Dialog => &mut self.body.1,
            Which::View => &mut self.here.scrolled,
            Which::Listed => &mut self.here.listed,
            Which::Beside => &mut self.here.beside,
            Which::Details(tab) => &mut self.here.details[tab as usize],
        }
    }
}
