//! The boxes of a layout, shown over what is in them, as a browser's inspector does.

use super::Outline;
use crate::Theme;
use native_toolkit::{Point, Rect, Ui};
use std::hash::Hash;

/// Shows each box's edge, in a color by how deep it lies, with its name in its corner. `at` is the corner that they are from.
pub fn outline<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    outlines: &[Outline],
    at: Point,
) {
    let colors = [theme.primary, theme.accent, theme.warning, theme.success];
    for own in outlines {
        let color = colors[own.depth % colors.len()];
        let place = own.rect.moved(at.x, at.y);
        ui.backend.edge(place, 0.0, theme.width.thin, color.stroke);
        let mut style = theme.code(color.ink);
        style.size = theme.size.xs * 0.8;
        style.line = style.size.ceil();
        let name = ui.words(&own.name, style);
        // A name goes in from the edge by how deep its box lies, so that those of boxes in one corner can be told.
        let corner = Point::new(place.left + own.depth as f32 * theme.space.m, place.top);
        ui.backend.fill(
            Rect::sized(corner, name.width, name.height),
            0.0,
            theme.bg.base,
        );
        ui.backend.text(corner, &name, None);
    }
}
