//! The time a frame has for work that isn't in view.

use std::time::{Duration, Instant};

/// What all components together may spend on it in one frame. What laying out the view took counts too.
const LIMIT: Duration = Duration::from_micros(600);

/// What is left of a frame's time for work that can wait.
#[derive(Debug, Default)]
pub struct Budget {
    spent: Duration,
}

impl Budget {
    pub(crate) fn start_frame(&mut self) {
        self.spent = Duration::ZERO;
    }

    /// Whether some is left.
    pub fn is_left(&self) -> bool {
        self.spent < LIMIT
    }

    /// Does what can't wait, and counts it.
    pub fn spend<T>(&mut self, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let done = work();
        self.spent += start.elapsed();
        done
    }

    /// Calls `step` until it says that nothing is left to do, or the time is up. Returns whether more is
    /// left to do.
    pub fn work(&mut self, mut step: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        let before = self.spent;
        while self.is_left() {
            if !step() {
                return false;
            }
            self.spent = before + start.elapsed();
        }
        true
    }
}
