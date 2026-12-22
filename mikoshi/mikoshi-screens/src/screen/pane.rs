//! The side pane: its actions and the tree of contexts, docked or as a drawer.

use super::names::rows;
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::InPane;
use native_components::{button_size, flow, label_size};
use native_toolkit::{Rect, Ui};

impl<F: Feed> Screen<F> {
    pub(super) fn pane(&mut self, ui: &mut Ui<'_, Id>, pane: Rect) {
        let theme = self.theme.clone();
        ui.place(&Id::Region(Region::Pane), pane);
        let inside = pane.inset(theme.space.xs, theme.space.xs2);
        let ids = self.ids(|id| matches!(id, Id::Pane(_)));
        let bottom = self.put_all(ui, &ids, inside);
        // The head keeps the room for every action it may offer, so that choosing a context moves no row beneath it.
        let gap = theme.space.xs2;
        let all = self.feed.state().pane_labels().into_iter();
        let mut sizes: Vec<_> = all.map(|name| label_size(ui, &theme, name)).collect();
        if ids.contains(&Id::Pane(InPane::Close)) {
            sizes.insert(0, button_size(ui, &theme, &Id::Pane(InPane::Close)));
        }
        let bottom = bottom.max(flow(inside, (gap, gap), sizes).1);
        let rows = Rect {
            top: bottom + 10.0,
            right: pane.right - 1.0,
            ..pane
        };
        if let Some(contexts) = self::rows(self.feed.state()) {
            self.tree.show(ui, &theme, rows, &contexts);
        }
    }
}
