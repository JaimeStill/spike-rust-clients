//! The header, across the top.

use super::{Id, Screen, TITLE};
use crate::Feed;
use mikoshi_state::focus::InHeader;
use native_components::{button_size, field_height, flow};
use native_toolkit::{Rect, Ui};

impl<F: Feed> Screen<F> {
    /// Shows the header, and returns its bottom.
    pub(super) fn header(&mut self, ui: &mut Ui<'_, Id>, window: Rect) -> f32 {
        let theme = self.theme.clone();
        let inside = window.inset(theme.space.xs, theme.space.xs2);
        let gap = theme.space.xs2;
        let title = theme.heading(theme.size.l, theme.ink);
        let title = ui.words(TITLE, title);
        let of = |control| Id::Header(control);
        let mut all = vec![of(InHeader::Contexts)];
        let buttons = self.ids(|id| {
            matches!(id, Id::Header(control)
                if !matches!(control, InHeader::Contexts | InHeader::Search))
        });
        let contexts = button_size(ui, &theme, &all[0]);
        all.extend(buttons);
        let mut sizes = vec![contexts, (title.width, title.height)];
        for id in &all[1..] {
            sizes.push(button_size(ui, &theme, id));
        }
        let search = field_height(&theme, 1, false);
        let buttons = sizes[2..].iter().map(|it| it.0 + gap).sum::<f32>();
        let left = contexts.0 + title.width + 3.0 * gap;
        let room = inside.width() - left - buttons;
        let is_one_row = room > theme.em(160.0 / 15.0);
        let place = if is_one_row {
            sizes.insert(2, (room.min(theme.em(28.0)), search));
            2
        } else {
            sizes.push((inside.width(), search));
            sizes.len() - 1
        };
        let (mut places, bottom) = flow(inside, (gap, gap), sizes);
        if is_one_row {
            let shift = inside.right - places.last().map_or(inside.right, |last| last.right);
            for place in &mut places[3..] {
                *place = place.moved(shift, 0.0);
            }
        }
        let field = places.remove(place);
        let name = places.remove(1);
        ui.backend.text(name.corner(), &title, None);
        // Where Tab goes is the state's to say; this is only where things stand.
        for (id, place) in all.iter().zip(places) {
            self.put(ui, id, place);
        }
        self.put(ui, &of(InHeader::Search), field);
        let line = bottom + theme.space.xs2;
        let line = Rect::new(window.left, line - theme.width.thin, window.right, line);
        ui.backend.fill(line, 0.0, theme.rule);
        line.bottom
    }
}
