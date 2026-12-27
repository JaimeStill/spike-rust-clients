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
    /// Those whose group has just changed, and when that was.
    since: Vec<(I, f64)>,
    turned: Vec<Turned<I>>,
}

/// A control that is or was a stop, and has come to mean something else.
struct Turned<I> {
    id: I,
    /// When it first did, since it last stood still or took a press.
    since: f64,
    last: f64,
}

impl<I> Default for Alternates<I> {
    fn default() -> Self {
        Self {
            there: Vec::new(),
            since: Vec::new(),
            turned: Vec::new(),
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
    /// else than it did, took its own place, whoever had it do so. What isn't one, as a check box, is for a press at once. The rows
    /// of a list aren't among them, since a page makes only those that show, and the contract refuses one that is a stop.
    ///
    /// One that turns again and again is held once and no more until a press on it gets through, or it has stood still as long: a
    /// stop never goes dead.
    pub(crate) fn turn(&mut self, before: &[Declared<I>], there: &[Declared<I>], now: f64) {
        self.turned.retain(|it| now - it.last < SETTLES);
        for (all, others) in [(there, before), (before, there)] {
            for (at, own) in all.iter().enumerate() {
                if !own.control.is_stop {
                    continue;
                }
                // Nearly all of them stand where they did.
                let other = others.get(at).filter(|it| it.id == own.id);
                let other = other.or_else(|| others.iter().find(|it| it.id == own.id));
                let other = other.and_then(|it| it.control.meaning);
                let both = own.control.meaning.zip(other);
                if !both.is_some_and(|(own, other)| own != other) {
                    continue;
                }
                match self.turned.iter_mut().find(|it| it.id == own.id) {
                    Some(it) => it.last = now,
                    None => self.turned.push(Turned {
                        id: own.id.clone(),
                        since: now,
                        last: now,
                    }),
                }
            }
        }
    }

    /// Takes a press on this control now, and says whether it is for nothing. One that isn't is the person's own turn: what comes
    /// of it is held anew.
    pub(crate) fn refuses(&mut self, id: &I, now: f64) -> bool {
        let mut since = self.since.iter();
        let has_turned = |it: &Turned<I>| it.id == *id && now - it.since < SETTLES;
        let is_held = since.any(|(own, since)| own == id && now - since < SETTLES)
            || self.turned.iter().any(has_turned);
        if !is_held {
            self.turned.retain(|it| it.id != *id);
        }
        is_held
    }
}
