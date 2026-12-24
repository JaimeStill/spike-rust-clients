//! What scrolls as one row: the open dialog's body, and the main view where it shows no conversation.

use super::Id;
use native_components::{Theme, ring};
use native_toolkit::{Backend, List, Rect, Ui};

/// What scrolls as one row, such as the open dialog's body.
pub(super) struct Body {
    pub(super) list: List<u8, ()>,
    pub(super) held: Held,
}

/// Which place of what scrolls is kept in view: that of what has the focus. What moves, by a choice or by the text growing,
/// or what is in a body that changed its height, is brought into view as the focus going to it is, where it showed before.
/// What a person has scrolled away from stays away, until they go to it or type in it. What they have just pressed isn't
/// brought, as in a browser: it would leave the pointer before they let go. A place that is new grows from nothing, so its
/// focus is brought; so is a focus just given back, where what is around it changed its height in that same frame, which is
/// meant: what a person had there has moved anyway.
#[derive(Default)]
pub(super) struct Held {
    height: f32,
    /// What had the focus in the last frame, where it was from the top of all that scrolls, and whether it showed as that
    /// frame ended.
    focus: Option<(Id, (f32, f32), bool)>,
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
/// The agents of a session, to choose whose side shows.
pub(super) const AGENTS: &str = "agents";
/// The messages that stand over the one to send.
pub(super) const BESIDE: &str = "unsent";

impl Body {
    /// A body with nothing in it yet, scrolling under `name`.
    pub(super) fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
            held: Held::default(),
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

    /// Fits the body to its view, with a control that the focus has just gone to in it, or, before that, what has
    /// just come there, which a person is to see wherever the focus is. Returns where its top is.
    pub(super) fn settle(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        height: f32,
        focus: Option<(f32, f32)>,
        came: Option<(f32, f32)>,
    ) -> f32 {
        let Self { list, held } = self;
        held.keep(ui, view, (height, focus), |ui, has_grown, wanted| {
            let wanted = came.or(wanted);
            if has_grown {
                let old = list.rows().len();
                list.replace(0..old, vec![(0, height, (0.0, 0.0))], 0);
            }
            let look = theme.look(view.width());
            let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
            list.settle(ui.budget(), view, &look, &mut lay);
            list.scroll(ui, view);
            if let Some(part) = wanted {
                list.reveal(ui.budget(), 0, &mut lay, |()| Some(part));
            }
            list.settle(ui.budget(), view, &look, &mut lay);
            list.top(0)
        })
    }
}

impl Held {
    /// Shows what scrolls, this high now, by `show`: it takes whether that is another height than in the last frame, and the
    /// part that comes into view, and returns where the top of it all came to be on the screen, as this does.
    pub(super) fn keep(
        &mut self,
        ui: &mut Ui<'_, Id>,
        view: Rect,
        (height, focus): (f32, Option<(f32, f32)>),
        show: impl FnOnce(&mut Ui<'_, Id>, bool, Option<(f32, f32)>) -> f32,
    ) -> f32 {
        let has_grown = self.height.to_bits() != height.to_bits();
        self.height = height;
        let now = ui.focus().cloned().zip(focus);
        let has_moved = match (&self.focus, &now) {
            (Some((old, before, was_shown)), Some((own, now))) if old == own => {
                *was_shown && (has_grown || bits(*before) != bits(*now))
            }
            _ => has_grown,
        };
        let wanted = focus.filter(|_| ui.has_gone() || has_moved);
        let top = show(ui, has_grown, wanted);
        self.focus = now.map(|(id, (first, last))| {
            let shows = (top + last).min(view.bottom) - (top + first).max(view.top);
            // One higher than the view never shows whole.
            let is_whole = shows > last - first - 1.0 || last - first > view.height();
            (id, (first, last), shows > 0.0 && is_whole)
        });
        top
    }
}

/// A place's edges as bits, to tell whether it moved.
fn bits((top, bottom): (f32, f32)) -> (u32, u32) {
    (top.to_bits(), bottom.to_bits())
}
