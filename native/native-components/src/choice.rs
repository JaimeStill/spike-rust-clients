//! What is chosen: one of a few options, or whether something is so.

use crate::field::name_above;
use crate::{Theme, flow, ring};
use native_interface::{Control, Kind};
use native_surface::{Job, Laid, Point, Rect};
use native_view::Ui;
use std::hash::Hash;
use std::rc::Rc;

/// A label's words, broken to fit beside its mark in a place as wide as `width`, and how wide and high it is with its
/// mark.
fn words<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    text: &str,
    width: f32,
) -> (Rc<Laid>, (f32, f32)) {
    let beside = mark(theme) + theme.space.xs2;
    let mut job = Job::new(text, theme.reading(theme.ink));
    job.width = (width - beside).max(1.0);
    let words = ui.backend.lay(job);
    let size = (
        (words.width + beside).ceil(),
        (words.height + theme.space.xs2).ceil(),
    );
    (words, size)
}

/// Where each option goes in a place as wide as this, and the bottom of the last, after the choice's name.
fn options<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (name, names): (&str, &[(String, ())]),
    rect: Rect,
) -> (Vec<Rect>, f32) {
    let sizes: Vec<_> = names
        .iter()
        .map(|(name, ())| words(ui, theme, name, rect.width()).1)
        .collect();
    let top = rect.top + name_above(ui, theme, name, rect.width()).height;
    let gap = (theme.space.s, theme.space.xs3 / 2.0);
    flow(Rect { top, ..rect }, gap, sizes)
}

/// Where a choice's chosen option is, in a place as wide as this whose corner is at zero, if one is chosen.
pub fn chosen_place<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> Option<Rect> {
    let control = ui.control(id)?;
    let Kind::Choice {
        chosen: Some(chosen),
        options: names,
        ..
    } = &control.kind
    else {
        return None;
    };
    let names = (control.name.as_str(), &names[..]);
    let places = options(ui, theme, names, Rect::sized(Point::ZERO, width, 0.0)).0;
    places.get(*chosen).copied()
}

/// How high a choice is in a place as wide as this.
pub fn choice_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> f32 {
    let control = ui.control(id);
    control.map_or(0.0, |it| choice_height_of(ui, theme, it, width))
}

/// The same of one that isn't on the page, as for the room that is kept of one that has gone.
pub fn choice_height_of<I: Clone + PartialEq + Hash, C>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    control: &Control<C>,
    width: f32,
) -> f32 {
    let Kind::Choice { options: names, .. } = &control.kind else {
        return 0.0;
    };
    // What each sends says nothing of its size.
    let names: Vec<_> = names.iter().map(|(name, _)| (name.clone(), ())).collect();
    let names = (control.name.as_str(), &names[..]);
    options(ui, theme, names, Rect::sized(Point::ZERO, width, 0.0)).1
}

/// Shows a control of the page as a group of options with a mark before each, of which one is chosen,
/// or none yet.
pub fn choice<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, id: &I, rect: Rect) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let Kind::Choice {
        chosen,
        options: names,
        ..
    } = &control.kind
    else {
        return;
    };
    ui.place(id, rect);
    let is_off = !ui.takes_press(id);
    let name = name_above(ui, theme, &control.name, rect.width());
    ui.backend.text(rect.corner(), &name, Some(theme.ink));
    let places = options(ui, theme, (&control.name, names), rect).0;
    for (index, ((name, ()), place)) in names.iter().zip(places).enumerate() {
        let size = mark(theme);
        let is_chosen = *chosen == Some(index);
        let circle = Rect::sized(first_line(theme, place, size), size, size);
        let is_under = !is_off && ui.pointer_on(id).is_some_and(|at| place.contains(at));
        let fill = if is_under {
            theme.bg.hover
        } else {
            theme.bg.base
        };
        ui.backend.fill(circle, size / 2.0, fill);
        let of_chosen = if is_off {
            theme.faint
        } else {
            theme.primary.solid
        };
        let edge = if is_chosen { of_chosen } else { theme.outline };
        ui.backend
            .edge(circle, size / 2.0, theme.width.thin * 1.5, edge);
        if is_chosen {
            let inside = circle.inset(size / 4.0, size / 4.0);
            ui.backend.fill(inside, size / 4.0, of_chosen);
        }
        name_beside(ui, theme, name, (circle, place), is_off);
        ui.place_option(id, index, place);
        // While none is chosen the first is the one that has the keyboard, as in a browser's group of radios.
        if (is_chosen || (chosen.is_none() && index == 0)) && ui.is_marked(id) {
            ring(ui, theme, place);
        }
    }
}

/// How wide and high a check with this `label` is in a place as wide as `width`, broken to fit.
pub fn check_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    label: &str,
    width: f32,
) -> (f32, f32) {
    words(ui, theme, label, width).1
}

/// Shows a control of the page as a box that is checked or not, with a `label` beside it: its name, or the start of that
/// where what stands around it says the rest to the eye (WCAG 2.2's 2.5.3).
pub fn check<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, label): (Rect, &str),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let is_checked = matches!(control.kind, Kind::Check { checked: true, .. });
    let size = mark(theme);
    let square = Rect::sized(first_line(theme, rect, size), size, size);
    ui.place(id, rect);
    let is_off = !ui.takes_press(id);
    let fill = match ui.pointer_on(id) {
        _ if is_off => theme.bg.base,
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
        let ink = if is_off {
            theme.faint
        } else {
            theme.primary.on
        };
        ui.backend.text(at, &tick, Some(ink));
    }
    name_beside(ui, theme, label, (square, rect), is_off);
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
}

/// Writes a name beside its mark, in what is left of `place`, as many lines as it takes: faint where it `is_off`, as a
/// button's.
fn name_beside<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    (mark, place): (Rect, Rect),
    is_off: bool,
) {
    // The place is as wide as the words were, rounded up, so they break there as they did.
    let (words, _) = words(ui, theme, name, place.width() + 0.5);
    let at = Point::new(
        mark.right + theme.space.xs2,
        place.top + theme.space.xs2 / 2.0,
    );
    let ink = if is_off { theme.faint } else { theme.ink };
    ui.backend
        .text(Point::new(at.x, at.y.round()), &words, Some(ink));
}

/// Where a mark this large goes in a place: at its left, beside the middle of the first line of its name.
fn first_line(theme: &Theme, place: Rect, size: f32) -> Point {
    let line = theme.reading(theme.ink).line;
    let middle = place.top + theme.space.xs2 / 2.0 + line / 2.0;
    Point::new(place.left, (middle - size / 2.0).round())
}

/// How wide a radio's circle or a check's square is: as large as the running text.
fn mark(theme: &Theme) -> f32 {
    (theme.size.m + theme.width.thin).round()
}
