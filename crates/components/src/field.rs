//! A field of text with its name above it.

use crate::Theme;
use native_toolkit::router::Role;
use native_toolkit::{Field, Laid, Rect, Style, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// The space between a name and what it names.
const GAP: f32 = 4.0;

/// How high a field of this many lines is, with its name.
pub fn field_height(theme: &Theme, lines: u16, is_named: bool) -> f32 {
    let name = if is_named {
        theme.notes().line + theme.scaled(GAP)
    } else {
        0.0
    };
    let line = theme.words(theme.colors.text).line;
    (name + line * f32::from(lines) + theme.scaled(14.0)).ceil()
}

/// Lays a text out on one line this wide, and ends it early where it has no room.
fn cut<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    text: &str,
    style: Style,
    width: f32,
) -> Rc<Laid> {
    let whole = ui.words(text, style);
    if whole.width <= width {
        return whole;
    }
    let dots = ui.words("\u{2026}", style).width;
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
    let colors = theme.colors;
    let Some(control) = ui.control(id) else {
        return;
    };
    let mut place = rect;
    if hint.is_none() {
        let name = ui.words(&control.name, theme.notes());
        ui.backend.text(rect.corner(), &name, Some(colors.text));
        place.top += theme.notes().line + theme.scaled(GAP);
    }
    let (width, edge) = if ui.focus() == Some(id) {
        (2.0, colors.accent)
    } else {
        (1.0, colors.border)
    };
    ui.backend.fill(place, 6.0, colors.background);
    ui.backend.edge(place, 6.0, width, edge);
    let style = theme.words(colors.text);
    if let Some(hint) = hint.filter(|_| text.is_empty()) {
        let inside = place.inset(9.0, 1.0);
        let hint = cut(ui, hint, theme.words(colors.muted), inside.width());
        let at = inside
            .corner()
            .moved(0.0, (inside.height() - hint.height) / 2.0);
        ui.within(inside, |ui| ui.backend.text(at, &hint, None));
    }
    let lines = matches!(control.role, Role::Area { .. });
    let field = Field {
        name: &control.name,
        text: &mut text.to_owned(),
        rect: place,
        style,
        marks: (colors.selection, colors.accent),
        lines,
    };
    ui.edit(id, field);
}
