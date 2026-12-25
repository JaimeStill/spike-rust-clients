//! What scrolls as one row: the open dialog's body, and the main view where it shows no conversation.

use super::{Feed, Id, Screen};
use native_components::{Theme, look, ring};
use native_surface::Rect;
use native_view::{List, Ui, Wanted};

/// What scrolls as one row, such as the open dialog's body.
pub(super) struct Body {
    pub(super) list: List<(), ()>,
    pub(super) held: Held,
    /// What came to it last, which the list has brought into view, or keeps until it can.
    came: Vec<Id>,
    /// Whether this only stands in the place of the one that is shown now.
    is_out: bool,
}

/// Which place of what scrolls is kept in view: that of what has the focus. What moves, by a choice or by the text growing,
/// or what is in a body that changed its height, is brought into view as the focus going to it is, where it showed before.
/// What a person has scrolled away from stays away, until they go to it, type in it, or scroll back towards it: from the first
/// turn that leaves it nearer an edge, though it still shows, or what grows would bring it back between the turns of a slow
/// hand. What they have just pressed isn't
/// brought, as in a browser: it would leave the pointer before they let go. A place that is new grows from nothing, so its
/// focus is brought; so is a focus just given back, where what is around it changed its height in that same frame, which is
/// meant: what a person had there has moved anyway.
#[derive(Default)]
pub(super) struct Held {
    height: f32,
    /// What had the focus in the last frame, where it was from the top of all that scrolls, and whether it showed as that
    /// frame ended.
    focus: Option<(Id, (f32, f32), bool)>,
    /// Whether the person is scrolling away from that.
    is_left: bool,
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
/// The messages that stand over the one to send.
pub(super) const BESIDE: &str = "unsent";

impl Body {
    /// A body with nothing in it yet, scrolling under `name`.
    pub(super) fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
            held: Held::default(),
            came: Vec::new(),
            is_out: false,
        }
    }

    /// Shows the body in its view, scrolled to a control that the focus has just gone to in it, or, before that, to what has
    /// just come there, which a person is to see wherever the focus is, and which waits while they scroll. `paint` is given where its top is. While the body
    /// itself has the keyboard, as `id`, a ring stands around it, inside the `edges` at its left and right.
    fn show(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (id, view, edges): (&Id, Rect, f32),
        Scrolled {
            height,
            focus,
            came,
            find,
        }: Scrolled<'_>,
        paint: impl FnOnce(&mut Ui<'_, Id>, f32),
    ) {
        if let Some(came) = came {
            self.came = came;
            self.list.bring_part();
        }
        let both = |one: Edges, other: Edges| (one.0.min(other.0), one.1.max(other.1));
        let came = self.came.iter().filter_map(find).reduce(both);
        let Self { list, held, .. } = self;
        held.keep(ui, view, (height, focus), |ui, wanted| {
            let look = look(theme, view.width());
            list.show_one(ui, view, &look, (height, wanted), came, paint);
            (list.top(0), list.scrolled())
        });
        if ui.is_marked(id) {
            ring(ui, theme, view.inset(edges, 0.0));
        }
    }
}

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
}

impl<F: Feed> Screen<F> {
    /// Shows a body, as [`Body::show`] does. `paint` has the screen, all but that body, which is out of
    /// its place until it is shown.
    pub(super) fn show_body(
        &mut self,
        which: Which,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        place: (&Id, Rect, f32),
        scrolled: Scrolled<'_>,
        paint: impl FnOnce(&mut Self, &mut Ui<'_, Id>, f32),
    ) {
        let out = Body {
            is_out: true,
            ..Body::new("")
        };
        let mut body = std::mem::replace(self.body_of(which), out);
        debug_assert!(!body.is_out, "a body is shown from inside its own paint");
        body.show(ui, theme, place, scrolled, |ui, top| paint(self, ui, top));
        *self.body_of(which) = body;
    }

    fn body_of(&mut self, which: Which) -> &mut Body {
        match which {
            Which::Dialog => &mut self.body.1,
            Which::View => &mut self.here.scrolled,
            Which::Listed => &mut self.here.listed,
            Which::Beside => &mut self.here.beside,
        }
    }
}

/// How high all that scrolls in a body is, and what of it, from its top, may come into view.
pub(super) struct Scrolled<'a> {
    pub(super) height: f32,
    /// The place of what has the focus, where that is in it.
    pub(super) focus: Option<Edges>,
    /// What has just come, said once: whatever of this is there is seen together.
    pub(super) came: Option<Vec<Id>>,
    /// Where what comes to it is.
    pub(super) find: &'a dyn Fn(&Id) -> Option<Edges>,
}

impl Scrolled<'_> {
    /// Of a body that nothing comes to.
    pub(super) fn still(height: f32, focus: Option<Edges>) -> Self {
        Self {
            height,
            focus,
            came: None,
            find: &|_| None,
        }
    }
}

impl Held {
    /// Shows what scrolls, this high now, by `show`: it takes the part of what has the focus that is to come into view, and
    /// returns where the top of it all came to be on the screen, and by how much the person
    /// scrolled it.
    pub(super) fn keep(
        &mut self,
        ui: &mut Ui<'_, Id>,
        view: Rect,
        (height, focus): (f32, Option<Edges>),
        show: impl FnOnce(&mut Ui<'_, Id>, Option<Wanted<Edges>>) -> (f32, Option<f64>),
    ) {
        let has_grown = self.height.to_bits() != height.to_bits();
        self.height = height;
        let has_gone = ui.has_gone();
        let now = ui.focus().cloned().zip(focus);
        let (is_same, has_moved) = match (&self.focus, &now) {
            (Some((old, before, was_shown)), Some((own, now))) if old == own => {
                let has_moved = has_grown || bits(*before) != bits(*now);
                (true, *was_shown && !self.is_left && has_moved)
            }
            _ => (false, has_grown),
        };
        let wanted = focus.filter(|_| has_gone || has_moved);
        let wanted = wanted.map(if has_gone {
            Wanted::Asked
        } else {
            Wanted::Moved
        });
        let (top, scrolled) = show(ui, wanted);
        // How far what has the focus is from the nearer edge, inside of it.
        let inside =
            |(first, last): Edges, top: f32| (top + first - view.top).min(view.bottom - top - last);
        let by = scrolled.unwrap_or_default() as f32;
        self.is_left = match focus {
            Some(place) if by != 0.0 => inside(place, top) < inside(place, top + by),
            _ => self.is_left && is_same,
        } && !has_gone;
        self.focus = now.map(|(id, (first, last))| {
            let shows = (top + last).min(view.bottom) - (top + first).max(view.top);
            // One higher than the view never shows whole.
            let is_whole = shows > last - first - 1.0 || last - first > view.height();
            (id, (first, last), shows > 0.0 && is_whole)
        });
    }
}

/// How far the top and the bottom of something are from the top of all that scrolls.
pub(super) type Edges = (f32, f32);

/// A place's edges as bits, to tell whether it moved.
fn bits((top, bottom): (f32, f32)) -> (u32, u32) {
    (top.to_bits(), bottom.to_bits())
}
