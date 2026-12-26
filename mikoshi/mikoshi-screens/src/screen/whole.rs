//! When a session scrolls as one: while calls wait for a person, in a window too low for them beside all that has its place
//! around the conversation. Then the path and the tabs alone stay, and the rest scrolls as an item does with its text, so a call
//! is read whole, and what is chosen on it comes after it.
//!
//! The session turns so as calls come and back as the last is decided, or as the window is made lower or higher. What a
//! person reads stays where it is through that, and nothing of it happens under a press: calls that come while a button or
//! a finger is down, or as long after as a second press of a double click can come, show once that is over.

use super::Screen;
use crate::Feed;
use native_surface::{Event, Input};
use native_view::AGAIN;
use std::time::Duration;

/// In a window lower than this, in em, calls don't fit beside the rest. What stands around the conversation takes up to 24
/// where its rows wrap, as at 390 with the largest text, and a short call with what is chosen on it takes 10.
const LOW: f32 = 34.0;

/// Whether a person presses, anywhere in the window.
#[derive(Default)]
pub(super) struct Pressing {
    is_down: bool,
    /// When they last did, and what time it is, in seconds.
    last: Option<f64>,
    now: f64,
}

impl Pressing {
    pub(super) fn note(&mut self, input: &Input) {
        let is_press = |it: &Event| matches!(it, Event::Down { .. } | Event::Up(_) | Event::Lost);
        self.now = input.time;
        self.is_down = input.held;
        if self.is_down || input.events.iter().any(is_press) {
            self.last = Some(input.time);
        }
    }

    /// How long what they press still stays as it is: `None` where nothing waits for it, and nothing until they let go.
    fn left(&self) -> Option<Option<Duration>> {
        if self.is_down {
            return Some(None);
        }
        let left = self.last? + AGAIN - self.now;
        // A little more than that, so that the time is past then.
        (left >= 0.0).then(|| Some(Duration::from_secs_f64(left + 0.001)))
    }
}

/// How the session of a place shows.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Turned {
    /// Whether it was read, so that it is known how it stands.
    is_known: bool,
    has_calls: bool,
    is_whole: bool,
}

impl<F: Feed> Screen<F> {
    /// How the session is to show, with the calls that wait now and in the window that there is.
    fn wanted_turn(&self) -> Turned {
        let state = self.feed.state();
        let chat = state.shown_chat().filter(|_| self.has_conversation());
        let has_calls = self.has_waiting();
        Turned {
            is_known: chat.is_some_and(|chat| chat.thread().shown().is_some()),
            has_calls,
            is_whole: has_calls && self.high < self.theme.em(LOW),
        }
    }

    /// Takes in how the session is to show, once nothing that a person presses would move by it.
    pub(super) fn turn(&mut self) {
        let wanted = self.wanted_turn();
        let turned = &mut self.here.turned;
        if !wanted.is_known {
            return;
        }
        if turned.is_known && self.pressing.left().is_some() {
            // What has gone is gone.
            turned.has_calls &= wanted.has_calls;
            return;
        }
        if turned.is_whole != wanted.is_whole {
            self.here.transcript.outstay();
        }
        *turned = wanted;
    }

    /// After how long another frame has to come, in which it turns: `None` where it stands as it is to. One comes by itself as
    /// they let go.
    pub(super) fn turns_in(&self) -> Option<Duration> {
        let wanted = self.wanted_turn();
        if !wanted.is_known || self.here.turned == wanted {
            return None;
        }
        self.pressing.left().unwrap_or(Some(Duration::ZERO))
    }

    /// Whether the calls that wait show.
    pub(super) fn shows_calls(&self) -> bool {
        self.here.turned.has_calls
    }

    /// Whether the session scrolls as one.
    pub(super) fn is_whole(&self) -> bool {
        self.here.turned.is_whole
    }
}
