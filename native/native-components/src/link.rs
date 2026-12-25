//! A link in running text: its words underlined, as the web's anchor is, and as wide as they are.

use crate::{Theme, ring};
use native_surface::{Job, Laid, Rect, Style};
use native_view::Ui;
use std::hash::Hash;
use std::rc::Rc;

/// The words of a link, broken to fit this width.
fn words<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> Rc<Laid> {
    let name = ui.control(id).map(|it| it.name).unwrap_or_default();
    let style = Style {
        underline: true,
        ..theme.reading(theme.primary.ink)
    };
    let mut job = Job::new(name, style);
    job.width = width.max(1.0);
    ui.backend.lay(job)
}

/// How wide and high a link is, where there is room for one this wide.
pub fn link_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    width: f32,
) -> (f32, f32) {
    let words = words(ui, theme, id, width);
    (words.width.ceil(), words.height)
}

/// Shows a link where its [`link_size`] was placed.
pub fn link<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, id: &I, place: Rect) {
    ui.place(id, place);
    let words = words(ui, theme, id, place.width());
    ui.backend.text(place.corner(), &words, None);
    if ui.is_marked(id) {
        ring(ui, theme, place);
    }
}
