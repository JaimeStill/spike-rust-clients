//! A button.

use crate::Theme;
use native_toolkit::{Job, Laid, Point, Rect, Ui};
use std::hash::Hash;
use std::rc::Rc;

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
    button_size_within(ui, theme, id, f32::INFINITY)
}

/// How wide and high a control is as a button at most `most` wide, its name broken onto lines to fit.
pub fn button_size_within<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    most: f32,
) -> (f32, f32) {
    let control = ui.control(id);
    let name = control.as_ref().map_or("", |control| &control.name);
    let words = label(ui, theme, name, most);
    size(theme, &words)
}

/// A button's name, broken onto lines to keep the button at most `most` wide.
fn label<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    most: f32,
) -> Rc<Laid> {
    let mut job = Job::new(name, theme.words(theme.ink));
    // A little over, so that a name laid out at its own width isn't broken by rounding.
    job.width = (most - 2.0 * theme.space.xs + 0.5).max(1.0);
    ui.backend.lay(job)
}

/// How wide and high a button with this name is, shown or not, as for the room kept for one that may come.
pub fn label_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
) -> (f32, f32) {
    let words = ui.words(name, theme.words(theme.ink));
    size(theme, &words)
}

fn size(theme: &Theme, words: &Laid) -> (f32, f32) {
    let (across, down) = (theme.space.xs, theme.space.xs3);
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
    button_within(ui, theme, kind, id, f32::INFINITY, place)
}

/// Shows a control of the page as a button at most `most` wide, its name broken onto lines to fit.
pub fn button_within<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    id: &I,
    most: f32,
    place: impl FnOnce(f32, f32) -> Point,
) -> Rect {
    // One that isn't on the page has no name and can't be used.
    let control = ui.control(id);
    let name = control.as_ref().map_or("", |control| &control.name);
    let words = label(ui, theme, name, most);
    let (width, height) = size(theme, &words);
    let rect = Rect::sized(place(width, height), width, height);
    ui.place(id, rect);
    let is_usable = control.is_some_and(|control| control.refused.is_none());
    let (fill, edge, ink) = match kind {
        _ if !is_usable => (theme.bg.raised, theme.rule, theme.muted),
        Kind::Primary => (theme.primary.solid, theme.primary.solid, theme.primary.on),
        Kind::Link => (theme.bg.base, theme.bg.base, theme.primary.ink),
        Kind::Plain if ui.pointer_on(id).is_some() => (theme.bg.hover, theme.outline, theme.ink),
        Kind::Plain => (theme.bg.control, theme.outline, theme.ink),
    };
    ui.backend.fill(rect, theme.radius.s, fill);
    ui.backend
        .edge(rect, theme.radius.s, theme.width.thin, edge);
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
    let reach = theme.focus_reach - theme.width.thick / 2.0;
    let around = rect.inset(-reach, -reach);
    let corner = theme.radius.s + reach;
    ui.backend
        .edge(around, corner, theme.width.thick, theme.primary.ink);
}
