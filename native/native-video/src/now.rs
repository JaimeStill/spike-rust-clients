//! [`Now`]: what is to be shown of a video at this moment.

use std::sync::Arc;
use std::time::Duration;

use native_sound::Fault;

use crate::{Frame, Missing, Trouble};

/// What is to be seen of a video now.
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    /// Whether it plays.
    pub state: State,
    /// The place that is heard, or shown where nothing is.
    pub place: Duration,
    /// The length, where it is known. The end corrects one that the file told wrong.
    pub length: Option<Duration>,
    /// From 0 to 1.
    pub volume: f32,
    /// Whether it plays in name alone, since its helper has given nothing for a second.
    pub is_waiting: bool,
    /// The picture for this place. It stays until the next one: after a seek, at the end, and after a failure.
    pub frame: Option<Arc<Frame>>,
    /// How long until the next picture is due, while it plays and where that is known. Where it isn't, `wake` is called.
    pub next: Option<Duration>,
    /// Whether its picture is shown.
    pub picture: Picture,
    /// Whether its sound is heard.
    pub sound: Sound,
}

/// Whether a video plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It stands at its place.
    Paused,
    /// It plays, or is about to within milliseconds.
    Playing,
    /// It was shown to its end, and stands there.
    Ended,
    /// It stopped at its place, for good: to try again is to open it again.
    Failed(Trouble),
}

/// What there is of a video's picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// It is shown.
    Plays,
    /// The file has none.
    None,
    /// Nothing here decodes it. The sound plays alone.
    NoDecoder(Missing),
}

/// What there is of a video's sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    /// It is heard, and the picture follows it.
    Plays,
    /// The file has none.
    None,
    /// Nothing here decodes it. The picture plays alone.
    NoDecoder(Missing),
    /// Nothing plays it, or nothing does any more. The picture goes on alone.
    Silent(Fault),
}
