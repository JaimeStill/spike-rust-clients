//! [`Desk`]: the one place where a person's wishes, what the output tells, and what there is to see lie for each other.
//! Each is a slot that a newer one overwrites or adds to, so nothing grows however much is asked or told.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::{Fault, State};

/// What is to be seen of a sound now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    /// Whether it plays.
    pub state: State,
    /// The place that is heard. It goes back by a seek alone.
    pub place: Duration,
    /// The length, where it is known. The end corrects one that the file told wrong.
    pub length: Option<Duration>,
    /// From 0 to 1.
    pub volume: f32,
    /// Whether it plays in name alone, since the file has given nothing for a second, or the sound server hasn't answered for
    /// as long. The screen can say so long before it is told as a [`Fault`].
    pub is_waiting: bool,
}

/// What a person asked for since the driver last looked. Only the last of each kind counts.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Wishes {
    pub playing: Option<bool>,
    pub seek: Option<Duration>,
}

/// What the output told since the driver last looked.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Told {
    pub wants: u64,
    pub heard: Option<(u32, u64, Instant)>,
    pub drained: Option<u32>,
    pub gone: Option<Fault>,
}

/// What the driver takes from the desk at one time.
#[derive(Debug, Clone, Copy)]
pub(crate) struct News {
    pub wishes: Wishes,
    pub told: Told,
    pub volume: f32,
    pub is_closed: bool,
    /// Whether the source has something since then.
    pub is_fed: bool,
    /// How many wishes there were by then, which [`Desk::show`] is given back.
    pub count: u64,
}

/// What the driver shows: where the sound is, and until when it moves on from there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seen {
    /// The seek that it is after.
    pub number: u32,
    pub state: State,
    pub place: Duration,
    pub at: Instant,
    pub until: Option<Instant>,
    pub length: Option<Duration>,
    /// From when it plays in name alone, where nothing else is shown before.
    pub waits_from: Option<Instant>,
}

#[derive(Debug)]
struct Slots {
    wishes: Wishes,
    count: u64,
    /// The wishes that what is seen doesn't show yet, so that a person sees them at once.
    ahead: Wishes,
    told: Told,
    opening: u32,
    volume: f32,
    is_closed: bool,
    is_fed: bool,
    is_new: bool,
    seen: Seen,
    /// The furthest place shown since the last seek.
    shown: Duration,
}

/// The desk of one player.
#[derive(Debug)]
pub(crate) struct Desk {
    slots: Mutex<Slots>,
    bell: Condvar,
}

impl Desk {
    pub fn new(length: Option<Duration>) -> Arc<Self> {
        Arc::new(Self {
            slots: Mutex::new(Slots {
                wishes: Wishes::default(),
                count: 0,
                ahead: Wishes::default(),
                told: Told::default(),
                opening: 0,
                volume: 1.0,
                is_closed: false,
                is_fed: false,
                is_new: false,
                seen: Seen {
                    number: 0,
                    state: State::Paused,
                    place: Duration::ZERO,
                    at: Instant::now(),
                    until: None,
                    length,
                    waits_from: None,
                },
                shown: Duration::ZERO,
            }),
            bell: Condvar::new(),
        })
    }

