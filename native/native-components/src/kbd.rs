//! A key's name in a small box, as HTML's `kbd` shows it.

use crate::Theme;
use native_surface::{Backend, Color, Job, Point, Rect, Style};
use native_view::Ui;
use std::hash::Hash;

fn style(theme: &Theme, color: Color) -> Style {
    let size = theme.text * SIZE;
    Style {
        size,
        line: (size * theme.leading.ui).floor(),
        ..theme.code(color)
    }
}

/// How large its letters are, of the text's around it.
const SIZE: f32 = 0.875;

/// How wide and high a key's box is.
pub fn kbd_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
) -> (f32, f32) {
    key_size(ui.backend, theme, name)
}

/// The same before there is a frame to show it in.
pub(crate) fn key_size(backend: &mut dyn Backend, theme: &Theme, name: &str) -> (f32, f32) {
    let words = backend.lay(Job::new(name, style(theme, theme.ink)));
    let (thin, thick) = (theme.width.thin, theme.width.thick);
    (
        (words.width + 2.0 * (theme.space.xs3 + thin)).ceil(),
        words.height + thin + thick,
    )
}

/// Shows a key's box with its top left corner at a place, its name in a color.
pub fn kbd<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    at: Point,
    color: Color,
) -> Rect {
    let (width, height) = kbd_size(ui, theme, name);
    let rect = Rect::sized(at, width, height);
    let (thin, round) = (theme.width.thin, theme.radius.s);
    ui.backend.edge(rect, round, thin, theme.outline);
    // Its lower edge is the heavier, as a key's is.
    let lower = Rect::new(
        rect.left + round / 2.0,
        rect.bottom - theme.width.thick,
        rect.right - round / 2.0,
        rect.bottom - thin,
    );
    ui.backend.fill(lower, 0.0, theme.outline);
    let words = ui.words(name, style(theme, color));
    let left = rect.left + (width - words.width) / 2.0;
    ui.backend
        .text(Point::new(left, rect.top + thin), &words, None);
    rect
}
