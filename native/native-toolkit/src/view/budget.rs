//! The time a frame has for work that isn't in view.

use std::time::{Duration, Instant};

/// What all components together may spend on it in one frame. What laying out the view took counts too.
const LIMIT: Duration = Duration::from_micros(600);

/// What each frame of a window has for work that can wait. A window counts it in time, so that a frame keeps its pace on any
/// machine; a test's window counts it in steps, so that the frames the work takes depend on the work alone, and not
/// on how fast the machine or the build is.
///
/// It is a measure, and nothing is spent of it. What is [left](Left) of one frame's is made as that begins to be shown.
#[derive(Clone, Copy, Debug)]
pub struct Budget(Limit);

#[derive(Clone, Copy, Debug)]
enum Limit {
    Time(Duration),
    Steps(usize),
}

impl Default for Budget {
    fn default() -> Self {
        Self(Limit::Time(LIMIT))
    }
}

impl Budget {
    /// A budget of `steps` steps of [`Left::work`] in each frame, whatever they take, such as rows measured. What
    /// [`Left::spend`] does can't wait, and counts nothing here.
    pub fn steps(steps: usize) -> Self {
        Self(Limit::Steps(steps))
    }

    /// All of it, for one frame.
    pub(super) fn whole(self) -> Spending {
        Spending {
            limit: self.0,
            spent: Duration::ZERO,
            steps: 0,
        }
    }
}

/// How one frame spends its budget.
pub(super) struct Spending {
    limit: Limit,
    spent: Duration,
    /// The steps of [`Left::work`] taken.
    steps: usize,
}

impl Spending {
    /// What is left of it, to spend from.
    pub fn left(&mut self) -> Left<'_> {
        Left(self)
    }
}

/// What is left of a frame's [`Budget`], shared by everything in the frame, for whoever has work to spend from. It can only
/// become less: nothing that is given one can make another, nor fill it.
pub struct Left<'a>(&'a mut Spending);

impl Left<'_> {
    /// Whether some is left.
    pub fn is_left(&self) -> bool {
        match self.0.limit {
            Limit::Time(limit) => self.0.spent < limit,
            Limit::Steps(limit) => self.0.steps < limit,
        }
    }

    /// Does what can't wait, and counts it.
    pub fn spend<T>(&mut self, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let done = work();
        self.0.spent += start.elapsed();
        done
    }

    /// Calls `step` until it says that nothing is left to do, or the budget is spent. Returns whether more is
    /// left to do.
    pub fn work(&mut self, mut step: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        let before = self.0.spent;
        while self.is_left() {
            if !step() {
                return false;
            }
            self.0.steps += 1;
            self.0.spent = before + start.elapsed();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Budget;

    #[test]
    fn a_budget_in_steps_does_that_many_steps_and_then_says_more_is_left() {
        let mut spending = Budget::steps(3).whole();
        let mut budget = spending.left();
        let mut done = 0;
        // A budget that never ran out would stop here, at 100, rather than run on.
        assert!(budget.work(|| {
            done += 1;
            done < 100
        }));
        assert_eq!(done, 3);
        assert!(!budget.is_left());
        // What can't wait is done, and counts nothing; what can wait waits for the next frame.
        assert_eq!(budget.spend(|| 7), 7);
        assert!(budget.work(|| {
            done += 1;
            done < 100
        }));
        assert_eq!(done, 3);
    }

    #[test]
    fn work_that_ends_within_a_budget_in_steps_says_none_is_left_and_leaves_the_rest() {
        let mut spending = Budget::steps(3).whole();
        let mut budget = spending.left();
        let mut left = 2;
        let is_more = budget.work(|| {
            left -= 1;
            left > 0
        });
        assert!(!is_more);
        assert!(budget.is_left());
    }

    #[test]
    fn a_budget_in_time_works_until_its_time_is_spent() {
        let mut spending = Budget::default().whole();
        let mut budget = spending.left();
        let mut done = 0_u64;
        // Time passes with each step, so it ends; a budget that never ran out would stop here instead.
        assert!(budget.work(|| {
            done += 1;
            done < 1_000_000_000
        }));
        assert!(done > 0);
        assert!(!budget.is_left());
    }
}
