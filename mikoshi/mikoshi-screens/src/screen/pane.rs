//! The side pane: the tree of contexts, docked or as a drawer. What can be done with a context stands beside what it holds.

use super::names::rows;
use super::page::Leave;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::{Focus, InPane};
use mikoshi_state::tree::RowKey;
use native_components::glyph::octicons;
use native_components::{Theme, glyph_button, glyph_button_size};
use native_surface::{Job, Point, Rect};
use native_view::{Page, Ui};

impl<F: Feed> Screen<F> {
    /// Declares what is in the pane: the button that closes it, where it is a drawer, and the tree.
    pub(super) fn declare_pane<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        if state.pane_has_chats() {
            self.declare_chats(page, controls, (true, leave));
            return;
        }
        for at in controls {
            if let Focus::Pane(InPane::Row(_)) = at {
                if let Some(rows) = rows(state) {
                    let tree = Id::Region(Region::Contexts);
                    self.tree.declare(page, (tree, "Context tree"), rows);
                }
                continue;
            }
            self.declare_control(page, at, leave);
        }
    }

    /// Where they lie over the window, where they do: over all of it, as the web client's.
    pub(super) fn contexts_over(&self, window: Rect) -> Option<Rect> {
        let state = self.feed.state();
        (state.has_drawer() && state.shows_contexts()).then_some(window)
    }

    pub(super) fn pane(&mut self, ui: &mut Ui<'_, Id>, pane: Rect) {
        if self.feed.state().pane_has_chats() {
            self.chats_pane(ui, pane);
            return;
        }
        let theme = self.theme.clone();
        let space = theme.space;
        ui.place(&Id::Region(Region::Pane), pane);
        ui.backend.fill(pane, 0.0, theme.bg.raised);
        let mut sides = pane;
        if self.feed.state().has_drawer() {
            sides.top = self.drawer_title(ui, &theme, pane);
            // The drawer sets its content in; docked, the pane is its content alone.
            sides = sides.inset(space.xs, space.xs);
        }
        // The line between a docked pane and the view is the pane's own last pixel.
        let rows = Rect {
            top: sides.top + space.xs2,
            right: sides.right - theme.width.thin,
            ..sides
        };
        if self.selected_in_tree != Some(self.feed.state().selected()) {
            let selected = self.feed.state().selected();
            self.selected_in_tree = Some(selected);
            let row = Id::Pane(InPane::Row(RowKey::Context(selected)));
            self.tree.bring(row);
        }
        if let Some(contexts) = self::rows(self.feed.state()) {
            ui.place(&Id::Region(Region::Contexts), rows);
            self.tree.show(ui, &theme, rows, &contexts);
        }
    }

    /// Shows what the drawer is called, with Close at its end, over a rule, and returns the rule's bottom.
    fn drawer_title(&self, ui: &mut Ui<'_, Id>, theme: &Theme, pane: Rect) -> f32 {
        let id = Id::Pane(InPane::Close);
        let size = glyph_button_size(ui, theme, None);
        let inside = pane.inset(theme.space.s, theme.space.s);
        let own = ui
            .control(&Id::Region(Region::Pane))
            .map(|it| it.name.as_str());
        let mut job = Job::new(own.unwrap_or_default(), theme.title(theme.size.m));
        job.width = (inside.width() - size.0 - theme.space.xs).max(1.0);
        let words = ui.backend.lay(job);
        let high = words.height.max(size.1);
        let down = |own: f32| ((high - own) / 2.0).round();
        let at = inside.corner().moved(0.0, down(words.height));
        ui.backend.text(at, &words, None);
        let corner = Point::new(inside.right - size.0, inside.top + down(size.1));
        let place = Rect::sized(corner, size.0, size.1);
        glyph_button(ui, theme, &id, (octicons::X, None), place);
        let bottom = inside.top + high + theme.space.s;
        let rule = Rect::new(pane.left, bottom, pane.right, bottom + theme.width.thin);
        ui.backend.fill(rule, 0.0, theme.rule);
        rule.bottom
    }
}
