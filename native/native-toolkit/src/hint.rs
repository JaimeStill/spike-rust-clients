//! The hint of a control, shown over everything while a person rests on it, as the web's `interestfor` shows a
//! `popover="hint"`.
//!
//! A component says in each frame which hint its control has, and that is all it does: the frame's end picks the one to
//! show and paints it, so that none is forgotten, shows beneath something, or outlives its control.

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

/// The control that a person rests on.
#[derive(Debug)]
pub(crate) struct Rested<I> {
    id: I,
    /// When they came to it.
    since: f64,
    /// The last frame that had it, so that one that comes back begins anew.
    frame: u64,
}

impl<I: Clone + PartialEq + Hash> Ui<'_, I> {
    /// Gives a control that stands here a hint. It shows over everything while the pointer, or else the keyboard, is on
    /// the control: at once, or after half a second where it [waits](Hint::waits). An accessibility tool isn't told: the control has its name.
    pub fn hint(&mut self, id: &I, around: Rect, hint: Hint) {
        self.toolkit.hints.push((id.clone(), around, hint));
    }

    /// Shows the hint that is due of those that the frame's controls have, over all that was shown.
    pub(crate) fn show_hint(&mut self) {
        let hints = std::mem::take(&mut self.toolkit.hints);
        let pointed = hints.iter().find(|(id, ..)| self.pointer_on(id).is_some());
        let found = pointed.or_else(|| hints.iter().find(|(id, ..)| self.is_marked(id)));
        let Some((id, around, hint)) = found else {
            return;
        };
        let (now, frame) = (self.time(), self.toolkit.frame);
        let rested = self.toolkit.rested.take();
        let rested = rested.filter(|it| it.id == *id && it.frame + 1 >= frame);
        let since = rested.map_or(now, |it| it.since);
        self.toolkit.rested = Some(Rested {
            id: id.clone(),
            since,
            frame,
        });
        let left = DELAY - (now - since);
        if hint.waits && left > 0.0 {
            self.backend.wake_after(Duration::from_secs_f64(left));
            return;
        }
        let (across, down) = hint.pad;
        let words = &hint.words;
        let (wide, high) = (words.width + 2.0 * across, words.height + 2.0 * down);
        let window = self.window();
        let most = (window.right - wide).max(window.left);
        let x = (around.center().x - wide / 2.0).clamp(window.left, most);
        // Below the control, or above it where the window's foot would cut it. Where neither has room, its start shows
        // whatever it covers: a link's address starts with its host.
        let below = around.bottom + hint.gap;
        let y = if below + high > window.bottom {
            (around.top - hint.gap - high).max(window.top)
        } else {
            below
        };
        let at = Point::new(x.round(), y.round());
        self.backend
            .fill(Rect::sized(at, wide, high), 0.0, hint.ground);
        self.backend.text(at.moved(across, down), words, None);
    }
}
