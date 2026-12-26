//! [`Transport`]: what playing is, and what is to be done next. It is given what happened and the time, does nothing
//! itself, and reads no clock.

use std::time::Duration;

use crate::laid::Laid;
use crate::{Event, Fault, Shape, State};

/// How often the output is asked how much was heard.
pub const ASKED_EVERY: Duration = Duration::from_millis(100);
/// How long the place goes on by the system's clock after the output last told it, at most.
pub const GOES_ON: Duration = Duration::from_millis(500);
/// How long an output that is asked may stay silent before it counts as gone.
pub const SILENT: Duration = Duration::from_secs(3);
/// How long a source may have nothing before it is said that the sound waits. What was read ahead is heard by then.
pub const WAITING: Duration = Duration::from_secs(1);
/// How soon a source that had nothing is asked again, where it doesn't say before that it has something.
pub const LATER: Duration = Duration::from_millis(100);

/// One thing to do, now. Its outcome is told before the next is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    /// Open the output, paused: [`Transport::opened`], or [`Transport::failed`].
    Open,
    /// Drop the output.
    Close,
    /// Send the source there, under this number.
    Seek {
        /// The number that its answers carry.
        number: u32,
        /// The place, in frames.
        to: u64,
    },
    /// Read the source: [`Transport::piece`], [`Transport::ended`] or [`Transport::later`].
    Read,
    /// Give the output so many of the frames that were read.
    Write(usize),
    /// Let the output go on, or stop.
    Run(bool),
    /// Empty the output, under this number.
    Flush(u32),
    /// Tell the output that no more comes.
    Finish,
    /// Ask the output how much was heard.
    Ask,
}

/// The rules of playing, for one source and one output at a time.
#[derive(Debug)]
pub struct Transport {
    shape: Shape,
    length: Option<u64>,
    wants: bool,
    has_ended: bool,
    fault: Option<Fault>,
    events: Vec<Event>,
    /// The source's side: the last seek, and what it still has to be told.
    number: u32,
    to: Option<u64>,
    is_out: bool,
    asked_later: Option<Duration>,
    /// Since when it has nothing.
    lacks: Option<Duration>,
    /// Since when the output is being opened.
    opens: Option<Duration>,
    /// What was read and isn't given yet: its place, and its frames.
    held: (u64, usize),
    /// The output's side.
    is_open: bool,
    is_dead: bool,
    is_stale: bool,
    run: u32,
    room: usize,
    runs: bool,
    is_finished: bool,
    laid: Laid,
    /// When it was last asked, and whether that was answered.
    asked: Option<Duration>,
    waits: bool,
    silent: Duration,
    looked: Duration,
    /// The place as last told, when that was, and whether it moves on from there by itself.
    place: u64,
    told: Duration,
    moves: bool,
    heard: u64,
}

impl Transport {
    /// Paused at the beginning of something of this shape, and of this length where it is known.
    pub fn new(shape: Shape, length: Option<Duration>) -> Self {
        Self {
            shape,
            length: length.map(|length| shape.frames(length)),
            wants: false,
            has_ended: false,
            fault: None,
            events: Vec::new(),
            number: 0,
            to: None,
            is_out: false,
            asked_later: None,
            lacks: None,
            opens: None,
            held: (0, 0),
            is_open: false,
            is_dead: false,
            is_stale: false,
            run: 0,
            room: 0,
            runs: false,
            is_finished: false,
            laid: Laid::default(),
            asked: None,
            waits: false,
            silent: Duration::ZERO,
            looked: Duration::ZERO,
            place: 0,
            told: Duration::ZERO,
            moves: false,
            heard: 0,
        }
    }

    // What a person asks for.

    /// Play on from the place, from the beginning after the end, and once more after a fault that may have passed.
    pub fn play(&mut self) {
        if let Some(fault) = self.fault {
            if !fault.is_passing() {
                return;
            }
            self.fault = None;
            // What the output held went with it, so the source is sent back to what was last heard.
            let place = self.place;
            self.send(place);
        }
        if self.has_ended {
            self.send(0);
        }
        self.wants = true;
    }

    /// Stop here.
    pub fn pause(&mut self, now: Duration) {
        self.settle(now);
        self.wants = false;
    }

    /// Go to a place, playing or paused as it was; past the end is the end.
    pub fn seek(&mut self, to: Duration) {
        if self.fault.is_some_and(|fault| !fault.is_passing()) {
            return;
        }
        let to = self.shape.frames(to);
        self.send(self.length.map_or(to, |length| to.min(length)));
    }

