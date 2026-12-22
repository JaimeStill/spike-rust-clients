//! The time a frame has for work that isn't in view.

use std::time::{Duration, Instant};

/// What all components together may spend on it in one frame. What laying out the view took counts too.
const LIMIT: Duration = Duration::from_micros(600);

/// What is left of a frame for work that can wait. A window counts it in time, so that a frame keeps its pace on any
/// machine; a test's window counts it in steps, so that the frames the work takes depend on the work alone, and not
/// on how fast the machine or the build is.
#[derive(Debug)]
pub struct Budget {
    limit: Limit,
    spent: Duration,
    /// The steps of [`Budget::work`] taken this frame.
    steps: usize,
}

#[derive(Clone, Copy, Debug)]
enum Limit {
    Time(Duration),
    Steps(usize),
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            limit: Limit::Time(LIMIT),
            spent: Duration::ZERO,
            steps: 0,
        }
    }
}

impl Budget {
    /// A budget of `steps` steps of [`Budget::work`] in each frame, whatever they take, such as rows measured. What
    /// [`Budget::spend`] does can't wait, and counts nothing here.
    pub fn steps(steps: usize) -> Self {
        Self {
            limit: Limit::Steps(steps),
            ..Self::default()
        }
    }

    pub(crate) fn start_frame(&mut self) {
        self.spent = Duration::ZERO;
        self.steps = 0;
    }

    /// Whether some is left.
    pub fn is_left(&self) -> bool {
        match self.limit {
            Limit::Time(limit) => self.spent < limit,
            Limit::Steps(limit) => self.steps < limit,
        }
    }

    /// Does what can't wait, and counts it.
    pub fn spend<T>(&mut self, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let done = work();
        self.spent += start.elapsed();
        done
    }

    /// Calls `step` until it says that nothing is left to do, or the budget is spent. Returns whether more is
    /// left to do.
    pub fn work(&mut self, mut step: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        let before = self.spent;
        while self.is_left() {
            if !step() {
                return false;
            }
            self.steps += 1;
            self.spent = before + start.elapsed();
        }
        true
    }
}
