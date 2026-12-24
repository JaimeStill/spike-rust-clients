//! What the signal-flow view shows: the relay's events since the view opened, and how the reading of them goes.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! [`SignalsView`] owns one read of the relay, [`Source::Signals`](crate::request::Source::Signals): whether it goes on, and
//! how often it lost its place. What was read, and what that adds up to, is its [`Flow`]'s, and so is which job a person
//! chose. All of it lives as long as the view: the read ends as a person leaves, and begins anew when they come back, by
//! whichever way.
//!
//! The client's other read of the same relay, [`Source::Events`](crate::request::Source::Events), says when to read
//! something again. The two stay apart, since they differ in all that makes a stream one: when it begins (with the
//! client, or with the view), how long it lasts, which events it takes (the few that change what shows, or all of them,
//! nine tenths of which are the jobs' own), and what a failure of it means (what shows may be old, or nothing but this view).
//! No fact is held by both.
//!
//! # Its interface (C15)
//!
//! - **Queries:** [`State::signals`](crate::state::State::signals), and
//!   [`State::waterfall`](crate::state::State::waterfall), which adds this client's uploads.
//! - **Commands:** [`ShowJob`](crate::command::Command::ShowJob), and `Reload`, which starts a read that broke down.
//! - **Requests:** the read, and [`Request::ContentName`](crate::request::Request::ContentName) for a content that no event names.

use mikoshi_domain::digest::Sha256;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::signals::{Flow, Signal};
use mikoshi_domain::time::Timestamp;

use crate::state::Live;

/// How many names are asked for at once, so that a hundred jobs under way as the view opens are no burst of reads.
const NAMES_AT_ONCE: usize = 4;

/// The signal-flow view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SignalsView {
    /// The turn the read was asked in: nothing until the view shows.
    pub(crate) turn: u64,
    flow: Flow,
    live: Live,
    has_connected: bool,
    gaps: u32,
}

impl SignalsView {
    /// What was read, and what it adds up to: the jobs, the pressure, and the log.
    pub fn flow(&self) -> &Flow {
        &self.flow
    }

    pub(crate) fn flow_mut(&mut self) -> &mut Flow {
        &mut self.flow
    }

    /// How the read goes.
    pub fn live(&self) -> &Live {
        &self.live
    }

    /// How often the read had to begin at the relay's end again, so that events between may be missing.
    pub fn gaps(&self) -> u32 {
        self.gaps
    }

    /// What its line says of the read: how many events there were, or what is wrong.
    pub fn status(&self) -> String {
        let mut counted = self.flow.counted();
        if self.gaps > 0 {
            counted += "; some between may be missing";
        }
        match &self.live {
            Live::Waiting => "Connecting\u{2026}".to_owned(),
            Live::Connected => counted,
            Live::Lost(error) => {
                format!("The events can't be read now, which is tried again: {error}. {counted}.")
            }
            Live::Ended => {
                format!("The reading of the events broke down. Reload to go on. {counted}.")
            }
        }
    }

    pub(crate) fn hear(&mut self, heard: Told<Signal>, at: Timestamp) {
        match heard {
            Told::Connected { missed } => {
                if missed && self.has_connected {
                    self.gaps = self.gaps.saturating_add(1);
                }
                if matches!(self.live, Live::Lost(_)) {
                    self.flow.look_again();
                }
                (self.live, self.has_connected) = (Live::Connected, true);
            }
            Told::Event(event) => self.flow.take(event, at),
            Told::Lost(error) => self.live = Live::Lost(error),
        }
    }

    /// Takes the end of the work that reads, which never ends by itself.
    pub(crate) fn break_down(&mut self) {
        self.live = Live::Ended;
    }

    pub(crate) fn is_reading(&self) -> bool {
        self.live != Live::Ended
    }

    /// Reads on after a breakdown, and looks for names again that weren't found.
    pub(crate) fn reload(&mut self, turn: u64) {
        self.flow.look_again();
        if self.live == Live::Ended {
            (self.live, self.turn) = (Live::Waiting, turn);
        }
    }

    /// The contents whose names are asked for now.
    pub(crate) fn wanted(&self) -> impl Iterator<Item = Sha256> {
        self.flow.unnamed().take(NAMES_AT_ONCE)
    }
}
