//! A button.

use crate::Theme;
use native_toolkit::{Laid, Point, Rect, Ui};
use std::hash::Hash;

/// How much a button asks to be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one to press.
    Primary,
    /// Any other.
    Plain,
    /// One that goes somewhere, as a link in a text does.
    Link,
}

/// How wide and high a control is as a button.
pub fn button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
) -> (f32, f32) {
    let control = ui.control(id);
    let name = control.as_ref().map_or("", |control| &control.name);
    let words = ui.words(name, theme.words(theme.colors.text));
    size(theme, &words)
}

fn size(theme: &Theme, words: &Laid) -> (f32, f32) {
    let (across, down) = (theme.scaled(12.0), theme.scaled(4.0));
    (
        (words.width + 2.0 * across).ceil(),
        (words.height + 2.0 * down).ceil(),
    )
}

/// Shows a control of the page as a button. `place` says where its top left corner goes, given how wide and
/// high it is.
pub fn button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    id: &I,
    place: impl FnOnce(f32, f32) -> Point,
) -> Rect {
    let colors = theme.colors;
    // One that isn't on the page has no name and can't be used.
    let control = ui.control(id);
    let name = control.as_ref().map_or("", |control| &control.name);
    let words = ui.words(name, theme.words(colors.text));
    let (width, height) = size(theme, &words);
    let rect = Rect::sized(place(width, height), width, height);
    ui.place(id, rect);
    let is_usable = control.is_some_and(|control| control.refused.is_none());
    let (fill, edge, ink) = match kind {
        _ if !is_usable => (colors.raised, colors.line, colors.muted),
        Kind::Primary => (colors.accent, colors.accent, colors.on_accent),
        Kind::Link => (colors.background, colors.background, colors.link),
        Kind::Plain if ui.pointer_on(id).is_some() => (colors.hover, colors.border, colors.text),
        Kind::Plain => (colors.background, colors.border, colors.text),
    };
    ui.backend.fill(rect, 5.0, fill);
    ui.backend.edge(rect, 5.0, 1.0, edge);
    let middle = rect.center();
    let at = middle.moved(-words.width / 2.0, -words.height / 2.0);
    ui.backend.text(at, &words, Some(ink));
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
    rect
}

/// The outline around what has the keyboard, just outside it.
pub fn ring<I>(ui: &mut Ui<'_, I>, theme: &Theme, rect: Rect) {
    let around = rect.inset(-3.0, -3.0);
    ui.backend.edge(around, 7.0, 2.0, theme.colors.text);
}