    fn send(&mut self, to: u64) {
        self.number = self.number.wrapping_add(1);
        self.to = Some(to);
        self.has_ended = false;
        self.is_out = false;
        self.is_finished = false;
        self.asked_later = None;
        self.lacks = None;
        self.held = (to, 0);
        self.is_stale = self.is_open && !self.is_dead;
        self.laid = Laid::default();
        self.place = to;
        self.moves = false;
        self.heard = 0;
    }

    // What the source gave.

    /// It gave so many frames from this place, as an answer to the seek of this number. `false` where that is an earlier
    /// one, and they are to be dropped.
    pub fn piece(&mut self, number: u32, at: u64, frames: usize) -> bool {
        if number != self.number || self.to.is_some() {
            return false;
        }
        self.asked_later = None;
        self.lacks = None;
        self.held = (at, frames);
        true
    }

    /// It has no more, and its end is at this place, where it came by it.
    pub fn ended(&mut self, number: u32, at: Option<u64>) {
        if number != self.number || self.to.is_some() {
            return;
        }
        self.is_out = true;
        self.lacks = None;
        if let Some(end) = at {
            self.length = Some(end);
            self.place = self.place.min(end);
        }
    }

    /// It has nothing yet.
    pub fn later(&mut self, now: Duration) {
        self.asked_later = Some(now);
        self.lacks.get_or_insert(now);
    }

    /// It has something now.
    pub fn fed(&mut self) {
        self.asked_later = None;
    }

    // What the output did.

    /// It is open, paused and empty.
    pub fn opened(&mut self, now: Duration) {
        self.opens = None;
        self.is_open = true;
        self.is_stale = false;
        self.runs = false;
        self.is_finished = false;
        self.run = 0;
        self.room = 0;
        self.laid = Laid::default();
        self.heard = 0;
        self.asked = None;
        self.waits = false;
        self.silent = Duration::ZERO;
        self.looked = now;
    }

    /// It takes so many frames more. A second's worth is the most it is given at once, whatever it asks.
    pub fn wants(&mut self, frames: u64) {
        let most = usize::try_from(self.shape.rate()).unwrap_or(usize::MAX);
        let frames = usize::try_from(frames).unwrap_or(usize::MAX);
        self.room = self.room.saturating_add(frames).min(most);
    }

    /// So many frames were heard since it was emptied under this number, as of this time.
    pub fn heard(&mut self, run: u32, frames: u64, at: Duration) {
        self.waits = false;
        self.silent = Duration::ZERO;
        if run != self.run || self.is_stale || !self.is_open || self.is_dead {
            return;
        }
        let frames = frames.min(self.laid.given());
        // It counts forward alone. While it stands, as before the first sound comes through, so does the place.
        self.moves = self.runs && frames > self.heard;
        self.heard = self.heard.max(frames);
        if let Some(place) = self.laid.place(self.heard) {
            self.place = place;
        }
        self.told = at;
        if self.is_finished && self.heard >= self.laid.given() {
            self.end();
        }
    }

    /// All that it was given under this number was heard.
    pub fn drained(&mut self, run: u32) {
        if run == self.run && !self.is_stale && !self.is_dead && self.is_finished {
            self.end();
        }
    }

    fn end(&mut self) {
        if self.has_ended {
            return;
        }
        self.has_ended = true;
        self.wants = false;
        self.moves = false;
        self.place = self.length.unwrap_or(self.place);
        self.events.push(Event::Ended);
    }

    /// Something failed: the file, the source, or the output. What was heard last keeps its place.
    pub fn failed(&mut self, fault: Fault, now: Duration) {
        if self.fault.is_some() {
            return;
        }
        self.settle(now);
        self.opens = None;
        self.wants = false;
        self.is_dead = self.is_open;
        self.fault = Some(fault);
        self.events.push(Event::Failed(fault));
    }

    // What is to be done.

