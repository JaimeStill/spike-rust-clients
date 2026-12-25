//! A button that destroys something.
//!
//! It is the design's `danger` role, and a glyph before its name marks it too, so that it isn't told apart by colour
//! alone (WCAG 1.4.1).

use crate::{Theme, glyph, ring};
use native_surface::{Job, Laid, Point, Rect, Segment};
use native_view::Ui;
use std::hash::Hash;
use std::rc::Rc;

/// The button's name, broken onto lines to fit beside its glyph, and how wide and high both are with what is around them.
fn lay<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    most: f32,
) -> (Rc<Laid>, (f32, f32)) {
    let name = ui.control(id).map_or(String::new(), |control| control.name);
    let around = 2.0 * theme.space.xs + theme.size.m + theme.space.xs3;
    let mut job = Job::new(&name, theme.words(theme.ink));
    // A little over, so that a name laid out at its own width isn't broken by rounding.
    job.width = (most - around + 0.5).max(1.0);
    let words = ui.backend.lay(job);
    let size = (
        (words.width + around).ceil(),
        (words.height + 2.0 * theme.space.xs3).ceil(),
    );
    (words, size)
}

/// How wide and high a control is as [`danger_button`] shows it, at most `most` wide.
pub fn danger_button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    most: f32,
) -> (f32, f32) {
    lay(ui, theme, id, most).1
}

/// Shows a control of the page as a button that destroys, with `icon` before its name, in a place of
/// [`danger_button_size`].
pub fn danger_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    icon: &[Segment],
    id: &I,
    rect: Rect,
) {
    let words = lay(ui, theme, id, rect.width()).0;
    ui.place(id, rect);
    let is_usable = ui.control(id).is_some_and(|it| it.refused.is_none());
    let (fill, edge, ink) = if is_usable {
        (theme.danger.solid, theme.danger.solid, theme.danger.on)
    } else {
        (theme.bg.base, theme.outline, theme.faint)
    };
    let (round, thin) = (theme.radius.s, theme.width.thin);
    ui.backend.fill(rect, round, fill);
    ui.backend.edge(rect, round, thin, edge);
    let (middle, size) = (rect.center().y, theme.size.m);
    let left = (rect.left + theme.space.xs).round();
    glyph(
        ui.backend,
        icon,
        Point::new(left, (middle - size / 2.0).round()),
        size,
        ink,
    );
    let at = Point::new(left + size + theme.space.xs3, middle - words.height / 2.0);
    ui.backend.text(at, &words, Some(ink));
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
}
