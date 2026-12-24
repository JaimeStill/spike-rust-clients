//! The hint of a control, shown over everything while a person rests on it, as the web's `interestfor` shows a
//! `popover="hint"`.
//!
//! A component says in each frame which hint its control has, and that is all it does: the frame's end picks the one to
//! show and paints it, so that none is forgotten, shows beneath something, or outlives its control.
//!
//! Escape hides it, as a browser's does, and does what it does with no hint there, such as closing a dialog. Pressing the
//! control hides it too, since whoever presses it knows what it is. Either way it stays hidden until both the pointer and
//! the focus have left the control, wherever the press led meanwhile, and one of them has come back. The focus counts where
//! it is marked, as it does for showing a hint: a page opens with it on its first control, where nobody sees it.

use crate::places::Part;
use crate::{Color, Laid, Point, Rect, Ui};
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

/// How long the pointer or the keyboard rests on a control before a hint that waits shows, in seconds: a browser's own
/// `interest-delay`.
const DELAY: f64 = 0.5;

/// What a hint says, and how it looks.
#[derive(Clone, Debug)]
pub struct Hint {
    /// Its words, laid out.
    pub words: Rc<Laid>,
    /// What it stands on.
    pub ground: Color,
    /// The space at each side of its words, and above and below them.
    pub pad: (f32, f32),
    /// How far it stands from its control.
    pub gap: f32,
    /// Whether it waits until a person has rested on its control for half a second, as a control's name does. What a
    /// person has to see before they use the control doesn't wait, such as where a link leads.
    pub waits: bool,
}

/// The hints of a window, of which one shows at most.
///
/// It owns which control a person rests on, since when, and whose hint they have hidden. It derives which hint is due from
/// the pointer and the focus, as each frame ends. It keeps the hints that the frame's components gave until then.
pub(crate) struct Hints<I> {
    /// Each with its control, and where that stands.
    given: Vec<(I, Rect, Hint)>,
    rested: Option<Rested<I>>,
    /// The controls whose hints Escape or a press has hidden, until the person leaves them.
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
}

impl<I> Default for Hints<I> {
    fn default() -> Self {
        Self {
            given: Vec::new(),
            rested: None,
            hushed: Vec::new(),
        }
    }
}

impl<I: PartialEq> Hints<I> {
    /// Takes in the hint of a control that stands here.
    pub fn give(&mut self, id: I, around: Rect, hint: Hint) {
        self.given.push((id, around, hint));
    }

    /// Forgets those that the frame's components gave: something else shows over everything.
    pub fn drop_given(&mut self) {
        self.given.clear();
    }

    /// The control whose hint shows, or showed in the frame before this one, which is to be [hushed](Self::hush).
    pub fn take_shown(&mut self, frame: u64) -> Option<I> {
        let last = frame.saturating_sub(1);
        let shown = self.rested.take_if(|it| it.shows && it.frame >= last);
        shown.map(|it| it.id)
    }

    /// Hides the hint of a control that stands here, whether it shows yet or not, until the person has left that.
    pub fn hush(&mut self, id: I, place: Rect) {
        self.hushed.retain(|it| it.id != id);
        self.hushed.push(Hushed { id, place });
    }
}

