//! The controls whose press can't be taken back, and since when each has stood where it is. What else is asked of a press is
//! at the top of the crate.

use crate::Used;
use crate::places::{Drawn, Layers, Part};
use crate::rooms::ByHand;
use native_interface::{Control, Entry, Kind, Text, Which};
use native_surface::DOUBLE_CLICK;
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
/// It owns since when each stands where it is: since it came to the page, came from under something, came into view by anything
/// but the person's own scrolling, as in a window that a desktop makes larger and by Tab, or was last moved by anything but them. What
/// was in view already as they go to it by Tab keeps its time. Whoever paints a control asks it how that is to [look](Self::looks_ready), and what they were told is the answer for every press until the next
/// frame is shown: none looks ready and refuses, or looks disabled and acts. A tool that names the control that it means isn't held by this.
pub(crate) struct Standing<I> {
    all: Vec<Stands<I>>,
    /// The last press: where, on what, and when. One right after it, there, is a second of the same.
    pressed: Option<(Point, Option<I>, f64)>,
    turned: Option<Turned<I>>,
}

/// The box that the person has just turned. A press on it means the opposite from then on, and yet it is the one that they saw
/// turn, so they may turn it back at once.
struct Turned<I> {
    id: I,
    /// Whether it is to be checked by that.
    to: bool,
    /// What it says that it is for. Saying anything else, it is one that they haven't read.
    says: (Text, Option<String>),
}

struct Stands<I> {
    id: I,
    which: Which<I>,
    /// The lists that it scrolls with.
    lists: Vec<&'static str>,
    since: f64,
    /// Where it is, as far as the person's own movement says. None is known until it was drawn, and while something lies on it.
    place: Option<Rect>,
    /// How much of its height showed in the last frame ([`height_in_view`]).
    showed: f32,
    /// Whether whoever painted it in the last frame was told that it takes a press.
    is_ready: bool,
}

impl<I> Default for Standing<I> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            pressed: None,
            turned: None,
        }
    }
}

/// Whether all who painted a control were `told` that it takes a press, and any was.
pub(crate) fn is_told_ready<I: PartialEq>(told: &[(I, bool)], id: &I) -> bool {
    let mut answers = told.iter().filter(|it| it.0 == *id).peekable();
    answers.peek().is_some() && answers.all(|it| it.1)
}

