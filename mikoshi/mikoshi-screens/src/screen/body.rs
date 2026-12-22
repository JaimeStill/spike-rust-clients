//! What scrolls as one row: the open dialog's body, and the main view where it shows no conversation.

use super::Id;
use native_components::{Theme, ring};
use native_markdown as markdown;
use native_toolkit::{Backend, List, Rect, Ui};

/// What of the open dialog scrolls, as one row.
pub(super) struct Body {
    pub(super) list: List<u8, ()>,
    height: f32,
    /// Where the warnings begin, from the body's top, for Home.
    pub(super) warnings: f32,
    /// Where what had the focus was in the last frame, from the body's top: what moves, by a choice or by the text
    /// growing, or what is in a body that changed its height, is brought into view as the focus going to it is.
    focus: Option<(f32, f32)>,
}

pub(super) const BODY: &str = "dialog";
/// The main view's controls, which scroll as one where they are taller than the window.
pub(super) const VIEW: &str = "view";

impl Body {
    /// A body with nothing in it yet, scrolling under `name`.
    pub(super) fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
            height: 0.0,
            warnings: 0.0,
            focus: None,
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

    /// Moves the body as a key of the warnings asks.
    pub(super) fn scroll(&mut self, scroll: markdown::Scroll) {
        use markdown::Scroll;
        match scroll {
            Scroll::Up => self.list.scroll_lines(-1.0),
            Scroll::Down => self.list.scroll_lines(1.0),
            Scroll::PageUp => self.list.scroll_pages(-1.0),
            Scroll::PageDown => self.list.scroll_pages(1.0),
            Scroll::Start => self.list.scroll_to(f64::from(self.warnings)),
            Scroll::End => self.list.scroll_to(f64::MAX),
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
        let has_grown = self.height.to_bits() != height.to_bits();
        if has_grown {
            self.height = height;
            let old = self.list.rows().len();
            self.list.replace(0..old, vec![(0, height, (0.0, 0.0))]);
        }
        let look = theme.look(view.width());
        let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.scroll(ui, view);
        let has_moved = focus.map(bits) != self.focus.map(bits);
        self.focus = focus;
        if let Some(part) = focus.filter(|_| ui.has_gone() || has_moved || has_grown) {
            self.list.reveal(ui.budget(), 0, &mut lay, |()| Some(part));
        }
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.top(0)
    }
}

/// A place's edges as bits, to tell whether it moved.
fn bits((top, bottom): (f32, f32)) -> (u32, u32) {
    (top.to_bits(), bottom.to_bits())
}
