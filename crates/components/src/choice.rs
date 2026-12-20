//! What is chosen: one of a few options, or whether something is so.

use crate::{Theme, flow, ring};
use native_toolkit::router::Role;
use native_toolkit::{Laid, Point, Rect, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// How wide the mark before an option is, and the space after it.
const MARK: (f32, f32) = (16.0, 8.0);
/// Between two options, across and down.
const GAP: (f32, f32) = (16.0, 2.0);

fn words<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    text: &str,
) -> (Rc<Laid>, (f32, f32)) {
    let words = ui.words(text, theme.words(theme.colors.text));
    let width = words.width + theme.scaled(MARK.0 + MARK.1);
    let size = (width.ceil(), (words.height + theme.scaled(8.0)).ceil());
    (words, size)
}

/// Where each option goes in a place as wide as this, and the bottom of the last, after the choice's name.
fn options<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    names: &[(String, ())],
    rect: Rect,
) -> (Vec<Rect>, f32) {
    let sizes: Vec<_> = names
        .iter()
        .map(|(name, ())| words(ui, theme, name).1)
        .collect();
    let top = rect.top + theme.notes().line;
    let gap = (theme.scaled(GAP.0), theme.scaled(GAP.1));
    flow(Rect { top, ..rect }, gap, sizes)
}

/// How high a choice is in a place as wide as this.
pub fn choice_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> f32 {
    let role = ui.control(id).map(|control| control.role);
    let Some(Role::Choice { options: names, .. }) = role else {
        return 0.0;
    };
    options(ui, theme, &names, Rect::sized(Point::ZERO, width, 0.0)).1
}

/// Shows a control of the page as a group of options with a mark before each, of which one is chosen.
pub fn choice<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, id: &I, rect: Rect) {
    let colors = theme.colors;
    let Some(control) = ui.control(id) else {
        return;
    };
    let Role::Choice {
        chosen,
        options: names,
    } = control.role
    else {
        return;
    };
    ui.place(id, rect);
    let name = ui.words(&control.name, theme.notes());
    ui.backend.text(rect.corner(), &name, Some(colors.text));
    let places = options(ui, theme, &names, rect).0;
    for (index, ((name, ()), place)) in names.iter().zip(places).enumerate() {
        let size = theme.scaled(MARK.0).round();
        let is_chosen = chosen == Some(index);
        let at = Point::new(place.left, (place.center().y - size / 2.0).round());
        let circle = Rect::sized(at, size, size);
        let is_under = ui.pointer_on(id).is_some_and(|at| place.contains(at));
        let fill = if is_under {
            colors.hover
        } else {
            colors.background
        };
        ui.backend.fill(circle, size / 2.0, fill);
        let edge = if is_chosen {
            colors.accent
        } else {
            colors.border
        };
        ui.backend.edge(circle, size / 2.0, 1.5, edge);
        if is_chosen {
            let inside = circle.inset(size / 4.0, size / 4.0);
            ui.backend.fill(inside, size / 4.0, colors.accent);
        }
        name_beside(ui, theme, name, circle, control.refused.is_some());
        ui.place_option(id, index, place);
        if is_chosen && ui.is_marked(id) {
            ring(ui, theme, place);
        }
    }
}

/// How wide and high a check is.
pub fn check_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
) -> (f32, f32) {
    let name = ui.control(id).map_or(String::new(), |control| control.name);
    words(ui, theme, &name).1
}

/// Shows a control of the page as a box that is checked or not.
pub fn check<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, id: &I, rect: Rect) {
    let colors = theme.colors;
    let Some(control) = ui.control(id) else {
        return;
    };
    let is_checked = matches!(control.role, Role::Check { checked: true, .. });
    let size = theme.scaled(MARK.0).round();
    let at = Point::new(rect.left, (rect.center().y - size / 2.0).round());
    let square = Rect::sized(at, size, size);
    ui.place(id, rect);
    let fill = match ui.pointer_on(id) {
        _ if is_checked => colors.accent,
        Some(_) => colors.hover,
        None => colors.background,
    };
    ui.backend.fill(square, 3.0, fill);
    ui.backend.edge(square, 3.0, 1.5, colors.border);
    if is_checked {
        let tick = ui.words("\u{2713}", theme.notes());
        let at = square.center().moved(-tick.width / 2.0, -tick.height / 2.0);
        ui.backend.text(at, &tick, Some(colors.on_accent));
    }
    name_beside(ui, theme, &control.name, square, control.refused.is_some());
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
}

fn name_beside<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    mark: Rect,
    is_refused: bool,
) {
    let colors = theme.colors;
    let (words, _) = words(ui, theme, name);
    let at = Point::new(
        mark.right + theme.scaled(MARK.1),
        (mark.center().y - words.height / 2.0).round(),
    );
    let ink = if is_refused {
        colors.muted
    } else {
        colors.text
    };
    ui.backend.text(at, &words, Some(ink));
}
