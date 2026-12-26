//! How a list of controls follows its end, as a log that is watched does. Whether it does is the person's choice, which only their
//! own movement changes: going to the end turns it on, and going up turns it off. A press, and what stands open, only pause it. A
//! conversation has a rule of its own, by what is selected in it, and none of this.

use super::{Anchor, List, Row};
use native_interaction::AGAIN;
use native_surface::Point;
use std::hash::Hash;
use std::time::Duration;

/// It owns the choice and what pauses it. The [`Anchor`] is the end's while it follows and nothing pauses that.
#[derive(Debug, Default)]
pub(super) struct Tended {
    /// Whether the list follows its end by this rule.
    pub is_on: bool,
    /// The time of the frame, in seconds.
    pub now: f64,
    /// Whether the person has chosen to follow.
    pub is_chosen: bool,
    /// How many rows stand open, and how many did as they chose that last, which pause nothing.
    opened: usize,
    passed: usize,
    press: Option<Press>,
}

/// Until when the rows stand still, so that what a person presses is what they saw.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    /// Until they let go.
    Down,
    /// Until this time, when no second press of a double click can come any more.
    Until(f64),
}

impl Tended {
    pub(super) fn new(is_chosen: bool) -> Self {
        Self {
            is_chosen,
            ..Self::default()
        }
    }

    /// Whether something that was opened since the person chose to follow stands open, which they read.
    fn has_opened(&self) -> bool {
        self.opened > self.passed
    }

    fn is_paused(&self) -> bool {
        let is_pressed = match self.press {
            Some(Press::Down) => true,
            Some(Press::Until(time)) => self.now <= time,
            None => false,
        };
        is_pressed || self.has_opened()
    }

    fn choose(&mut self, follows: bool) {
        self.is_chosen = follows;
        if follows {
            self.passed = self.opened;
        }
    }
}

impl<K: Clone + PartialEq + Hash, T: super::Lines> List<K, T> {
    /// Holds on to the row under a place in the window, or to the last above it.
    pub(super) fn hold_under(&mut self, at: Point) {
        let y = self.distance(at.y);
        let above = |row: &Row<K, T>| row.top + f64::from(row.height) <= y;
        let row = self.rows.partition_point(above);
        self.hold_row(row.min(self.rows.len().saturating_sub(1)), self.offset);
    }

    /// Has the row that is pressed stay under the pointer, where the list follows.
    pub(super) fn begin_press(&mut self, at: Point) {
        if self.tended.is_chosen {
            self.tended.press = Some(Press::Down);
            self.hold_under(at);
        }
    }

    /// Notes that the button is up.
    pub(super) fn end_press(&mut self) {
        if self.tended.press == Some(Press::Down) {
            self.tended.press = Some(Press::Until(self.tended.now + AGAIN));
        }
    }

    /// Takes in how many rows stand open now, before those that there are now are taken over. It stays where it is while something pauses it, and else goes on
    /// to the end, unless the person `acts` in this frame: what they do, they do to what they saw.
    ///
    /// What closes is held as after a press, which may have closed it.
    pub(super) fn tend(&mut self, opened: usize, acts: bool) {
        let own = &mut self.tended;
        let had_opened = own.has_opened();
        (own.opened, own.passed) = (opened, own.passed.min(opened));
        if had_opened && !own.has_opened() && own.press != Some(Press::Down) {
            own.press = Some(Press::Until(own.now + AGAIN));
        }
        if !own.is_chosen {
            return;
        }
        if own.is_paused() {
            if self.anchor == Anchor::End {
                self.hold_at(self.offset);
            }
        } else if !acts {
            own.press = None;
            self.anchor = Anchor::End;
        }
    }

    /// In how long it goes back to the end by itself.
    pub(super) fn goes_on_in(&self) -> Option<Duration> {
        let own = &self.tended;
        let Some(Press::Until(time)) = own.press.filter(|_| own.is_chosen && !own.has_opened())
        else {
            return None;
        };
        // A little more than that, so that the time is past then.
        let left = (time - own.now).max(0.0) + 0.001;
        Some(Duration::from_secs_f64(left))
    }

    /// Takes the view to an offset that the person goes to, and takes in what they choose by that.
    pub(super) fn go(&mut self, offset: f64) {
        if offset >= self.length() - 1.0 {
            self.tended.choose(true);
        } else if offset < self.anchored() {
            self.tended.choose(false);
        }
        if self.tended.is_chosen && !self.tended.is_paused() {
            self.anchor = Anchor::End;
        } else {
            self.hold_at(offset.clamp(0.0, self.length()));
        }
    }

    /// Brings a row into view that the person went to with the keyboard, by the offset that shows it. The last one is the end,
    /// however high it is.
    pub(super) fn go_to(&mut self, row: usize, offset: f64) {
        let offset = offset.clamp(0.0, self.length());
        let moves = (offset - self.offset).abs() >= 1.0;
        if row + 1 == self.rows.len() {
            self.go(self.length());
        } else if moves {
            self.go(offset);
            if self.anchor != Anchor::End {
                self.hold_row(row, offset);
            }
        }
    }
}
