//! The tree to choose a context from in a dialog, in a frame of its own that scrolls, and which one is chosen.

use super::names::rows_of;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::tree::TreeId;
use native_components::{Theme, Tree};
use native_toolkit::{Laid, Page, Rect, Ui};
use std::rc::Rc;

/// What the tree is called, and what is said under it of what is chosen in it, as the web client has both.
pub(super) const PARENT: &str = "New parent";
/// How high its frame is, in em: at most, and of the window's height.
const MOST: f32 = 18.0;
const OF_WINDOW: f32 = 0.4;
/// How many lines what is chosen takes at most.
const CHOSEN_LINES: usize = 2;

/// The tree of one dialog, which another dialog doesn't find as it was left.
pub(super) struct Choosing {
    dialog: u64,
    tree: Tree<Id>,
}

impl<F: Feed> Screen<F> {
    /// Has a tree of its own for each dialog that chooses in one.
    pub(super) fn follow_picker(&mut self) {
        let state = self.feed.state();
        let has_tree = matches!(state.dialog(), Some(Dialog::MoveContext { .. }));
        let dialog = state.dialogs();
        if !has_tree {
            self.choosing = None;
        } else if self.choosing.as_ref().is_none_or(|it| it.dialog != dialog) {
            let tree = Tree::new("targets");
            self.choosing = Some(Choosing { dialog, tree });
        }
    }

    /// Declares the tree.
    pub(super) fn declare_picker<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let rows = rows_of(self.feed.state(), TreeId::Target);
        if let (Some(choosing), Some(rows)) = (&self.choosing, rows) {
            let id = Id::Region(Region::Targets);
            choosing.tree.declare(page, (id, PARENT), rows);
        }
    }

    /// Which context is chosen, by the way down to it.
    pub(super) fn chosen_parent(&self) -> Option<String> {
        let state = self.feed.state();
        let dialog = state.dialog().filter(|_| !state.dialog_is_over());
        let Some(Dialog::MoveContext { to, .. }) = dialog else {
            return None;
        };
        let chosen = to.chosen().map(|it| it.to_string());
        Some(chosen.unwrap_or_else(|| "none chosen".to_owned()))
    }

    /// The same as it is drawn beside the button that goes ahead, on two lines at most, however long the names are: it
    /// keeps the names nearest to what is chosen, and the beginning of a name that is longer still. A tool is told all of
    /// it, and so is a person by its row.
    pub(super) fn chosen_beside(&self, ui: &mut Ui<'_, Id>, width: f32) -> Option<Rc<Laid>> {
        let whole = self.chosen_parent()?;
        let mut lay = |shown: &str| {
            let laid = ui.backend.lay(self.chosen_drawn(shown, width));
            (laid.lines().len() <= CHOSEN_LINES).then_some(laid)
        };
        if let Some(laid) = lay(&whole) {
            return Some(laid);
        }
        let Some(Dialog::MoveContext { to, .. }) = self.feed.state().dialog() else {
            return None;
        };
        let names = to.chosen().map(|it| it.names).unwrap_or_default();
        for from in 1..names.len() {
            if let Some(laid) = lay(&format!("\u{2026}/{}", names[from..].join("/"))) {
                return Some(laid);
            }
        }
        let last = names.last().map_or("", String::as_str);
        let ends: Vec<usize> = last.char_indices().map(|(at, _)| at).collect();
        let cut = |end: usize| format!("{}\u{2026}", last[..end].trim_end());
        let fits = ends.partition_point(|end| lay(&cut(*end)).is_some());
        let end = ends
            .get(fits.saturating_sub(1))
            .copied()
            .unwrap_or_default();
        Some(ui.backend.lay(self.chosen_drawn(&cut(end), width)))
    }

    /// How high the tree's frame is, in a dialog that has this much room for it: never more, so that all of it can be in
    /// view, and with it the row that has the focus.
    pub(super) fn picker_height(&self, ui: &Ui<'_, Id>, room: f32) -> f32 {
        let theme = &self.theme;
        let most = (ui.window().height() * OF_WINDOW).min(theme.em(MOST));
        most.min(room).floor()
    }

    /// Shows the tree in its frame.
    pub(super) fn show_picker(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, rect: Rect) {
        let rows = rows_of(self.feed.state(), TreeId::Target);
        if let (Some(choosing), Some(rows)) = (&mut self.choosing, rows) {
            let inside = rect.inset(theme.width.thin, theme.space.xs3);
            ui.within(inside, |ui| choosing.tree.show(ui, theme, inside, &rows));
        }
        ui.backend
            .edge(rect, theme.radius.s, theme.width.thin, theme.rule);
    }
}
