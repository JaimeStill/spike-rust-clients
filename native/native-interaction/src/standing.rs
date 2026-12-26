//! The controls whose press can't be taken back, and since when each has stood where it is.

use crate::Used;
use crate::places::{Drawn, Layers, Part};
use crate::rooms::Rooms;
use native_interface::{Entry, Which};
use native_surface::Rect;
use std::hash::Hash;

/// How long a [final](native_interface::Control::is_final) control has to have stood where it is before a press is for it, in
/// seconds. Chrome keeps the buttons of a permission's prompt from a press for the time of a double click, which is this where
/// the system says no other (`InputEventActivationProtector`), and Firefox for as long (`security.notification_enable_delay`).
const STOOD: f64 = 0.5;
/// By how much a control may be elsewhere, in points, and still stand where it did.
const SLACK: f32 = 1.0;

/// How long the [final](native_interface::Control::is_final) controls of a page have stood.
///
/// It owns when each came and when it was last moved by anything but the person's own scrolling, by which they aim at it. A
/// press by pointer or finger is for what has stood in its place for a while. One by a key is for what has the focus, wherever
/// that is, so there it counts only since when it is on the page. It is told of each page and each frame that is shown, and
/// asked before a press on one. A tool that names the control that it means isn't held by this.
pub(crate) struct Standing<I> {
    all: Vec<Stands<I>>,
}

struct Stands<I> {
    id: I,
    which: Which<I>,
    /// The lists that it scrolls with.
    lists: Vec<&'static str>,
    came: f64,
    moved: f64,
    /// Where its parts are, as far as the person's scrolling says.
    parts: Vec<(Part, Rect)>,
}

impl<I> Default for Standing<I> {
    fn default() -> Self {
        Self { all: Vec::new() }
    }
}

impl<I: Clone + PartialEq + Hash> Standing<I> {
    /// Takes in the page that is shown now. What a layer covers can't be pressed, so it comes as that closes.
    pub(crate) fn follow<C: Clone>(&mut self, page: &Used<'_, I, C>, now: f64) {
        let there = page.entries().filter_map(|(entry, cover)| match entry {
            Entry::Open(id, control) | Entry::One(id, control) => {
                (control.is_final && cover.is_none()).then(|| id.clone())
            }
            _ => None,
        });
        let there: Vec<I> = there.collect();
        self.all
            .retain(|it| there.contains(&it.id) && page.is_same(&it.id, &it.which));
        for id in there {
            if !self.all.iter().any(|it| it.id == id) {
                self.all.push(Stands {
                    which: page.which(&id),
                    lists: page.reach(&id).1,
                    id,
                    came: now,
                    moved: now,
                    parts: Vec::new(),
                });
            }
        }
    }

    /// Takes in where they are drawn in the frame that is shown, and by how much the person scrolled its lists.
    pub(crate) fn shown(&mut self, drawn: &Layers<'_, I>, rooms: &Rooms, now: f64) {
        for own in &mut self.all {
            let by = rooms.scrolled(&own.lists) as f32;
            for (_, place) in &mut own.parts {
                *place = place.moved(0.0, -by);
            }
            let parts: Vec<_> = drawn.of(&own.id).map(|it| (it.part, it.rect)).collect();
            let is_under = |it: &Drawn<I>| {
                let over = drawn.hit(it.shown.center());
                it.is_seen() && over.is_some_and(|over| over.id != own.id)
            };
            if drawn.of(&own.id).any(is_under) {
                // What is told over the page lies there, and it comes as that goes.
                own.parts.clear();
                continue;
            }
            if parts.is_empty() {
                // It is out of view, and may come back to where it was.
                continue;
            }
            let is_there = parts.len() == own.parts.len()
                && parts
                    .iter()
                    .zip(&own.parts)
                    .all(|((part, now), (of, then))| {
                        let edges = [
                            now.left - then.left,
                            now.top - then.top,
                            now.right - then.right,
                            now.bottom - then.bottom,
                        ];
                        part == of && edges.iter().all(|by| by.abs() <= SLACK)
                    });
            if !is_there {
                own.moved = now;
                own.parts = parts;
            }
        }
    }

    /// Whether a press on this control by a pointer or a finger is for nothing now.
    pub(crate) fn holds(&self, id: &I, now: f64) -> bool {
        self.of(id).is_some_and(|it| now - it.moved < STOOD)
    }

    /// Whether a key that presses it is.
    pub(crate) fn holds_key(&self, id: &I, now: f64) -> bool {
        self.of(id).is_some_and(|it| now - it.came < STOOD)
    }

    fn of(&self, id: &I) -> Option<&Stands<I>> {
        self.all.iter().find(|it| it.id == *id)
    }
}
