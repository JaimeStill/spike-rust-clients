//! [`Source`]: where samples come from, this crate's own [`Decoder`](crate::Decoder) or somebody else's.

use std::time::Duration;

use crate::{Fault, Shape};

/// What gives samples, piece by piece, from the place it was last sent to.
///
/// Every answer carries the number of the seek that it is for, zero before the first. The player drops what answers an
/// earlier one, so a source may be late without harm.
pub trait Source: Send {
    /// How its samples lie. It doesn't change.
    fn shape(&self) -> Shape;

    /// How long the whole is, as far as it is known. The player corrects it where the end comes elsewhere.
    fn length(&self) -> Option<Duration>;

    /// Go on from this place: from now on [`read`](Self::read) answers this number. It may return before it is there.
    ///
    /// Both this and [`read`](Self::read) are called on a thread that is the source's alone, and each has
    /// [`SLOWEST`](crate::SLOWEST) to return in.
    fn seek(&mut self, number: u32, to: Duration) -> Result<(), Fault>;

    /// The next piece. One that comes from elsewhere may be waited for, a tenth of a second at the most, since a seek waits
    /// for this to return. Then it is [`Read::Later`], and this is asked again within milliseconds.
    fn read(&mut self) -> Result<Read, Fault>;
}

/// What a [`Source`] had to give.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    /// Some samples.
    Piece(Piece),
    /// There is no more, as an answer to the seek of this number.
    End {
        /// The seek that this answers.
        number: u32,
        /// The place of the end, in frames, where the source came by it. `None` leaves the length as it was told.
        at: Option<u64>,
    },
    /// Nothing yet.
    Later,
}

/// Some samples, and where they belong.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The seek that this answers.
    pub number: u32,
    /// The place of its first frame, counted in frames from the beginning.
    pub at: u64,
    /// The samples, a frame's channels side by side. What isn't a whole frame at the end is dropped.
    pub samples: Vec<f32>,
}
