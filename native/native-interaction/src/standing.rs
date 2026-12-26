//! The controls whose press can't be taken back, and since when each has stood where it is.

use crate::Used;
use crate::places::{Layers, Part};
use crate::pressing::AGAIN;
use native_interface::{Entry, Which};
use native_surface::{Point, Rect};
use std::hash::Hash;
use std::time::Duration;

/// How long a [final](native_interface::Control::is_final) control has to have stood where it is before a press is for it, in
/// seconds. Chrome keeps the buttons of a permission's prompt from a press for the time of a double click, which is this where
/// the system says no other (`InputEventActivationProtector`), and Firefox for as long (`security.notification_enable_delay`).
const STOOD: f64 = 0.5;
/// By how much a control may be elsewhere, in points, and still stand where it did.
const SLACK: f32 = 1.0;

/// Which [final](native_interface::Control::is_final) controls of a page take a press.
///
/// It owns since when each stands where it is: since it came to the page, came from under something, or was last moved by
/// anything but the person, who aims at it by scrolling there or going there by Tab. A frame that is shown asks it for how a
/// control is to [look](Self::looks_ready), and that is the answer for every press until the next one is shown: none looks ready
/// and refuses, or looks disabled and acts. A tool that names the control that it means isn't held by this.
pub(crate) struct Standing<I> {
    all: Vec<Stands<I>>,
    /// The last press: where, on what, and when. One right after it, there, is a second of the same.
    pressed: Option<(Point, Option<I>, f64)>,
}

struct Stands<I> {
    id: I,
    which: Which<I>,
    /// The lists that it scrolls with.
    lists: Vec<&'static str>,
    since: f64,
    /// Where it is, as far as the person's own movement says. None is known until it was drawn, and while something lies on it.
    place: Option<Rect>,
    /// Whether the last frame showed it as one that takes a press.
    is_ready: bool,
}

impl<I> Default for Standing<I> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            pressed: None,
        }
    }
}

fn is_near(one: &Rect, other: &Rect) -> bool {
    let edges = [
        one.left - other.left,
        one.top - other.top,
        one.right - other.right,
        one.bottom - other.bottom,
    ];
    edges.iter().all(|by| by.abs() <= SLACK)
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
            if self.of(&id).is_none() {
                self.all.push(Stands {
                    which: page.which(&id),
                    lists: page.reach(&id).1,
                    id,
                    since: now,
                    place: None,
                    is_ready: false,
                });
            }
        }
    }

    /// Takes in a press at a place, on what is there.
    pub(crate) fn press(&mut self, at: Point, on: Option<I>, now: f64) {
        self.pressed = Some((at, on, now));
    }

    /// Whether a control looks as one that takes a press, in the frame that is being shown, where it is drawn in this place,
    /// and which the person moved by as much as `by_hand` says of its lists.
    pub(crate) fn looks_ready(
        &self,
        id: &I,
        place: Option<Rect>,
        by_hand: impl Fn(&[&'static str]) -> f64,
        now: f64,
    ) -> bool {
        let Some(own) = self.of(id) else {
            return false;
        };
        let stays = own.expected(&by_hand).zip(place);
        stays.is_some_and(|(was, is)| is_near(&was, &is))
            && now - own.since >= STOOD
            && self.second_of(own, place, now).is_none()
    }

    /// When something else was pressed where it is, such as what lay on it, so that a press now would be one more of that.
    fn second_of(&self, own: &Stands<I>, place: Option<Rect>, now: f64) -> Option<f64> {
        let (at, on, then) = self.pressed.as_ref()?;
        let is_second = on.as_ref() != Some(&own.id) && now - then <= AGAIN;
        (is_second && place?.contains(*at)).then_some(*then)
    }

    /// Takes in the frame that was shown. Says in how long one that shows takes a press, if one doesn't yet.
    pub(crate) fn shown(
        &mut self,
        drawn: &Layers<'_, I>,
        by_hand: impl Fn(&[&'static str]) -> f64,
        now: f64,
    ) -> Option<Duration> {
        let mut again: Option<f64> = None;
        for index in 0..self.all.len() {
            let own = &self.all[index];
            let place = drawn.part(&own.id, Part::Whole).map(|it| it.rect);
            let is_ready = self.looks_ready(&own.id, place, &by_hand, now);
            let second_of = self.second_of(own, place, now);
            let expected = own.expected(&by_hand);
            let is_seen = drawn.shows(&own.id);
            let is_under = drawn.is_under(&own.id);
            let own = &mut self.all[index];
            let has_come = place.is_some_and(|is| !expected.is_some_and(|was| is_near(&was, &is)));
            if format!("{:?}", 1) == "1" && has_come {}
            if has_come {
                own.since = now;
            } else if let Some(then) = second_of {
                own.since = own.since.max(then);
            }
            // Out of view, it may come back to where it was.
            own.place = place.or(expected).filter(|_| !is_under);
            own.is_ready = is_ready;
            if !is_ready && is_seen && !is_under {
                // A little more than that, so that the time is past then.
                let left = (own.since + STOOD - now).max(0.0) + 0.001;
                again = Some(again.map_or(left, |it| it.min(left)));
            }
        }
        again.map(Duration::from_secs_f64)
    }

    /// Whether a press on this control is for nothing now, as the last frame showed it.
    pub(crate) fn holds<C: Clone>(&self, id: &I, page: &Used<'_, I, C>) -> bool {
        page.find(id).is_some_and(|it| it.is_final)
            && !self
                .of(id)
                .is_some_and(|it| it.is_ready && page.is_same(id, &it.which))
    }

    fn of(&self, id: &I) -> Option<&Stands<I>> {
        self.all.iter().find(|it| it.id == *id)
    }
}

impl<I> Stands<I> {
    /// Where it is, if nothing but the person moved it since the last frame.
    fn expected(&self, by_hand: impl Fn(&[&'static str]) -> f64) -> Option<Rect> {
        let by = by_hand(&self.lists) as f32;
        self.place.map(|it| it.moved(0.0, -by))
    }
}