    /// Nothing that can panic is done while it is held, so what a poisoned lock guards is whole.
    fn slots(&self) -> MutexGuard<'_, Slots> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Slots)) {
        let mut slots = self.slots();
        change(&mut slots);
        slots.is_new = true;
        drop(slots);
        self.bell.notify_all();
    }

    pub fn wish(&self, wish: impl FnOnce(&mut Wishes)) {
        self.change(|slots| {
            wish(&mut slots.wishes);
            slots.ahead.playing = slots.wishes.playing.or(slots.ahead.playing);
            slots.ahead.seek = slots.wishes.seek.or(slots.ahead.seek);
            slots.count += 1;
        });
    }

    pub fn volume(&self, volume: f32) {
        self.change(|slots| slots.volume = volume);
    }

    pub fn feed(&self) {
        self.change(|slots| slots.is_fed = true);
    }

    pub fn close(&self) {
        self.change(|slots| slots.is_closed = true);
    }

    pub fn is_closed(&self) -> bool {
        self.slots().is_closed
    }

    /// An ear for an output that is about to be opened. What an earlier one's is told is dropped from here on.
    pub fn ear(self: &Arc<Self>) -> Ear {
        let mut slots = self.slots();
        slots.opening = slots.opening.wrapping_add(1);
        slots.told = Told::default();
        Ear {
            desk: Arc::clone(self),
            opening: slots.opening,
        }
    }

    pub fn take(&self) -> News {
        let mut slots = self.slots();
        slots.is_new = false;
        News {
            wishes: std::mem::take(&mut slots.wishes),
            told: std::mem::take(&mut slots.told),
            volume: slots.volume,
            is_closed: slots.is_closed,
            is_fed: std::mem::take(&mut slots.is_fed),
            count: slots.count,
        }
    }

    /// Waits for news, and no longer than until this time where one is given.
    pub fn wait(&self, until: Option<Instant>) {
        let slots = self.slots();
        match until {
            Some(until) => {
                let time = until.saturating_duration_since(Instant::now());
                drop(
                    self.bell
                        .wait_timeout_while(slots, time, |slots| !slots.is_new),
                );
            }
            None => drop(self.bell.wait_while(slots, |slots| !slots.is_new)),
        }
    }

    /// Shows this, which holds every wish up to this count.
    pub fn show(&self, seen: Seen, count: u64) {
        let mut slots = self.slots();
        if slots.seen.number != seen.number {
            slots.shown = Duration::ZERO;
        }
        slots.seen = seen;
        if slots.count <= count {
            slots.ahead = Wishes::default();
        }
    }

    pub fn now(&self, now: Instant) -> Now {
        let mut slots = self.slots();
        let seen = slots.seen;
        // What failed for good goes nowhere any more.
        let is_over = matches!(seen.state, State::Failed(fault) if !fault.is_passing());
        let playing = match (slots.ahead.playing, seen.state) {
            (_, state) if is_over => state,
            (Some(true), _) => State::Playing,
            (Some(false), State::Playing) => State::Paused,
            (_, state) => state,
        };
        let place = if let Some(to) = slots.ahead.seek.filter(|_| !is_over) {
            seen.length.map_or(to, |length| to.min(length))
        } else {
            let since = seen.until.map_or(Duration::ZERO, |until| {
                now.min(until).saturating_duration_since(seen.at)
            });
            let place = seen.place.saturating_add(since).max(slots.shown);
            let place = seen.length.map_or(place, |length| place.min(length));
            slots.shown = place;
            place
        };
        Now {
            state: playing,
            place,
            length: seen.length,
            volume: slots.volume,
            is_waiting: seen.waits_from.is_some_and(|from| now >= from)
                && playing == State::Playing,
        }
    }
}

/// What an [`Output`](crate::Output) tells its player by, from any thread. It never waits for the player, and what an
/// output that was replaced still tells is dropped.
#[derive(Debug, Clone)]
pub struct Ear {
    desk: Arc<Desk>,
    opening: u32,
}

impl Ear {
    fn tell(&self, tell: impl FnOnce(&mut Told)) {
        self.desk.change(|slots| {
            if slots.opening == self.opening {
                tell(&mut slots.told);
            }
        });
    }

    /// The output takes so many frames more than it told of before.
    pub fn wants(&self, frames: u64) {
        self.tell(|told| told.wants = told.wants.saturating_add(frames));
    }

    /// So many frames were heard at this time, since the output was emptied under this number; zero when it was opened.
    pub fn heard(&self, run: u32, frames: u64, at: Instant) {
        self.tell(|told| told.heard = Some((run, frames, at)));
    }

    /// All was heard that it was given under this number, after [`finish`](crate::Output::finish).
    pub fn drained(&self, run: u32) {
        self.tell(|told| told.drained = Some(run));
    }

    /// The output can do no more. Only the first reason counts.
    pub fn gone(&self, why: Fault) {
        self.tell(|told| {
            told.gone.get_or_insert(why);
        });
    }
}
