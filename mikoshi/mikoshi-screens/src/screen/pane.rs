//! The side pane: the selected context's path over its actions, and the tree of contexts, docked or as a drawer.

use super::names::rows;
use super::page::Leave;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::{Command as Asked, Refusal, Task};
use mikoshi_state::focus::{Focus, InPane};
use mikoshi_state::tree::RowKey;
use native_components::glyph::octicons;
use native_components::{Theme, glyph_button, glyph_button_size};
use native_surface::{Job, Point, Rect, Segment};
use native_view::{Page, Ui};

/// The icon of an action on the selected context.
fn icon(task: &Task) -> Option<&'static [Segment]> {
    Some(match task {
        Task::CreateContext => octicons::PLUS,
        Task::RenameContext => octicons::PENCIL,
        Task::MoveContext => octicons::MOVE,
        Task::DeleteContext => octicons::TRASH,
        Task::EditRules => octicons::SHIELD,
        _ => return None,
    })
}

impl<F: Feed> Screen<F> {
    /// Declares what is in the pane: the selected context's path, right before the actions on it, and the tree.
    pub(super) fn declare_pane<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        for at in controls {
            match at {
                Focus::Pane(InPane::Row(_)) => {
                    if let Some(rows) = rows(state) {
                        let tree = Id::Region(Region::Contexts);
                        self.tree.declare(page, (tree, "Context tree"), rows);
                    }
                    continue;
                }
                Focus::Pane(InPane::Begin(Task::CreateContext)) => {
                    self.declare_said(page, [(Region::Selected, state.path_said().is_some())]);
                }
                _ => {}
            }
            self.declare_control(page, at, leave);
        }
    }

    pub(super) fn pane(&mut self, ui: &mut Ui<'_, Id>, pane: Rect) {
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
        let head = sides.inset(space.xs2, space.xs3);
        let rows_top = self.pane_head(ui, &theme, head) + space.xs3 + space.xs2;
        // The line between a docked pane and the view is the pane's own last pixel.
        let rows = Rect {
            top: rows_top,
            right: sides.right - theme.width.thin,
            ..sides
        };
        if self.selected_in_tree != Some(self.feed.state().selected()) {
            let selected = self.feed.state().selected();
            self.selected_in_tree = Some(selected);
            let row = Id::Pane(InPane::Row(RowKey::Context(selected)));
            // What a person chose in the tree itself is where they see it, and stays there. Where the focus goes to another
            // row, that is seen.
            let is_in_tree = matches!(ui.focus(), Some(Id::Pane(InPane::Row(_))));
            if ui.focus() != Some(&row) && !(is_in_tree && ui.has_gone()) {
                self.tree.bring(row);
            }
        }
        if let Some(contexts) = self::rows(self.feed.state()) {
            self.tree.show(ui, &theme, rows, &contexts);
        }
    }

    /// Shows what the drawer is called, with Close at its end, over a rule, and returns the rule's bottom.
    fn drawer_title(&self, ui: &mut Ui<'_, Id>, theme: &Theme, pane: Rect) -> f32 {
        let id = Id::Pane(InPane::Close);
        let size = glyph_button_size(ui, theme, None);
        let inside = pane.inset(theme.space.s, theme.space.s);
        let own = ui.control(&Id::Region(Region::Pane)).map(|it| it.name);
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

    /// Shows the selected context's path over its actions, and what there is to say of those, and returns the bottom.
    fn pane_head(&self, ui: &mut Ui<'_, Id>, theme: &Theme, inside: Rect) -> f32 {
        let space = theme.space;
        let style = theme.reading(theme.ink).weighing(theme.strong);
        // A line's room is there while the path is read, so that nothing moves as it comes.
        let mut top = inside.top + style.line;
        if let Some(path) = self.feed.state().path_said() {
            let mut job = Job::new(&path, style);
            job.width = inside.width().max(1.0);
            let words = ui.backend.lay(job);
            let place = Rect::sized(inside.corner(), words.width, words.height);
            ui.place(&Id::Region(Region::Selected), place);
            ui.backend.text(inside.corner(), &words, None);
            top = place.bottom.max(top);
        }
        top += space.xs3;
        let ids = self.ids(|id| matches!(id, Id::Pane(InPane::Begin(_))));
        let size = glyph_button_size(ui, theme, None);
        // A row at the end of the pane, or as many as it takes where the letters are large.
        let step = size.0 + space.xs3;
        let across = (((inside.width() + space.xs3) / step).floor() as usize).max(1);
        for row in ids.chunks(across) {
            let wide = row.len() as f32 * step - space.xs3;
            let mut left = (inside.right - wide).max(inside.left).round();
            for id in row {
                let Id::Pane(InPane::Begin(task)) = id else {
                    continue;
                };
                let place = Rect::sized(Point::new(left, top), size.0, size.1);
                if let Some(icon) = icon(task) {
                    glyph_button(ui, theme, id, (icon, None), place);
                }
                left += step;
            }
            top += size.1 + space.xs3;
        }
        top -= space.xs3;
        let create = Asked::Begin(Task::CreateContext);
        if let Err(leaf @ Refusal::HoldsNone) = self.feed.state().check(&create) {
            let mut job = Job::new(leaf.to_string(), theme.small(theme.muted));
            job.width = inside.width().max(1.0);
            let words = ui.backend.lay(job);
            let at = Point::new(inside.left, top + space.xs2);
            ui.backend.text(at, &words, None);
            top = at.y + words.height;
        }
        top
    }
}
