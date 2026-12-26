//! Sound.
mod decoder;
mod desk;
mod fault;
mod gain;
mod laid;
mod output;
mod player;
#[cfg(target_os = "linux")]
mod pulse;
mod shape;
mod source;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod system;
pub mod transport;

pub use decoder::Decoder;
pub use desk::{Ear, Now};
pub use fault::Fault;
pub use output::{Output, Speaker};
pub use player::Player;
#[cfg(target_os = "linux")]
pub use pulse::System;
pub use shape::Shape;
pub use source::{Piece, Read, Source};
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use system::System;

/// The longest file that is opened, in bytes: 1 GB.
pub const LONGEST: u64 = 1_000_000_000;

/// Whether a sound plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// It stands at its place.
    Paused,
    /// It plays, or is about to within milliseconds.
    Playing,
    /// It was heard to its end, and stands there.
    Ended,
    /// It stopped at its place, by this fault.
    Failed(Fault),
}

/// What a player tells of its own accord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The last of it was heard.
    Ended,
    /// It stopped.
    Failed(Fault),
}
