//! When a session scrolls as one: while calls wait for a person, in a window too low for them beside all that has its place
//! around the conversation. Then the path and the tabs alone stay, and the rest scrolls as an item does with its text, so a call
//! is read whole, and what is chosen on it comes after it.
//!
//! The session turns so as calls come and back as the last is decided, or as the window is made lower or higher. What a
//! person reads stays where it is through that, and nothing of it happens under a press: calls that come while a button or
//! a finger is down, or as long after as a second press of a double click can come, show once that is over. A
//! call in view that waits no more keeps its room after it too, and says so, until the person goes on.

use super::decisions::Asks;
use super::{Id, Screen};
use crate::Feed;
use mikoshi_state::focus::InView;
use std::time::Duration;

/// In a window lower than this, in em, calls don't fit beside the rest. What stands around the conversation takes up to 24
/// where its rows wrap, as at 390 with the largest text, and a short call with what is chosen on it takes 10.
const LOW: f32 = 34.0;

/// How the session of a place shows.
#[derive(Default)]
pub(super) struct Turned {
    /// Whether it was read, so that it is known how it stands.
    is_known: bool,
    is_whole: bool,
    /// The calls that show.
    pub(super) asks: Asks,
    /// What is said between them and the message to send, of what went wrong and of how the session stands: it takes room.
    failure: Option<String>,
    standing: String,
}

impl<F: Feed> Screen<F> {
    /// Whether the session that shows is read, and with it which calls wait.
    fn is_session_read(&self) -> bool {
        let state = self.feed.state();
        let chat = state.shown_chat().filter(|_| self.has_conversation());
        chat.is_some_and(|chat| chat.thread().shown().is_some())
    }

    /// Whether the window is too low for calls beside the rest.
    fn is_low(&self) -> bool {
        self.high < self.theme.em(LOW)
    }

    /// Takes in how the session is to show, once nothing that a person presses would move by it. Until then the calls stand
    /// that did, each by its number. One that has gone keeps its place, takes no press, and once that is over
    /// [says so](Screen::keeps_gone).
    ///
    /// Those of a session that is refused or gone go at once, under a press too, with all else of it: nobody may decide them
    /// here, nor know whether they wait.
    pub(super) fn turn(&mut self) {
        if !self.is_session_read() {
            let chat = self.feed.state().shown_chat();
            if chat.is_some_and(|chat| chat.thread().error().is_some()) {
                self.here.turned = Turned::default();
            }
            return;
        }
        self.note_answers();
        if self.here.turned.is_known && self.pressing.is_on() {
            // What a person chooses by that press is counted.
            if self.shows_all() {
                self.count();
                self.keep_controls();
            }
            return;
        }
        let asks = self.wanted_asks();
        let is_whole = asks.is_any() && self.is_low();
        if self.here.turned.is_whole != is_whole {
            self.here.transcript.outstay();
        }
        self.here.turned = Turned {
            is_known: true,
            is_whole,
            asks,
            failure: self.fails_now(),
            standing: self.stands_now(),
        };
        self.keep_controls();
    }

    /// After how long another frame has to come, in which it turns: `None` where it stands as it is to. One comes by itself as
    /// they let go.
    pub(super) fn turns_in(&self) -> Option<Duration> {
        if !self.is_session_read() {
            return None;
        }
        let turned = &self.here.turned;
        // What is said of a call may be other words by now, which wait as well.
        let is_turned = turned.is_known
            && self.shows_all()
            && turned.failure == self.fails_now()
            && turned.is_whole == (turned.asks.is_any() && self.is_low());
        match self.pressing.left() {
            Some(left) if turned.asks.is_any() || !is_turned => Some(left),
            None if !is_turned && !self.pressing.is_on() => Some(Duration::ZERO),
            _ => None,
        }
    }

    /// Whether a person is writing a message, which has the focus and words in it.
    pub(super) fn is_typing(&self) -> bool {
        let message = Id::View(InView::Message);
        self.here.focus == Some(message) && !self.feed.state().draft().is_empty()
    }

    /// Whether what is said beneath the calls stays as it was, for as long as a press goes on.
    fn is_held(&self) -> bool {
        self.pressing.is_on() && self.here.turned.is_known && self.is_session_read()
    }

    /// What went wrong, as it shows.
    pub(super) fn failure(&self) -> Option<String> {
        match self.is_held() {
            true => self.here.turned.failure.clone(),
            false => self.fails_now(),
        }
    }

    /// How the session stands, as it shows, or what is said where the conversation or a list would be. Where the session
    /// scrolls as one, the message to send stands beneath that.
    pub(super) fn standing(&self) -> String {
        match self.is_held() && self.is_whole() {
            true => self.here.turned.standing.clone(),
            false => self.stands_now(),
        }
    }

    /// Whether the session scrolls as one.
    pub(super) fn is_whole(&self) -> bool {
        self.here.turned.is_whole
    }
}