    /// The next thing to do, or `None` until something is told or [`due`](Self::due).
    pub fn next(&mut self, now: Duration) -> Option<Do> {
        self.listen(now);
        if std::mem::take(&mut self.is_dead) {
            self.is_open = false;
            self.is_stale = false;
            return Some(Do::Close);
        }
        if self.fault.is_some() {
            return None;
        }
        if self.is_stale {
            if std::mem::take(&mut self.runs) {
                return Some(Do::Run(false));
            }
            self.is_stale = false;
            self.run = self.run.wrapping_add(1);
            self.asked = None;
            return Some(Do::Flush(self.run));
        }
        if let Some(to) = self.to.take() {
            return Some(Do::Seek {
                number: self.number,
                to,
            });
        }
        if !self.wants {
            if std::mem::take(&mut self.runs) {
                // Asked once more, so that the place is where the sound stopped.
                self.asked = None;
                return Some(Do::Run(false));
            }
            return (self.is_open && self.asked.is_none() && !self.has_ended)
                .then(|| self.ask(now));
        }
        if !self.is_open {
            self.opens = Some(now);
            return Some(Do::Open);
        }
        let is_early = self
            .asked_later
            .is_some_and(|asked| now < asked.saturating_add(LATER));
        if self.held.1 == 0 && !self.is_out && self.room > 0 && !is_early {
            return Some(Do::Read);
        }
        let frames = self.held.1.min(self.room);
        if frames > 0 {
            let laid = u64::try_from(frames).unwrap_or(u64::MAX);
            self.laid.lay(self.held.0, laid);
            self.held = (self.held.0.saturating_add(laid), self.held.1 - frames);
            self.room -= frames;
            return Some(Do::Write(frames));
        }
        if self.is_out && self.held.1 == 0 && !self.is_finished {
            self.is_finished = true;
            return Some(Do::Finish);
        }
        // It begins once the output is full, or with all there is: with less, a source that is slow for a moment is heard. An
        // output that asks for nothing while it is paused is full too, or it never would ask.
        if !self.runs && (self.is_finished || self.room == 0) {
            self.runs = true;
            self.asked = None;
            return Some(Do::Run(true));
        }
        let is_due = self
            .asked
            .is_none_or(|asked| now >= asked.saturating_add(ASKED_EVERY));
        (self.runs && !self.waits && is_due).then(|| self.ask(now))
    }

    fn ask(&mut self, now: Duration) -> Do {
        self.asked = Some(now);
        self.waits = true;
        Do::Ask
    }

    /// Counts how long an answer is out. A look long after the last counts for one beat alone: then it was this program
    /// that slept, and not the output.
    fn listen(&mut self, now: Duration) {
        let passed = now.saturating_sub(self.looked).min(ASKED_EVERY);
        self.looked = now;
        if self.waits && self.is_open {
            self.silent = self.silent.saturating_add(passed);
            if self.silent >= SILENT {
                self.failed(Fault::ServerGone, now);
            }
        }
    }

    /// When to ask for [`next`](Self::next) again though nothing is told; `None` where there is nothing to wait for.
    pub fn due(&self) -> Option<Duration> {
        if self.waits && self.is_open {
            return Some(self.looked.saturating_add(ASKED_EVERY));
        }
        if !self.wants || !self.is_open {
            return None;
        }
        let ask = self.asked.map(|asked| asked.saturating_add(ASKED_EVERY));
        let read = self.asked_later.map(|asked| asked.saturating_add(LATER));
        match (ask, read) {
            (Some(ask), Some(read)) => Some(ask.min(read)),
            (ask, read) => ask.or(read),
        }
    }

    // What there is to see.

    /// What happened that a person is told of, since this was last asked.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Whether it plays.
    pub fn state(&self) -> State {
        match self.fault {
            Some(fault) => State::Failed(fault),
            None if self.has_ended => State::Ended,
            None if self.wants => State::Playing,
            None => State::Paused,
        }
    }

    /// When it is told as playing in name alone, if nothing comes of it before: [`WAITING`] after the source had nothing, or
    /// after the output began to be opened, which may block whoever drives this. `None` where there is nothing to wait for.
    pub fn waits_from(&self) -> Option<Duration> {
        let since = self.opens.into_iter().chain(self.lacks).min();
        let since = since.filter(|_| self.state() == State::Playing);
        since.map(|since| since.saturating_add(WAITING))
    }

    /// The number of the last seek.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The length, as far as it is known.
    pub fn length(&self) -> Option<Duration> {
        self.length.map(|frames| self.shape.time(frames))
    }

    /// The place now, and until when it moves on by itself from here.
    pub fn moving(&self, now: Duration) -> (Duration, Option<Duration>) {
        let moves = self.moves && self.runs;
        // Nothing past what the output was given can have been heard.
        let left = self.laid.given().saturating_sub(self.heard);
        let until = self.told.saturating_add(self.shape.time(left).min(GOES_ON));
        let since = if moves {
            now.min(until).saturating_sub(self.told)
        } else {
            Duration::ZERO
        };
        let place = self.shape.time(self.place).saturating_add(since);
        let place = self.length().map_or(place, |length| place.min(length));
        (place, moves.then_some(until))
    }

    /// Keeps the place where it is now, before it stops moving.
    fn settle(&mut self, now: Duration) {
        let place = self.shape.frames(self.moving(now).0);
        self.place = place.max(self.place);
        self.moves = false;
    }
}
