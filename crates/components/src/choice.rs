//! What is chosen: one of a few options, or whether something is so.

use crate::{Theme, flow, ring};
use native_toolkit::router::Role;
use native_toolkit::{Laid, Point, Rect, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// A label's words, and how wide and high it is with its mark.
fn words<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    text: &str,
) -> (Rc<Laid>, (f32, f32)) {
    let words = ui.words(text, theme.words(theme.ink));
    let width = words.width + mark(theme) + theme.space.xs2;
    let size = (width.ceil(), (words.height + theme.space.xs2).ceil());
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
    let gap = (theme.space.s, theme.space.xs3 / 2.0);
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
    ui.backend.text(rect.corner(), &name, Some(theme.ink));
    let places = options(ui, theme, &names, rect).0;
    for (index, ((name, ()), place)) in names.iter().zip(places).enumerate() {
        let size = mark(theme);
        let is_chosen = chosen == Some(index);
        let at = Point::new(place.left, (place.center().y - size / 2.0).round());
        let circle = Rect::sized(at, size, size);
        let is_under = ui.pointer_on(id).is_some_and(|at| place.contains(at));
        let fill = if is_under {
            theme.bg.hover
        } else {
            theme.bg.base
        };
        ui.backend.fill(circle, size / 2.0, fill);
        let edge = if is_chosen {
            theme.primary.solid
        } else {
            theme.outline
        };
        ui.backend
            .edge(circle, size / 2.0, theme.width.thin * 1.5, edge);
        if is_chosen {
            let inside = circle.inset(size / 4.0, size / 4.0);
            ui.backend.fill(inside, size / 4.0, theme.primary.solid);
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
    let Some(control) = ui.control(id) else {
        return;
    };
    let is_checked = matches!(control.role, Role::Check { checked: true, .. });
    let size = mark(theme);
    let at = Point::new(rect.left, (rect.center().y - size / 2.0).round());
    let square = Rect::sized(at, size, size);
    ui.place(id, rect);
    let fill = match ui.pointer_on(id) {
        _ if is_checked => theme.primary.solid,
        Some(_) => theme.bg.hover,
        None => theme.bg.base,
    };
    ui.backend.fill(square, theme.radius.s / 2.0, fill);
    let edge = theme.width.thin * 1.5;
    ui.backend
        .edge(square, theme.radius.s / 2.0, edge, theme.outline);
    if is_checked {
        let tick = ui.words("\u{2713}", theme.notes());
        let at = square.center().moved(-tick.width / 2.0, -tick.height / 2.0);
        ui.backend.text(at, &tick, Some(theme.primary.on));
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
    let (words, _) = words(ui, theme, name);
    let at = Point::new(
        mark.right + theme.space.xs2,
        (mark.center().y - words.height / 2.0).round(),
    );
    let ink = if is_refused { theme.muted } else { theme.ink };
    ui.backend.text(at, &words, Some(ink));
}

/// How wide a radio's circle or a check's square is: as large as the running text.
fn mark(theme: &Theme) -> f32 {
    (theme.size.m + theme.width.thin).round()
}
