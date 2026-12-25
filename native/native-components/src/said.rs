//! A text of the page's in a layout.

use native_design::layout::Part;
use native_surface::{Job, Style};
use native_view::Ui;
use std::hash::Hash;

/// A text that the page has, as a part of a layout: its words are the page's, so a person sees what a tool is told. One that
/// the page lacks is a fault of the layout's, as a control is: whoever has a text only at times asks
/// [`Ui::inside`] which there are.
pub fn said<I: Clone + PartialEq + Hash>(ui: &Ui<'_, I>, id: &I, style: Style) -> Part<I> {
    // Without its words nothing knows how large it is, which the layout says.
    let part = ui
        .control(id)
        .map(|it| Part::words(Job::new(&it.name, style)));
    part.map_or_else(|| Part::named(id.clone()), |it| it.key(id.clone()))
}