/// Whether a box is checked, or none where it is no box.
fn is_checked<C>(kind: &Kind<C>) -> Option<bool> {
    match kind {
        Kind::Check { checked, .. } => Some(*checked),
        _ => None,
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

/// How much of a control's height is in view.
fn height_in_view<I>(drawn: &Drawn<I>) -> f32 {
    if drawn.is_seen() {
        drawn.shown.height()
    } else {
        0.0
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
        // Turned by anything else, as by the program that takes it back, it is another.
        if let Some(Turned { id, to, says }) = self.turned.take() {
            let is_so = page
                .find(&id)
                .is_some_and(|it| is_checked(&it.kind) == Some(to) && (it.name, it.about) == says);
            let own = self.all.iter_mut().find(|it| it.id == id);
            if let Some(own) = own.filter(|it| is_so && page.has_regions_of(&it.which)) {
                own.which = page.which(&id);
            }
        }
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
                    showed: 0.0,
                    is_ready: false,
                });
            }
        }
    }

    /// Takes in that the person used this control, as a box that they turn.
    pub(crate) fn used<C>(&mut self, id: &I, control: Control<C>) {
        self.turned = is_checked(&control.kind).map(|it| Turned {
            id: id.clone(),
            to: !it,
            says: (control.name, control.about),
        });
    }

    /// Takes in a press at a place, on what is there.
    pub(crate) fn press(&mut self, at: Point, on: Option<I>, now: f64) {
        self.pressed = Some((at, on, now));
    }

    /// Whether a control looks as one that takes a press, in the frame that is being shown, where it is drawn like this, and
    /// which the person moved by as much as `by_hand` says of its lists.
    pub(crate) fn looks_ready(
        &self,
        id: &I,
        drawn: Option<&Drawn<I>>,
        by_hand: impl Fn(&[&'static str]) -> ByHand,
        now: f64,
    ) -> bool {
        let Some(own) = self.of(id) else {
            return false;
        };
        let stays = own.expected(&by_hand).zip(drawn);
        stays.is_some_and(|(was, is)| is_near(&was, &is.rect) && !own.is_revealed(is, &by_hand))
            && now - own.since >= STOOD
            && self.second_of(own, drawn, now).is_none()
    }

    /// When something else was pressed where it shows, such as what lay on it, so that a press now would be one more of that.
    fn second_of(&self, own: &Stands<I>, drawn: Option<&Drawn<I>>, now: f64) -> Option<f64> {
        let (at, on, then) = self.pressed.as_ref()?;
        let is_second = on.as_ref() != Some(&own.id) && now - then <= DOUBLE_CLICK;
        (is_second && drawn?.shown.contains(*at)).then_some(*then)
    }

    /// Takes in the frame that was shown, and what was `told` as it was painted. Says in how long one that shows takes a press,
    /// if one doesn't yet.
    pub(crate) fn shown(
        &mut self,
        drawn: &Layers<'_, I>,
        (told, by_hand): (&[(I, bool)], impl Fn(&[&'static str]) -> ByHand),
        now: f64,
    ) -> Option<Duration> {
        let mut again: Option<f64> = None;
        for index in 0..self.all.len() {
            let own = &self.all[index];
            let part = drawn.part(&own.id, Part::Whole);
            let is_ready = is_told_ready(told, &own.id);
            let second_of = self.second_of(own, part, now);
            let place = part.map(|it| it.rect);
            let expected = own.expected(&by_hand);
            let is_seen = drawn.shows(&own.id);
            let is_under = drawn.is_under(&own.id);
            let is_revealed = part.is_some_and(|it| own.is_revealed(it, &by_hand));
            let own = &mut self.all[index];
            let has_moved = place.is_some_and(|is| !expected.is_some_and(|was| is_near(&was, &is)));
            let has_come = has_moved || is_revealed;
            if has_come {
                own.since = now;
            } else if let Some(then) = second_of {
                own.since = own.since.max(then);
            }
            // Out of view, it may come back to where it was. While it stands, it is where it came to stand, so that what moves by
            // less than that in each frame has moved once it is as far from there.
            let stands = if has_come { place } else { expected };
            own.place = stands.or(place).or(expected).filter(|_| !is_under);
            own.showed = part.map_or(0.0, height_in_view);
            own.is_ready = is_ready;
            if !is_ready && is_seen && !is_under {
                // A little more than that, so that the time is past then.
                let left = (own.since + STOOD - now).max(0.0) + 0.001;
                again = Some(again.map_or(left, |it| it.min(left)));
            }
        }
        again.map(Duration::from_secs_f64)
    }

    /// Whether a press on this control is for nothing yet, as the last frame showed it. Whoever asks knows that it is still the one
    /// that was shown, by [`is_as_shown`](crate::Interaction::is_as_shown).
    pub(crate) fn holds<C: Clone>(&self, id: &I, page: &Used<'_, I, C>) -> bool {
        page.find(id).is_some_and(|it| it.is_final) && !self.of(id).is_some_and(|it| it.is_ready)
    }

    fn of(&self, id: &I) -> Option<&Stands<I>> {
        self.all.iter().find(|it| it.id == *id)
    }
}

impl<I> Stands<I> {
    /// Where it is, if nothing but the person moved it since the last frame.
    fn expected(&self, by_hand: impl Fn(&[&'static str]) -> ByHand) -> Option<Rect> {
        let by = by_hand(&self.lists).by as f32;
        self.place.map(|it| it.moved(0.0, -by))
    }

    /// Whether half of it shows where less did, and the person didn't watch it come: more of it came than their own scrolling
    /// brought, or that jumped.
    fn is_revealed(&self, drawn: &Drawn<I>, by_hand: impl Fn(&[&'static str]) -> ByHand) -> bool {
        let (shows, half) = (height_in_view(drawn), drawn.rect.height() / 2.0);
        let own = by_hand(&self.lists);
        let brought = match own.by.abs() as f32 {
            _ if own.jumped => 0.0,
            0.0 => 0.0,
            by => by + SLACK,
        };
        shows >= half && self.showed < half && shows - self.showed > brought
    }
}
