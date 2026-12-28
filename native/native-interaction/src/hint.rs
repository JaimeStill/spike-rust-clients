//! When the hint of a control shows, over everything, while a person rests on it, as the web's `interestfor` shows a
//! `popover="hint"`.
//!
//! A component says in each frame which hint its control has, and that is all it does: the one to show is
//! [decided](Hints::due) once all are there, so that none is forgotten, shows beneath something, or outlives its control.
//!
//! Escape hides it, as a browser's does, and does what it does with no hint there, such as closing a dialog. Pressing the
//! control hides it too, since whoever presses it knows what it is. Either way it stays hidden until the person asks again.
//! The pointer that has left the control and comes back asks, though the focus is there still. The focus asks by coming back
//! once both have left, wherever the press led meanwhile: a dialog that closes gives it back to the control by itself. It
//! counts where it is marked, as it does for showing a hint: a page opens with it on its first control, where nobody sees it.

use super::focus::Focus;
use super::pointer::Pointer;
use native_surface::Rect;
use std::hash::Hash;
use std::time::Duration;

/// How long the pointer or the keyboard rests on a control before a hint that waits shows, in seconds: a browser's own
/// `interest-delay`.
const DELAY: f64 = 0.5;

/// The hints of a window, of which one shows at most.
///
/// It owns which control a person rests on, since when, and whose hint they have hidden. It derives which hint is due from
/// the pointer and the focus, as each frame ends, and from the hints that the frame's components gave.
pub struct Hints<I> {
    rested: Option<Rested<I>>,
    /// The controls whose hints Escape or a press has hidden, until the person asks for them again.
    hushed: Vec<Hushed<I>>,
}

/// The control that a person rests on.
#[derive(Debug)]
struct Rested<I> {
    id: I,
    /// When they came to it.
    since: f64,
    /// The last frame that had it, so that one that comes back begins anew.
    frame: u64,
    /// Whether its hint shows.
    shows: bool,
}

/// A control whose hint is hidden, until the person has left it.
#[derive(Debug)]
struct Hushed<I> {
    id: I,
    /// Where it stood then, which the pointer has to leave: a dialog that opens over the control takes the pointer from it,
    /// and it hasn't gone anywhere.
    place: Rect,
    /// Whether the pointer has left it since, so that it asks for the hint as it comes back. The focus is there still.
    has_left: bool,
}

impl<I> Default for Hints<I> {
    fn default() -> Self {
        Self {
            rested: None,
            hushed: Vec::new(),
        }
    }
}

impl<I: PartialEq> Hints<I> {
    /// The control whose hint shows, or showed in the frame before this one, which is to be [hushed](Self::hush).
    pub fn take_shown(&mut self, frame: u64) -> Option<I> {
        let last = frame.saturating_sub(1);
        let shown = self.rested.take_if(|it| it.shows && it.frame >= last);
        shown.map(|it| it.id)
    }

    /// The control whose hint a frame showed.
    #[cfg(feature = "contract")]
    pub fn shown_in(&self, frame: u64) -> Option<&I> {
        let rested = self.rested.as_ref();
        let shown = rested.filter(|it| it.shows && it.frame == frame);
        shown.map(|it| &it.id)
    }

    /// Hides the hint of a control that stands here, whether it shows yet or not, until the person has left that.
    pub fn hush(&mut self, id: I, place: Rect) {
        self.hushed.retain(|it| it.id != id);
        let has_left = false;
        self.hushed.push(Hushed {
            id,
            place,
            has_left,
        });
    }
}

impl<I: Clone + PartialEq + Hash> Hints<I> {
    /// Takes in where the person is as a frame is about to be shown with no list open: a control that they have left has
    /// its hint again, and one that the pointer alone has left has it for the pointer.
    pub fn follow(&mut self, pointer: &Pointer<I>, focus: &Focus<I>) {
        self.hushed.retain_mut(|it| {
            let is_in = pointer.at().is_some_and(|at| it.place.contains(at));
            let is_there = is_in || pointer.on(&it.id).is_some();
            it.has_left |= !is_there;
            is_there || focus.marks(&it.id)
        });
    }

    /// The hint that is due of these, each given with whether it waits, at a time in a frame.
    pub fn due<'g>(
        &self,
        given: impl Iterator<Item = (&'g I, bool)> + Clone,
        pointer: &Pointer<I>,
        focus: &Focus<I>,
        (now, frame): (f64, u64),
    ) -> Option<Due<I>>
    where
        I: 'g,
    {
        let mut all = given.enumerate();
        let pointed = all.clone().find(|(_, (id, _))| pointer.on(id).is_some());
        let found = pointed.or_else(|| all.find(|(_, (id, _))| focus.marks(id)));
        let (place, (id, waits)) = found?;
        let is_asked = |it: &Hushed<I>| it.has_left && pointer.on(id).is_some();
        if self.hushed.iter().any(|it| it.id == *id && !is_asked(it)) {
            return None;
        }
        let rested = self.rested.as_ref();
        let rested = rested.filter(|it| it.id == *id && it.frame + 1 >= frame);
        let since = rested.map_or(now, |it| it.since);
        let left = Some(DELAY - (now - since)).filter(|left| waits && *left > 0.0);
        let rested = Rested {
            id: id.clone(),
            since,
            frame,
            shows: left.is_none(),
        };
        Some(Due {
            place,
            left,
            rested,
        })
    }

    /// Takes in the one that was due in the frame that was shown. Says how long it takes until it shows, where it waits.
    pub fn shown(&mut self, due: Due<I>) -> Option<Duration> {
        self.rested = Some(due.rested);
        due.left.map(Duration::from_secs_f64)
    }
}

/// The hint of the control that a person rests on.
pub struct Due<I> {
    /// Its place among those that were given.
    place: usize,
    /// How many seconds it still waits, if it does.
    left: Option<f64>,
    rested: Rested<I>,
}

impl<I> Due<I> {
    /// Its place among those that were given, if it shows now.
    pub fn place(&self) -> Option<usize> {
        self.left.is_none().then_some(self.place)
    }
}
