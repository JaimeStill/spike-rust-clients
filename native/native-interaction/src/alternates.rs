//! The controls that take each other's place, or their own as another, and since when the one that shows has it.

use crate::{Declared, Used};
use std::hash::Hash;

/// How long after a frame showed that one took another's place a press on it is for nothing, in seconds (Jaime, 2026-12-25).
/// Chrome keeps the buttons of a bubble from a press for a while after it shows, against the same mistake.
const SETTLES: f64 = 0.12;

/// Which of a page's [alternates](native_interface::Page::alternate) show, and which control that starts something and
/// [stops](native_interface::Control::is_stop) it has just come to do the other. Those a page names nowhere.
///
/// It owns which of each group did last, and when that changed. It derives nothing, and is told of each page as that is shown.
/// A group has no name: what is kept is of each control in one, and is gone once the page names that no more.
pub(crate) struct Alternates<I> {
    /// Those that are there, or were when any of their group was last, each with what a press on it means: one that comes to
    /// mean something else, as Pause that becomes Play when a sound ends, took its own place.
    there: Vec<(I, Option<u64>)>,
    /// Those whose group has just changed, or that did themselves, and when that was.
    since: Vec<(I, f64)>,
}

impl<I> Default for Alternates<I> {
    fn default() -> Self {
        Self {
            there: Vec::new(),
            since: Vec::new(),
        }
    }
}

impl<I: Clone + PartialEq + Hash> Alternates<I> {
    /// Takes in the page that is shown now. While none of a group is there the last keeps its place: what comes after that takes
    /// it all the same. One that comes beside another counts, for it may have moved that from where it was, as Stop does Send.
    ///
    /// `was_seen` says whether a control showed in the frame before, so that a page may name one that makes way for others only
    /// as it goes.
    pub(crate) fn follow<C: Clone>(
        &mut self,
        page: &Used<'_, I, C>,
        was_seen: impl Fn(&I) -> bool,
        now: f64,
    ) {
        let mut there: Vec<(I, Option<u64>)> = Vec::new();
        let mut since = std::mem::take(&mut self.since);
        since.retain(|(_, at)| now - at < SETTLES);
        for group in page.alternates() {
            let is_in = |(id, _): &&(I, Option<u64>)| group.contains(id);
            let mut before: Vec<_> = self.there.iter().filter(is_in).cloned().collect();
            let mut shown = Vec::new();
            for id in group {
                if let Some(control) = page.find(id) {
                    shown.push((id.clone(), control.meaning));
                } else if was_seen(id) && !before.iter().any(|(own, _)| own == id) {
                    before.push((id.clone(), None));
                }
            }
            let is_as_before =
                shown.len() == before.len() && shown.iter().all(|it| before.contains(it));
            if shown.is_empty() {
                shown = before;
            } else if !before.is_empty() && !is_as_before {
                since.extend(group.iter().map(|id| (id.clone(), now)));
            }
            shown.retain(|(id, _)| !there.iter().any(|(own, _)| own == id));
            there.extend(shown);
        }
        (self.there, self.since) = (there, since);
    }

    /// Takes in what the page declares, with what it did `before`: a control that is or was a stop, and that means something
    /// else than it did, took its own place. What isn't one, as a check box, is for a press at once. The rows of a list aren't
    /// among them, since a page makes only those that show: the first row that stops something has to be seen here too.
    pub(crate) fn turn(&mut self, before: &[Declared<I>], there: &[Declared<I>], now: f64) {
        // Nearly all of them stand where they did.
        let of = |all: &[Declared<I>], at: usize, id: &I| {
            let own = all.get(at).filter(|it| it.id == *id);
            let own = own.or_else(|| all.iter().find(|it| it.id == *id));
            own.and_then(|it| it.control.meaning)
        };
        let stops = |all: &[Declared<I>], others: &[Declared<I>]| {
            let stops = all.iter().enumerate().filter(|(_, it)| it.control.is_stop);
            let turned = stops.filter(|(at, it)| {
                let both = it.control.meaning.zip(of(others, *at, &it.id));
                both.is_some_and(|(own, other)| own != other)
            });
            turned
                .map(|(_, it)| (it.id.clone(), now))
                .collect::<Vec<_>>()
        };
        self.since.extend(stops(there, before));
        self.since.extend(stops(before, there));
    }

    /// Whether a press on this control now is for nothing.
    pub(crate) fn holds(&self, id: &I, now: f64) -> bool {
        let mut since = self.since.iter();
        since.any(|(own, since)| own == id && now - since < SETTLES)
    }
}
