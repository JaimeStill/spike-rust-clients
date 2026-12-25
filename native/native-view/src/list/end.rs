//! How a list of controls follows its end, by one rule: it does while the view is there, and nothing else ends that but the
//! person leaving the end. A conversation has a rule of its own, by what is selected in it, and none of this.

use super::{Anchor, List, Row};
use native_interaction::AGAIN;
use native_surface::Point;
use std::hash::Hash;
use std::time::Duration;

/// It owns whether a press holds the rows still for now. That the view is at the end is the [`Anchor`]'s.
#[derive(Debug, Default)]
pub(super) struct Tended {
    /// Whether the list follows its end by this rule.
    pub is_on: bool,
    /// The time of the frame, in seconds.
    pub now: f64,
    pause: Option<Pause>,
    /// Whether a row that shows was made less high, as by closing what is in it.
    has_shrunk: bool,
}

/// Until when the rows stand still in a view that is at the end, so that what a person presses is what they saw.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pause {
    /// Until they let go.
    Down,
    /// Until this time, when no second press of a double click can come any more.
    Until(f64),
}

impl<K: Clone + PartialEq + Hash, T: super::Lines> List<K, T> {
    /// Holds on to the row under a place in the window, or to the last above it.
    pub(super) fn hold_under(&mut self, at: Point) {
        let y = self.distance(at.y);
        let above = |row: &Row<K, T>| row.top + f64::from(row.height) <= y;
        let row = self.rows.partition_point(above);
        self.hold_row(row.min(self.rows.len().saturating_sub(1)), self.offset);
    }

    /// Has the row that is pressed stay under the pointer, where the view is at the end.
    pub(super) fn pause_at(&mut self, at: Point) {
        if self.anchor == Anchor::End || self.tended.pause.is_some() {
            self.tended.pause = Some(Pause::Down);
            self.hold_under(at);
        }
    }

    /// Notes that the button is up.
    pub(super) fn end_press(&mut self) {
        if self.tended.pause == Some(Pause::Down) {
            self.tended.pause = Some(Pause::Until(self.tended.now + AGAIN));
        }
    }

    /// Goes back to the end once it is time.
    pub(super) fn go_on(&mut self) {
        if let Some(Pause::Until(time)) = self.tended.pause
            && self.tended.now > time
        {
            self.follow();
        }
    }

    /// In how long it goes back to the end by itself.
    pub(super) fn goes_on_in(&self) -> Option<Duration> {
        let Some(Pause::Until(time)) = self.tended.pause else {
            return None;
        };
        // A little more than that, so that the time is past then.
        let left = (time - self.tended.now).max(0.0) + 0.001;
        Some(Duration::from_secs_f64(left))
    }

    /// Takes in that the person takes the view to an offset, and says whether it goes on standing still: at the end, or on the
    /// way there from where rows came meanwhile.
    pub(super) fn stays_paused(&mut self, offset: f64) -> bool {
        let goes_there = offset >= self.length() - 1.0 || offset >= self.anchored();
        self.tended.pause = self.tended.pause.filter(|_| goes_there);
        self.tended.pause.is_some()
    }

    /// Ends the wait: the person has left the end, or is there and presses nothing.
    pub(super) fn end_pause(&mut self) {
        self.tended.pause = None;
    }

    /// Brings a row into view that the person went to with the keyboard, by the offset that shows it. The end is left where that
    /// moves the view from it, and followed where it takes the view there, or where they go to the last row, however high that is.
    pub(super) fn go_to(&mut self, row: usize, offset: f64) {
        let offset = offset.clamp(0.0, self.length());
        let moves = (offset - self.offset).abs() >= 1.0;
        let is_last = row + 1 == self.rows.len();
        if is_last || (moves && offset >= self.length() - 1.0) {
            self.scroll_to(self.length());
        } else if moves {
            self.end_pause();
            self.hold_row(row, offset);
        }
    }

    /// Takes in that a row in view says something else, which made it higher or less high. Whoever opened something in it reads
    /// that, so the view stays where it is.
    pub(super) fn has_turned(&mut self, is_higher: bool) {
        if !self.tended.is_on || !self.follows {
            return;
        }
        if is_higher {
            self.hold();
        }
        self.tended.has_shrunk = !is_higher;
    }

    /// Follows the end again where closing something has brought the view back there. It waits as after a press, which may have
    /// closed it.
    pub(super) fn look_for_end(&mut self) {
        let has_shrunk = std::mem::take(&mut self.tended.has_shrunk);
        let is_free = self.anchor != Anchor::End && self.tended.pause.is_none();
        if has_shrunk && is_free && self.length() > 0.0 && self.is_at_end() {
            self.tended.pause = Some(Pause::Until(self.tended.now + AGAIN));
        }
    }
}
