//! The tree to choose a context from in a dialog, in a frame of its own that scrolls, and which one is chosen.

use super::names::rows_of;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::tree::TreeId;
use native_components::{Theme, Tree};
use native_toolkit::{Page, Rect, Ui};

/// What the tree is called, and what is said under it of what is chosen in it, as the web client has both.
pub(super) const PARENT: &str = "New parent";
/// How high its frame is, in em: at most, of the window's height, and at least.
const MOST: f32 = 18.0;
const OF_WINDOW: f32 = 0.4;
const LEAST: f32 = 7.0;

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

    /// Declares the tree, and what is chosen in it.
    pub(super) fn declare_picker<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let rows = rows_of(self.feed.state(), TreeId::Target);
        if let (Some(choosing), Some(rows)) = (&self.choosing, rows) {
            let id = Id::Region(Region::Targets);
            choosing.tree.declare(page, (id, PARENT), rows);
            let chosen = Region::Chosen;
            page.add(Id::Region(chosen), self.region(chosen));
        }
    }

    /// Which context is chosen, by the way down to it.
    pub(super) fn chosen_parent(&self) -> Option<String> {
        let Some(Dialog::MoveContext { to, .. }) = self.feed.state().dialog() else {
            return None;
        };
        let chosen = to.chosen().map(|it| it.to_string());
        Some(chosen.unwrap_or_else(|| "none chosen".to_owned()))
    }

    /// How high the tree's frame is, in a dialog that has this much room for it: never more, so that all of it can be in
    /// view, and with it the row that has the focus.
    pub(super) fn picker_height(&self, ui: &Ui<'_, Id>, room: f32) -> f32 {
        let theme = &self.theme;
        let most = (ui.window().height() * OF_WINDOW).min(theme.em(MOST));
        most.max(theme.em(LEAST)).min(room).floor()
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
