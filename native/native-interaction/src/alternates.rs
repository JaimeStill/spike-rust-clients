//! The controls that take each other's place by themselves, and since when the one that shows has it.

use crate::Used;
use std::hash::Hash;

/// How long after a frame showed that one took another's place a press on it is for nothing, in seconds (Jaime, 2026-12-25).
/// Chrome keeps the buttons of a bubble from a press for a while after it shows, against the same mistake.
const SETTLES: f64 = 0.12;

/// Which of a page's [alternates](native_interface::Page::alternates) show.
///
/// It owns which did last, and when that changed. It derives nothing, and is told of each page as that is shown.
pub(crate) struct Alternates<I> {
    there: Vec<I>,
    since: Option<f64>,
}

impl<I> Default for Alternates<I> {
    fn default() -> Self {
        Self {
            there: Vec::new(),
            since: None,
        }
    }
}

impl<I: Clone + PartialEq + Hash> Alternates<I> {
    /// Takes in the page that is shown now. While none of them is there the last keeps its place: what comes after that takes
    /// it all the same.
    pub(crate) fn follow<C: Clone>(&mut self, page: &Used<'_, I, C>, now: f64) {
        let mut there = page.alternates.clone();
        there.retain(|id| page.find(id).is_some());
        if there.is_empty() || there == self.there {
            return;
        }
        let before = std::mem::replace(&mut self.there, there);
        self.since = (!before.is_empty()).then_some(now);
    }

    /// Whether a press on this control now is for nothing.
    pub(crate) fn holds(&self, id: &I, now: f64) -> bool {
        self.there.contains(id) && self.since.is_some_and(|since| now - since < SETTLES)
    }
}