impl<I: Clone + PartialEq + Hash> Ui<'_, I> {
    /// Gives a control that stands here a hint. It shows over everything while the pointer, or else the keyboard, is on
    /// the control: at once, or after half a second where it [waits](Hint::waits). An accessibility tool isn't told: the control has its name.
    pub fn hint(&mut self, id: &I, around: Rect, hint: Hint) {
        self.toolkit.hints.give(id.clone(), around, hint);
    }

    /// Shows the hint that is due of those that the frame's controls have, over all that was shown.
    pub(crate) fn show_hint(&mut self) {
        let hints = std::mem::take(&mut self.toolkit.hints.given);
        let mut hushed = std::mem::take(&mut self.toolkit.hints.hushed);
        hushed.retain(|it| {
            let pointer = self.toolkit.pointer.at();
            let is_there = pointer.is_some_and(|at| it.place.contains(at));
            is_there || self.pointer_on(&it.id).is_some() || self.is_marked(&it.id)
        });
        self.toolkit.hints.hushed = hushed;
        let pointed = hints.iter().find(|(id, ..)| self.pointer_on(id).is_some());
        let found = pointed.or_else(|| hints.iter().find(|(id, ..)| self.is_marked(id)));
        let Some((id, around, hint)) = found else {
            return;
        };
        let (now, frame) = (self.time(), self.toolkit.frame);
        if self.toolkit.hints.hushed.iter().any(|it| it.id == *id) {
            return;
        }
        let rested = self.toolkit.hints.rested.take();
        let rested = rested.filter(|it| it.id == *id && it.frame + 1 >= frame);
        let since = rested.map_or(now, |it| it.since);
        let left = DELAY - (now - since);
        let is_early = hint.waits && left > 0.0;
        self.toolkit.hints.rested = Some(Rested {
            id: id.clone(),
            since,
            frame,
            shows: !is_early,
        });
        if is_early {
            self.backend.wake_after(Duration::from_secs_f64(left));
            return;
        }
        let (across, down) = hint.pad;
        let words = &hint.words;
        let (wide, high) = (words.width + 2.0 * across, words.height + 2.0 * down);
        let at = self.stand(id, *around, hint.gap, (wide, high));
        self.backend
            .fill(Rect::sized(at, wide, high), 0.0, hint.ground);
        self.backend.text(at.moved(across, down), words, None);
    }

    /// Where a hint stands: below its control, above it, or at its right or left, the first place that the window has the
    /// height for and that covers no other control. Where each covers one, the one that covers least. Where the window
    /// holds none, its start shows whatever it covers: a link's address starts with its host.
    fn stand(&self, id: &I, around: Rect, gap: f32, (wide, high): (f32, f32)) -> Point {
        let window = self.window();
        let most = (window.right - wide).max(window.left);
        let held = |x: f32| x.clamp(window.left, most).round();
        // Under its control's middle, or from one of its sides.
        let middle = held(around.center().x - wide / 2.0);
        let along = [middle, held(around.left), held(around.right - wide)];
        let down = around.center().y - high / 2.0;
        let above = around.top - gap - high;
        let below = along.map(|x| Point::new(x, around.bottom + gap));
        let over = along.map(|x| Point::new(x, above));
        // Beside it, only where that is in the window.
        let sides = [around.right + gap, around.left - gap - wide];
        let sides = sides
            .into_iter()
            .filter(|x| *x >= window.left && x + wide <= window.right);
        let sides = sides.map(|x| Point::new(x, down));
        let mut best: Option<(f32, Point)> = None;
        for at in below.into_iter().chain(over).chain(sides) {
            let at = Point::new(at.x.round(), at.y.round());
            let place = Rect::sized(at, wide, high);
            let covers = self.covers(id, place);
            let is_held = place.top >= window.top && place.bottom <= window.bottom;
            if is_held && best.is_none_or(|(least, _)| covers < least) {
                best = Some((covers, at));
            }
        }
        let otherwise = Point::new(middle, above.max(window.top).round());
        best.map_or(otherwise, |(_, at)| at)
    }

    /// How much of the page's other controls a place would cover. Those in lists don't count: a link in a text has a
    /// line of the text above it and below.
    fn covers(&self, id: &I, place: Rect) -> f32 {
        let others = self.toolkit.controls.iter();
        let others = others.filter(|(own, control, _)| own != id && control.takes_focus());
        let drawn = self.toolkit.places.all();
        let drawn = drawn.filter(|it| it.part == Part::Whole);
        drawn
            .filter(|it| others.clone().any(|(own, ..)| *own == it.id))
            .map(|it| it.shown.cut(&place))
            .map(|it| it.width().max(0.0) * it.height().max(0.0))
            .sum()
    }
}
