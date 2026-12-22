//! One value of a few between two arrows, "◀ zen ▶", as the web's settings rows show it: a radio group underneath
//! (WAI-ARIA APG), whose arrows are the group's Left and Right.

use crate::Theme;
use native_toolkit::controls::{Key, Kind};
use native_toolkit::{FillRule, Job, Laid, Paint, Path, Point, Rect, Style, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// How large an arrow is, of the text's size.
const ARROW: f32 = 0.625;
/// How wide the value's place is at least, in the code font's digits, so that the arrows keep still.
const VALUE: f32 = 11.0;

/// A row laid out in a place as wide as asked.
struct Row {
    name: Rc<Laid>,
    value: Rc<Laid>,
    /// Which option shows.
    chosen: usize,
    /// Where the value may stand, between the arrows' places, from the row's corner.
    middle: Rect,
    arrows: [Rect; 2],
    /// Where the name stands.
    at: Point,
    height: f32,
}

fn body(theme: &Theme, style: Style) -> Style {
    Style {
        line: (theme.size.m * theme.leading.body).round(),
        size: theme.size.m,
        ..style
    }
}

fn lay<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> Option<Row> {
    let control = ui.control(id)?;
    let Kind::Choice {
        chosen, options, ..
    } = control.kind
    else {
        return None;
    };
    let chosen = chosen?;
    let (thin, gap) = (theme.width.thin, theme.space.xs2);
    let pad = (theme.space.xs2 + thin, theme.space.xs3 + thin);
    let inner = (width - 2.0 * pad.0).max(1.0);
    let ink = body(theme, theme.words(theme.muted));
    let code = body(theme, theme.code(theme.ink));
    let arrow = theme.size.m * ARROW + 2.0 * theme.space.xs3;
    let digit = ui.words("0", code.clone()).width;
    let text = options.get(chosen).map_or("", |it| &it.0);
    let natural = ui.words(text, code.clone()).width.ceil();
    let widest = control.name.split_whitespace();
    let widest = widest.map(|word| ui.words(word, ink.clone()).width.ceil());
    let widest = widest.fold(0.0, f32::max);
    let around = 2.0 * (arrow + gap);
    // Beside its name, or under it where a word of either would break.
    let beside = inner - around - gap - widest;
    let is_beside = beside >= natural;
    let room = if is_beside { beside } else { inner - around };
    let place = natural.max(VALUE * digit).min(room).max(1.0);
    let mut value = Job::new(text, code);
    // A little over, so that a value laid out at its own width isn't broken by rounding.
    value.width = place + 0.5;
    let value = ui.backend.lay(value);
    let mut name = Job::new(&control.name, ink);
    name.width = if is_beside {
        inner - around - gap - place
    } else {
        inner
    };
    let name = ui.backend.lay(name);
    let high = value.height.max(name.height);
    let (top, bottom) = if is_beside {
        (pad.1, pad.1 + high)
    } else {
        (pad.1 + name.height, pad.1 + name.height + value.height)
    };
    let right = width - pad.0;
    let last = Rect::new(right - arrow, top, right, bottom);
    let middle = Rect::new(last.left - gap - place, top, last.left - gap, bottom);
    let first = Rect::new(middle.left - gap - arrow, top, middle.left - gap, bottom);
    let beside = if is_beside {
        (high - name.height) / 2.0
    } else {
        0.0
    };
    Some(Row {
        at: Point::new(pad.0, pad.1 + beside),
        name,
        value,
        chosen,
        middle,
        arrows: [first, last],
        height: bottom + pad.1,
    })
}

/// How wide a choice is at the least as a value between arrows beside its whole name, with room for any of its options, so
/// that the arrows keep still.
pub fn stepper_width<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
) -> f32 {
    let Some(control) = ui.control(id) else {
        return 0.0;
    };
    let Kind::Choice { options, .. } = control.kind else {
        return 0.0;
    };
    let ink = body(theme, theme.words(theme.muted));
    let code = body(theme, theme.code(theme.ink));
    let name = ui.words(&control.name, ink).width.ceil();
    let values = options.iter().map(|(text, ())| text);
    let values = values.map(|text| ui.words(text, code.clone()).width.ceil());
    let arrow = theme.size.m * ARROW + 2.0 * theme.space.xs3;
    let pad = theme.space.xs2 + theme.width.thin;
    let around = 2.0 * (pad + arrow) + 3.0 * theme.space.xs2;
    (name + values.fold(0.0, f32::max) + around).ceil() + 1.0
}

/// How high a choice is as a value between arrows, in a place as wide as this.
pub fn stepper_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> f32 {
    lay(ui, theme, id, width).map_or(0.0, |row| row.height)
}

/// Shows a choice of the page as its name and its chosen value between two arrows, each a part that does what the
/// Left or the Right arrow key does. The row is framed while it has the keyboard.
pub fn stepper<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, id: &I, rect: Rect) {
    let Some(row) = lay(ui, theme, id, rect.width()) else {
        return;
    };
    ui.place(id, rect);
    if ui.is_marked(id) {
        ui.backend.fill(rect, theme.radius.s, theme.bg.control);
        ui.backend
            .edge(rect, theme.radius.s, theme.width.thick, theme.outline);
    }
    let moved = |it: Rect| it.moved(rect.left, rect.top);
    ui.backend
        .text(row.at.moved(rect.left, rect.top), &row.name, None);
    let middle = moved(row.middle);
    ui.place_option(id, row.chosen, middle);
    let at = middle
        .center()
        .moved(-row.value.width / 2.0, -row.value.height / 2.0);
    ui.backend
        .text(Point::new(at.x.round(), at.y.round()), &row.value, None);
    for (place, key, toward) in [
        (moved(row.arrows[0]), Key::Left, -1.0),
        (moved(row.arrows[1]), Key::Right, 1.0),
    ] {
        ui.place_key(id, place, key);
        let is_under = ui.pointer_on(id).is_some_and(|at| place.contains(at));
        let ink = if is_under { theme.ink } else { theme.faint };
        let half = theme.size.m * ARROW / 2.0;
        let (mid, reach) = (place.center(), half * toward);
        let path = Path::new()
            .move_to(mid.moved(reach, 0.0))
            .line_to(mid.moved(-reach, -half))
            .line_to(mid.moved(-reach, half))
            .close();
        ui.backend.path(&path, Paint::fill(ink, FillRule::NonZero));
    }
}
