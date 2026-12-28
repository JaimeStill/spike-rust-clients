//! Tabs, over a line that goes on past them: the one that shows is underlined, and in the ink of text. They look the same whether each
//! leads to a page of its own, as a [link](Kind::Link), or all of them are one [choice](Kind::Choice) of what stands beneath.

use crate::{Theme, ring};
use native_interface::{Control, Kind};
use native_surface::{Point, Rect};
use native_view::Ui;
use std::hash::Hash;

/// How wide and high a tab of this name is, its underline included.
pub fn tab_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
) -> (f32, f32) {
    let words = ui.words(name, theme.reading(theme.ink));
    let under = 2.0 * theme.space.xs3 + theme.width.thick;
    (words.width.ceil(), (words.height + under).ceil())
}

/// Shows a tab of this name in a place of [`tab_size`]. Its place as a control, and the keyboard's ring, are for who calls.
pub fn tab<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (name, shows): (&str, bool),
    place: Rect,
) {
    let ink = if shows { theme.ink } else { theme.primary.ink };
    let words = ui.words(name, theme.reading(ink));
    let at = place.corner().moved(0.0, theme.space.xs3);
    ui.backend.text(at, &words, None);
    if shows {
        let under = Rect {
            top: place.bottom - theme.width.thick,
            ..place
        };
        ui.backend.fill(under, 0.0, theme.accent.stroke);
    }
}

/// Where each tab goes, side by side from this corner on.
fn places<I: Clone + PartialEq + Hash, C>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    control: &Control<C>,
    corner: Point,
) -> Vec<Rect> {
    let Kind::Choice { options, .. } = &control.kind else {
        return Vec::new();
    };
    let mut left = corner.x;
    let places = options.iter().map(|(name, _)| {
        let (wide, high) = tab_size(ui, theme, name);
        let place = Rect::sized(Point::new(left, corner.y), wide, high);
        left = place.right + theme.space.xs;
        place
    });
    places.collect()
}

/// How wide and high the tabs of a control of the page are.
pub fn tabs_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
) -> (f32, f32) {
    let control = ui.control(id);
    let places = control.map(|it| places(ui, theme, it, Point::ZERO));
    let last = places.and_then(|it| it.last().copied());
    last.map_or((0.0, 0.0), |it| (it.right, it.bottom))
}

/// Shows a choice of the page as tabs, in a place of [`tabs_size`].
pub fn tabs<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, id: &I, rect: Rect) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let Kind::Choice {
        chosen, options, ..
    } = &control.kind
    else {
        return;
    };
    ui.place(id, rect);
    let places = places(ui, theme, control, rect.corner());
    for (index, ((name, ()), place)) in options.iter().zip(places).enumerate() {
        let shows = *chosen == Some(index);
        tab(ui, theme, (name, shows), place);
        ui.place_option(id, index, place);
        if shows && ui.is_marked(id) {
            ring(ui, theme, place);
        }
    }
}
