//! Whether a person presses, anywhere in the window, and for how long what they press has to stay where it is.

use crate::focus::gets_about;
use native_interface::{Kind, Press};
use native_surface::{DOUBLE_CLICK, Event, Input};
use std::time::Duration;

/// How a press stands as a frame begins.
///
/// It is the one owner of how long a press lasts: as long as the button or the finger is down, and after that for as long as
/// the second press of a double click can come. Whatever would move something under it waits for the end of that, and asks
/// here. A press ends where the pointer lets go, in the window or out of it, and where that can't be known any more. No second one
/// comes once the person gets about by the keyboard, by a letter that stands for an arrow too: they have left the pointer. A key
/// that they held all along says no such thing.
///
/// It doesn't know what is pressed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pressing {
    is_down: bool,
    /// When it last was, and what time it is, in seconds.
    last: Option<f64>,
    now: f64,
}

impl Pressing {
    /// Takes in what happened since the last frame, on whose page letters stood [for arrows](Kind::steered) or didn't, where
    /// the focus was.
    pub(crate) fn note(&mut self, input: &Input, steers: bool) {
        let leaves = |press: &Press| {
            let arrow = Kind::<()>::Inert.steered(*press);
            !press.repeated && gets_about(if steers { &arrow } else { press })
        };
        self.now = input.time;
        if self.is_down {
            self.last = Some(input.time);
        }
        for event in &input.events {
            match event {
                Event::Down { .. } => (self.is_down, self.last) = (true, Some(input.time)),
                Event::Up(_) | Event::Lost => self.is_down = false,
                Event::Tab { .. } if !self.is_down => self.last = None,
                Event::Key(press) if !self.is_down && leaves(press) => {
                    self.last = None;
                }
                _ => {}
            }
        }
        // It may have ended where we weren't told.
        self.is_down &= input.held;
    }

    /// Whether what is pressed has to stay as it is.
    pub fn is_on(&self) -> bool {
        self.is_down || self.left().is_some()
    }

    /// In how long that ends: `None` where nothing is pressed, and while the button is down, whose end is told.
    pub fn left(&self) -> Option<Duration> {
        self.left_since(self.last.filter(|_| !self.is_down)?)
    }

    /// In how long what came at `since`, in the window's seconds, will have stood for as long as a second press can come after
    /// a first, so that a press is meant for it, and not for what stood there before. `None` where it has.
    pub fn left_since(&self, since: f64) -> Option<Duration> {
        let left = since + DOUBLE_CLICK - self.now;
        // A little more than that, so that the time is past then.
        (left >= 0.0).then(|| Duration::from_secs_f64(left + 0.001))
    }
}
