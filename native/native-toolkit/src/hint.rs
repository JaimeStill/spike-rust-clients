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
/// the pointer and the focus, as each frame ends, and from the hints that the frame's components gave.
pub(crate) struct Hints<I> {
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

    /// Hides the hint of a control that stands here, whether it shows yet or not, until the person has left that.
    pub fn hush(&mut self, id: I, place: Rect) {
        self.hushed.retain(|it| it.id != id);
        self.hushed.push(Hushed { id, place });
    }
}

impl<I: Clone + PartialEq + Hash> Hints<I> {
    /// Shows the hint that is due of those that the frame's controls have, each given with where its control stands, over all
    /// that was shown.
    pub fn show(&mut self, given: &[(I, Rect, Hint)], ui: &mut Ui<'_, I>) {
        self.hushed.retain(|it| {
            let is_there = ui.pointer().is_some_and(|at| it.place.contains(at));
            is_there || ui.pointer_on(&it.id).is_some() || ui.is_marked(&it.id)
        });
        let Some((id, around, hint)) = self.due(given, ui) else {
            return;
        };
        let (across, down) = hint.pad;
        let words = &hint.words;
        let (wide, high) = (words.width + 2.0 * across, words.height + 2.0 * down);
        let at = stand(ui, id, *around, hint.gap, (wide, high));
        ui.backend
            .fill(Rect::sized(at, wide, high), 0.0, hint.ground);
        ui.backend.text(at.moved(across, down), words, None);
    }

    /// The hint that shows now. One that waits asks for the frame that it is due in.
    fn due<'g>(
        &mut self,
        given: &'g [(I, Rect, Hint)],
        ui: &mut Ui<'_, I>,
    ) -> Option<&'g (I, Rect, Hint)> {
        let pointed = given.iter().find(|(id, ..)| ui.pointer_on(id).is_some());
        let found = pointed.or_else(|| given.iter().find(|(id, ..)| ui.is_marked(id)))?;
        let (id, _, hint) = found;
        if self.hushed.iter().any(|it| it.id == *id) {
            return None;
        }
        let (now, frame) = (ui.time(), ui.frame());
        let rested = self.rested.take();
        let rested = rested.filter(|it| it.id == *id && it.frame + 1 >= frame);
        let since = rested.map_or(now, |it| it.since);
        let left = DELAY - (now - since);
        let is_early = hint.waits && left > 0.0;
        self.rested = Some(Rested {
            id: id.clone(),
            since,
            frame,
            shows: !is_early,
        });
        if is_early {
            ui.backend.wake_after(Duration::from_secs_f64(left));
            return None;
        }
        Some(found)
    }
}

/// Where a hint stands: below its control, above it, or at its right or left, the first place that the window has the
/// height for and that covers no other control. Where each covers one, the one that covers least. Where the window
/// holds none, its start shows whatever it covers: a link's address starts with its host.
fn stand<I: Clone + PartialEq + Hash>(
    ui: &Ui<'_, I>,
    id: &I,
    around: Rect,
    gap: f32,
    (wide, high): (f32, f32),
) -> Point {
    let window = ui.window();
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
        let covers = ui.covers(id, place);
        let is_held = place.top >= window.top && place.bottom <= window.bottom;
        if is_held && best.is_none_or(|(least, _)| covers < least) {
            best = Some((covers, at));
        }
    }
    let otherwise = Point::new(middle, above.max(window.top).round());
    best.map_or(otherwise, |(_, at)| at)
}
