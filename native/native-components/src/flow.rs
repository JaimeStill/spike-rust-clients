//! Boxes side by side.

use native_toolkit::Rect;

/// Puts boxes of these sizes side by side from the top left corner of `rect`, and starts a row wherever the next
/// has no room, with `gap` between them, across and down. Returns where each is, and the bottom of the last row. Each row's boxes
/// stand around its middle. One that is wider than `rect` is cut to it.
pub fn flow(
    rect: Rect,
    gap: (f32, f32),
    sizes: impl IntoIterator<Item = (f32, f32)>,
) -> (Vec<Rect>, f32) {
    let mut places: Vec<Rect> = Vec::new();
    let (mut left, mut top, mut bottom) = (rect.left, rect.top, rect.top);
    let mut row = 0;
    let center = |row: &mut [Rect], bottom: f32| {
        for place in row {
            *place = place.moved(0.0, ((bottom - place.bottom) / 2.0).floor());
        }
    };
    for (width, height) in sizes {
        let width = width.min(rect.width());
        if left + width > rect.right + 0.5 && places.len() > row {
            center(&mut places[row..], bottom);
            row = places.len();
            (left, top) = (rect.left, bottom + gap.1);
        }
        places.push(Rect::new(left, top, left + width, top + height));
        left += width + gap.0;
        bottom = bottom.max(top + height);
    }
    center(&mut places[row..], bottom);
    (places, bottom)
}
