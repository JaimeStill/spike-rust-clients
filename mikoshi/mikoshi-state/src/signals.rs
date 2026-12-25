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
//! - **Queries:** [`State::signals`](crate::state::State::signals), what was read, and
//!   [`State::signals_at`](crate::state::State::signals_at), what of it shows at a moment, with this client's uploads and in
//!   the person's time zone. A screen asks it at each frame, and it says when to ask again.
//! - **Commands:** [`ShowJob`](crate::command::Command::ShowJob), and `Reload`, which starts a read that broke down.
//! - **Requests:** the read, and [`Request::ContentName`](crate::request::Request::ContentName) for a content that no event names.

use std::time::Duration;

use mikoshi_domain::digest::Sha256;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::signals::{Axis, Flow, Job, Pressure, Signal, Waterfall};
use mikoshi_domain::time::Timestamp;

use crate::state::Live;

/// How many names are asked for at once, so that a hundred jobs under way as the view opens are no burst of reads.
const NAMES_AT_ONCE: usize = 4;

/// What stands where there is no job to choose or to show, as the one option of the choice of a job.
pub const NO_JOB: &str = "No job read yet";

/// The signal-flow view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SignalsView {
    /// The turn the read was asked in: nothing until the view shows.
    pub(crate) turn: u64,
    flow: Flow,
    live: Live,
    has_connected: bool,
    /// Since when the relay can't be read, while it can't.
    lost_at: Option<Timestamp>,
    gaps: u32,
    /// Goes up with each thing that was heard of what was read.
    edition: u64,
}

impl SignalsView {
    /// What was read, and what it adds up to: the jobs, the pressure, and the log.
    pub fn flow(&self) -> &Flow {
        &self.flow
    }

    /// Goes up whenever what the flow says may have changed: an event, a name, or a job that a person chose.
    pub fn edition(&self) -> u64 {
        self.edition
    }

    pub(crate) fn flow_mut(&mut self) -> &mut Flow {
        self.edition += 1;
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

    /// How the read stands, which changes seldom, so that a tool is told of it as it does.
    pub fn standing(&self) -> String {
        match &self.live {
            Live::Waiting => "Connecting\u{2026}".to_owned(),
            Live::Connected => "Reading live".to_owned(),
            Live::Reconnecting => "Reconnecting\u{2026}".to_owned(),
            Live::Lost(error) => {
                format!("The events can't be read now, which is tried again. {error}")
            }
            Live::Ended => "The reading of the events broke down.".to_owned(),
        }
    }

    /// How many events there were, which changes with each of them, so that no tool is told of it by itself.
    pub fn counted(&self) -> String {
        let mut counted = self.flow.counted();
        if self.gaps > 0 {
            counted += "; some between may be missing";
        }
        counted
    }

    pub(crate) fn hear(&mut self, heard: Told<Signal>, at: Timestamp) {
        self.edition += 1;
        match heard {
            Told::Connected { missed } => {
                if missed && self.has_connected {
                    self.gaps = self.gaps.saturating_add(1);
                    self.flow.miss();
                }
                if matches!(self.live, Live::Lost(_)) {
                    self.flow.look_again();
                }
                (self.live, self.has_connected) = (Live::Connected, true);
                self.lost_at = None;
            }
            Told::Event(event) => self.flow.take(event, at),
            // It isn't told between two losses, and wouldn't be news then.
            Told::Reconnecting => {
                if !matches!(self.live, Live::Lost(_)) {
                    self.live = Live::Reconnecting;
                }
                self.lost_at.get_or_insert(at);
            }
            Told::Lost(error) => {
                // Each try may fail in other words, and a person was told that it is tried again.
                if !matches!(self.live, Live::Lost(_)) {
                    self.live = Live::Lost(error);
                }
                self.lost_at.get_or_insert(at);
            }
        }
    }

    /// Takes the end of the work that reads, which never ends by itself. The next read begins at the relay's end.
    pub(crate) fn break_down(&mut self) {
        // No job is known to wait from here on, so nothing is counted either.
        self.flow.miss();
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

/// What the view shows at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown<'a> {
    /// The job whose lanes show, or none where [no job](NO_JOB) was read.
    pub job: Option<Job<'a>>,
    /// Its lanes.
    pub chart: Option<Chart<'a>>,
    /// What waits, and what was tried again.
    pub pressure: Pressure<'a>,
    /// How long to leave all of this as it is while no event comes: until the queue's line changes, within a second, where a
    /// job waits, and with that a bar grows, or `None` where time alone changes nothing.
    pub stays: Option<Duration>,
}

/// A job's lanes, and the axis they share.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart<'a> {
    /// The lanes.
    pub waterfall: Waterfall<'a>,
    /// Where on it each bar and tick stands now.
    pub axis: Axis,
}

impl<'a> Shown<'a> {
    /// What `view` shows at `now`. While the relay can't be read, nothing goes on from the moment that it was lost.
    pub(crate) fn at(
        view: &'a SignalsView,
        now: Timestamp,
        uploads: impl IntoIterator<Item = (ItemId, Timestamp)>,
    ) -> Self {
        let flow = &view.flow;
        let now = view.lost_at.map_or(now, |lost| lost.min(now));
        let job = flow.shown();
        let waterfall = job.and_then(|job| flow.waterfall(job.id, uploads));
        let pressure = flow.pressure(now);
        let stays = match view.lost_at {
            Some(_) => None,
            // A bar that grows is of a job that waits, and moves too little to be drawn more often than the line.
            None => pressure.stays(now),
        };
        let chart = waterfall.map(|waterfall| Chart {
            axis: waterfall.axis(now),
            waterfall,
        });
        Self {
            job,
            chart,
            pressure,
            stays,
        }
    }

    /// What the lanes are called.
    pub fn title(&self) -> String {
        match &self.job {
            Some(job) => format!("Latency of {}", job.name()),
            None => "Latency".to_owned(),
        }
    }
}
