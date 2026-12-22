//! A field of text with its name above it.

use crate::Theme;
use native_toolkit::controls::Kind;
use native_toolkit::{Field, Laid, Rect, Style, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// How high a field of this many lines is, with its name.
pub fn field_height(theme: &Theme, lines: u16, is_named: bool) -> f32 {
    let name = if is_named {
        theme.notes().line + theme.space.xs3
    } else {
        0.0
    };
    if lines == 1 {
        // As high as a button, which often stands beside it.
        let around = 2.0 * (theme.space.xs3 + theme.width.thin);
        return (name + theme.control(theme.ink).line + around).ceil();
    }
    let line = theme.words(theme.ink).line;
    (name + line * f32::from(lines) + 2.0 * theme.space.xs2).ceil()
}

/// Lays a text out on one line this wide, and ends it early where it has no room.
fn cut<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    text: &str,
    style: Style,
    width: f32,
) -> Rc<Laid> {
    let whole = ui.words(text, style.clone());
    if whole.width <= width {
        return whole;
    }
    let dots = ui.words("\u{2026}", style.clone()).width;
    let stops = whole.lines().first().map_or(&[][..], |line| &line.stops);
    let fits = stops.iter().rfind(|(_, x)| x + dots + 1.0 <= width);
    let end = fits.map_or(0, |(offset, _)| *offset);
    ui.words(&format!("{}\u{2026}", text[..end].trim_end()), style)
}

/// Shows a control of the page as a field with this text in it. What a person makes of that is the page's command.
/// Its name shows above it, or with `hint`, which shows while there is no text, only to accessibility tools.
pub fn field<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    rect: Rect,
    (text, hint): (&str, Option<&str>),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let mut place = rect;
    if hint.is_none() {
        let name = ui.words(&control.name, theme.notes());
        ui.backend.text(rect.corner(), &name, Some(theme.ink));
        place.top += theme.notes().line + theme.space.xs3;
    }
    let (width, edge) = if ui.focus() == Some(id) {
        (theme.width.thick, theme.primary.ink)
    } else {
        (theme.width.thin, theme.outline)
    };
    ui.backend.fill(place, theme.radius.s, theme.bg.base);
    ui.backend.edge(place, theme.radius.s, width, edge);
    let lines = matches!(control.kind, Kind::Area { .. });
    let style = if lines {
        theme.words(theme.ink)
    } else {
        theme.control(theme.ink)
    };
    if let Some(hint) = hint.filter(|_| text.is_empty()) {
        let inside = place.inset(theme.space.xs2 + 1.0, theme.width.thin);
        let hint = cut(ui, hint, theme.words(theme.muted), inside.width());
        let at = inside
            .corner()
            .moved(0.0, (inside.height() - hint.height) / 2.0);
        ui.within(inside, |ui| ui.backend.text(at, &hint, None));
    }
    let field = Field {
        name: &control.name,
        text: &mut text.to_owned(),
        rect: place,
        style,
        marks: (theme.primary.tint, theme.primary.ink),
        lines,
    };
    ui.edit(id, field);
}
