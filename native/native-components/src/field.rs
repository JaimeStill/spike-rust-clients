//! A field of text with its name above it.

use crate::{Theme, kbd, kbd_size};
use native_toolkit::controls::Kind;
use native_toolkit::{Field, Laid, Point, Rect, Style, Ui};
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

/// What a field says of itself while there is no text in it, in place of a name above it.
#[derive(Clone, Copy, Debug)]
pub struct Prompt<'a> {
    /// What it is for. Where it has no room, it ends in an ellipsis.
    pub words: &'a str,
    /// The key that goes to the field, which stands at its end while the keyboard is elsewhere.
    pub key: Option<&'a str>,
}

/// Shows a control of the page as a field with this text in it. What a person makes of that is the page's command.
/// Its name shows above it, or with a `prompt` only to accessibility tools.
pub fn field<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    rect: Rect,
    (text, prompt): (&str, Option<Prompt<'_>>),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let mut place = rect;
    if prompt.is_none() {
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
    let prompt = prompt.filter(|_| text.is_empty());
    let key = prompt.and_then(|it| it.key);
    let key = key.filter(|_| ui.focus() != Some(id)).map(|key| {
        let (wide, high) = kbd_size(ui, theme, key);
        let left = place.right - theme.space.xs2 - wide;
        (
            key,
            Point::new(left, (place.center().y - high / 2.0).round()),
        )
    });
    if let Some(Prompt { words, .. }) = prompt {
        let mut inside = place.inset(theme.space.xs2 + 1.0, theme.width.thin);
        if let Some((_, at)) = key {
            inside.right = (at.x - theme.space.xs3).max(inside.left);
        }
        let words = cut(ui, words, theme.words(theme.muted), inside.width());
        let at = inside
            .corner()
            .moved(0.0, (inside.height() - words.height) / 2.0);
        ui.within(inside, |ui| ui.backend.text(at, &words, None));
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
    if let Some((key, at)) = key {
        kbd(ui, theme, key, at, theme.ink);
    }
}
