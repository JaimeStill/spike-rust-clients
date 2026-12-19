//! An answer that arrives a few characters at a time.

use std::time::{Duration, Instant};

const STEP: usize = 12;
const EVERY: Duration = Duration::from_millis(16);

/// What is still to come of an answer, and when.
pub struct Stream {
    rest: String,
    taken: usize,
    started: Instant,
    hold: Option<usize>,
}

impl Stream {
    /// Text that begins to arrive now, and waits at the character `hold` until [`Self::resume`].
    pub fn new(text: String, hold: Option<usize>, now: Instant) -> Self {
        Self {
            rest: text,
            taken: 0,
            started: now,
            hold,
        }
    }

    /// What has arrived since the last call.
    pub fn take(&mut self, now: Instant) -> String {
        let steps = now.saturating_duration_since(self.started).as_micros() / EVERY.as_micros();
        let arrived = usize::try_from(steps)
            .unwrap_or(usize::MAX)
            .saturating_mul(STEP);
        let arrived = self.hold.map_or(arrived, |hold| hold.min(arrived));
        let count = arrived.saturating_sub(self.taken);
        self.taken += count;
        let cut = self.rest.char_indices().nth(count);
        let left = self
            .rest
            .split_off(cut.map_or(self.rest.len(), |(index, _)| index));
        std::mem::replace(&mut self.rest, left)
    }

    /// Whether everything has arrived.
    pub fn is_done(&self) -> bool {
        self.rest.is_empty()
    }

    /// Whether it waits at its hold.
    pub fn waits(&self) -> bool {
        self.hold.is_some_and(|hold| self.taken >= hold)
    }

    /// Goes on after a hold.
    pub fn resume(&mut self, now: Instant) {
        if self.waits() {
            self.hold = None;
            let steps = u32::try_from(self.taken / STEP).unwrap_or(u32::MAX);
            self.started = now.checked_sub(EVERY * steps).unwrap_or(now);
        }
    }
}
