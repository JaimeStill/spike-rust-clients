//! What of a page a layout is held to.

use native_design::layout::{Measure, Part, Places};
use native_view::Ui;
use std::fmt::Debug;
use std::hash::Hash;

/// What the page declared in a region, by its ids and in its order: what a layout of that region has to give a place. Only the
/// page makes one, so none can be written by hand and forget what a state has now.
#[derive(Clone, Debug)]
pub struct Contents<I>(Vec<I>);

impl<I: Clone + PartialEq + Hash + Debug> Contents<I> {
    /// What this region has in this frame, but for what is in lists. Nothing where the page has no such region.
    pub fn of(ui: &Ui<'_, I>, region: &I) -> Self {
        Self(ui.inside(region).map(|(id, _)| id.clone()).collect())
    }

    /// Those of them that `is_here`, where one region is laid out by several layouts. Whatever none of those takes is held to
    /// none.
    #[must_use]
    pub fn only(mut self, is_here: impl Fn(&I) -> bool) -> Self {
        self.0.retain(is_here);
        self
    }

    /// Their ids, in the page's order.
    pub fn ids(&self) -> &[I] {
        &self.0
    }

    /// Finds the place of each part, where all of it is this wide: [`Part::lay`], held to these.
    ///
    /// # Panics
    ///
    /// In a debug build, where one of these has no place that shows, or stands in another order, and naming it. A release
    /// gives it a place beneath the others, which is blank for a text, and keeps the [fault](Places::faults).
    #[expect(
        clippy::disallowed_methods,
        reason = "this is what all others are to call instead"
    )]
    pub fn lay(&self, parts: Part<I>, with: &mut impl Measure<I>, width: f32) -> Places<I> {
        parts.lay(&self.0, with, width)
    }
}
