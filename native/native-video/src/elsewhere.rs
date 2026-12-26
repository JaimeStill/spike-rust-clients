//! [`Video`] where nothing plays one yet: macOS and Windows.

use std::convert::Infallible;
use std::fs::File;
use std::time::Duration;

use native_sound::Speaker;

use crate::{Helper, Now, Trouble};

/// A video that is open. There is none on this system.
#[derive(Debug)]
pub struct Video(Infallible);

impl Video {
    /// Answers [`Trouble::NotHere`].
    pub fn open(
        _: &Helper,
        _: File,
        _: impl Speaker + 'static,
        _: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, Trouble> {
        Err(Trouble::NotHere)
    }

    /// Plays on from the place, or from the beginning after the end.
    pub fn play(&mut self) {
        match self.0 {}
    }

    /// Stops here.
    pub fn pause(&mut self) {
        match self.0 {}
    }

    /// Goes to a place, playing or paused as it was; past the end is the end.
    pub fn seek(&mut self, _: Duration) {
        match self.0 {}
    }

    /// How loud, from 0 to 1.
    pub fn volume(&mut self, _: f32) {
        match self.0 {}
    }

    /// What there is to see now.
    pub fn now(&mut self) -> Now {
        match self.0 {}
    }
}
