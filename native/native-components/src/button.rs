//! A button.

use crate::{Theme, glyph, kbd, kbd_size};
use native_surface::{Color, Job, Laid, Point, Rect, Segment, Style};
use native_view::{Hint, Ui};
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
    label_size_within(ui, theme, name, most)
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

/// The same of one that is at most `most` wide, its name broken onto lines for that.
pub fn label_size_within<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    most: f32,
) -> (f32, f32) {
    let words = label(ui, theme, name, most);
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
    // One that isn't on the page has no name.
    let name = ui.control(id).map_or(String::new(), |control| control.name);
    button_saying(ui, theme, kind, (id, &name), most, place)
}

/// Shows a control of the page as a button that says less than its name does, where what stands beside it says the rest:
/// `Pause` on the row of the file that it pauses. A tool is told the name, which has to hold these words as they are, so
/// that who speaks to the machine can say what they see (WCAG 2.5.3).
pub fn button_saying<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    (id, said): (&I, &str),
    most: f32,
    place: impl FnOnce(f32, f32) -> Point,
) -> Rect {
    // One that isn't on the page can't be used.
    let control = ui.control(id);
    let words = label(ui, theme, said, most);
    let (width, height) = size(theme, &words);
    let rect = Rect::sized(place(width, height), width, height);
    ui.place(id, rect);
    let is_usable = control.is_some_and(|control| control.refused.is_none());
    let (fill, edge, ink) = match kind {
        Kind::Primary if is_usable => (theme.primary.solid, theme.primary.solid, theme.primary.on),
        Kind::Link if is_usable => (theme.bg.base, theme.bg.base, theme.primary.ink),
        _ => plain(theme, is_usable, ui.pointer_on(id).is_some()),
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

/// The ground, the edge and the ink of a plain button, by whether it can be used and the pointer is on it. One that
/// can't be keeps its edge, and has the ground of the page and faint ink, as the web client's does.
fn plain(theme: &Theme, is_usable: bool, is_under: bool) -> (Color, Color, Color) {
    match (is_usable, is_under) {
        (false, _) => (theme.bg.base, theme.outline, theme.faint),
        (true, true) => (theme.bg.hover, theme.primary.stroke, theme.ink),
        (true, false) => (theme.bg.control, theme.outline, theme.ink),
    }
}

/// How wide and high a button of a glyph is, with its key where it has one.
pub fn glyph_button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    key: Option<&str>,
) -> (f32, f32) {
    let (across, down) = (theme.space.xs2, theme.space.xs3);
    let thin = theme.width.thin;
    let wide = key.map_or(0.0, |key| theme.space.xs3 + kbd_size(ui, theme, key).0);
    let mark = theme.size.m;
    (
        (mark + wide + 2.0 * (across + thin)).ceil(),
        (theme.control(theme.ink).line + 2.0 * (down + thin)).ceil(),
    )
}

/// Shows a control of the page as a glyph and the key that does the same, where one does, in a place of
/// [`glyph_button_size`]. Its name is its hint, with what is said about it where no key is shown, which shows under it while a person rests on it, and an accessibility tool is told it.
pub fn glyph_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (icon, key): (&[Segment], Option<&str>),
    rect: Rect,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    ui.place(id, rect);
    let is_under = ui.pointer_on(id).is_some();
    let (fill, edge, ink) = plain(theme, control.refused.is_none(), is_under);
    let (round, thin) = (theme.radius.s, theme.width.thin);
    ui.backend.fill(rect, round, fill);
    ui.backend.edge(rect, round, thin, edge);
    let size = theme.size.m;
    let left = rect.left + thin + theme.space.xs2;
    let middle = rect.center().y;
    let at = Point::new(left.round(), (middle - size / 2.0).round());
    glyph(ui.backend, icon, at, size, ink);
    if let Some(key) = key {
        let high = kbd_size(ui, theme, key).1;
        let at = Point::new(
            (left + size + theme.space.xs3).round(),
            (middle - high / 2.0).round(),
        );
        kbd(ui, theme, key, at, ink);
    }
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
    if is_under || ui.is_marked(id) {
        // What has no room beside the glyph, such as the name of a chord, stands with the name.
        let about = control.about.filter(|_| key.is_none());
        let said = match about {
            Some(about) => format!("{} ({about})", control.name),
            None => control.name,
        };
        hint(ui, theme, id, (&said, rect));
    }
}

/// How wide the words of a hint are at the most, in em: some forty letters of the interface's font.
const HINT: f32 = 24.0;

/// How wide the words of a hint in this style are at the most, where there is room for `most`.
pub(crate) fn hint_width(style: &Style, most: f32) -> f32 {
    (style.size * HINT).min(most)
}

/// Shows a control's name as its hint, by its place, where it shows a mark in place of that.
fn hint<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (name, rect): (&str, Rect),
) {
    let size = theme.size.s;
    let style = Style {
        size,
        line: (size * theme.leading.ui).round(),
        ..theme.words(theme.bg.base)
    };
    // What is said about a control may be long: it breaks where a line is easy to read, or a small window ends.
    let most = (ui.window().width() - 2.0 * theme.space.xs2).max(1.0);
    let width = hint_width(&style, most);
    let mut job = Job::new(name, style);
    job.width = width;
    let hint = Hint {
        words: ui.backend.lay(job),
        ground: theme.ink,
        pad: (theme.space.xs2, theme.space.xs3),
        gap: theme.space.xs3,
        waits: true,
    };
    ui.hint(id, rect, hint);
}

/// How wide and high a wide button is that has a glyph alone, such as an arrow.
pub fn mark_button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
) -> (f32, f32) {
    let (_, high) = glyph_button_size(ui, theme, None);
    let thin = theme.width.thin;
    ((theme.size.m + 2.0 * (theme.space.s + thin)).ceil(), high)
}

/// Shows a control of the page as a wide button with a glyph alone, in a place of [`mark_button_size`]. Its name is its
/// hint, as a [`glyph_button`]'s is.
pub fn mark_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (icon, rect): (&[Segment], Rect),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    ui.place(id, rect);
    let is_under = ui.pointer_on(id).is_some();
    let (fill, edge, ink) = plain(theme, control.refused.is_none(), is_under);
    ui.backend.fill(rect, theme.radius.s, fill);
    ui.backend
        .edge(rect, theme.radius.s, theme.width.thin, edge);
    let size = theme.size.m;
    let at = rect.center().moved(-size / 2.0, -size / 2.0);
    glyph(
        ui.backend,
        icon,
        Point::new(at.x.round(), at.y.round()),
        size,
        ink,
    );
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
    if is_under || ui.is_marked(id) {
        hint(ui, theme, id, (&control.name, rect));
    }
}

/// The outline around what has the keyboard, just outside it.
pub fn ring<I>(ui: &mut Ui<'_, I>, theme: &Theme, rect: Rect) {
    let reach = theme.focus_reach - theme.width.thick / 2.0;
    let around = rect.inset(-reach, -reach);
    let corner = theme.radius.s + reach;
    ui.backend
        .edge(around, corner, theme.width.thick, theme.primary.ink);
}
