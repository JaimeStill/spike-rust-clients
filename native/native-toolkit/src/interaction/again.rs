//! When another frame is wanted.

use std::time::Duration;

/// The soonest of what was asked for so far in a frame, for whoever drives it to ask the window for, once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Again(Option<Duration>);

impl Again {
    /// Asks for one at once.
    pub fn now(&mut self) {
        self.after(Duration::ZERO);
    }

    /// Asks for one after a time, or earlier.
    pub fn after(&mut self, time: Duration) {
        self.0 = Some(self.0.map_or(time, |own| own.min(time)));
    }

    /// The time until it, if one is wanted.
    pub fn time(self) -> Option<Duration> {
        self.0
    }
}
