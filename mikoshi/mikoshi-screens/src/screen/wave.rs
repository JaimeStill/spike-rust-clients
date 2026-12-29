//! What there is to see of a sound in the item that shows: its wave, in the place where a video has its picture, and the shape
//! of all of it on the bar of its player.
//!
//! Both are asked for by the place that is heard. They stand still in a pause, but for what is still being read of the file.

use super::recording::in_card;
use super::{Id, Screen};
use crate::Feed;
use mikoshi_domain::content::recording::{Envelope, Progress, Recording, State as Stands};
use mikoshi_state::state::State;
use native_components::{Theme, Wave, wave};
use native_surface::Rect;
use native_view::Ui;
use std::time::Duration;

/// How high the place of the wave is at the most, in em and as a share of how wide it is. A sound has no shape of its own.
const HIGH: (f32, f32) = (26.0, 0.9);
/// How soon a frame shows what has been read meanwhile of a sound that is paused.
const READ: Duration = Duration::from_millis(100);

/// How loud a sound is in so many stretches, by seconds as a component counts, and beside its own loud places: the volume says how
/// loud it is, and its shape where something is. The wave and the bar both ask here, so they show it alike.
pub(super) fn loudest(envelope: &Envelope, from: f64, each: f64, count: usize) -> Vec<Option<f32>> {
    let time = |seconds| Duration::try_from_secs_f64(seconds).unwrap_or_default();
    let Some(scale) = envelope.scale() else {
        return vec![None; count];
    };
    let heights = envelope.loudest(time(from), time(each), count);
    let scaled = |height: Option<f32>| Some((height? * scale).min(1.0));
    heights.into_iter().map(scaled).collect()
}

/// How much there is of the shape of the sound that is open, which the card and the bar both go by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shape {
    /// None: no sound is open, or it couldn't be read to its end, one that is longer than is read among them. What was read of it
    /// before that isn't shown, since the rest would look for good as if it were still to come.
    #[default]
    None,
    /// What has been read so far, and more is to come.
    Part,
    /// All of it.
    Whole,
}

impl Shape {
    /// That of this one, as another thread has read it by now.
    pub(super) fn of(recording: &Recording) -> Self {
        match recording.envelope().map(|it| it.known().progress) {
            None | Some(Progress::Stopped(_)) => Self::None,
            Some(Progress::Reading) => Self::Part,
            Some(Progress::Whole) => Self::Whole,
        }
    }

    /// What tells it, of the sound that is open.
    pub(super) fn told(self, state: &State) -> Option<&Envelope> {
        let envelope = state.recording().and_then(Recording::envelope);
        envelope.filter(|_| self != Self::None)
    }
}

impl<F: Feed> Screen<F> {
    /// Whether the wave has the place in the card, where the words stood that say what it is.
    pub(super) fn has_wave(&self) -> bool {
        self.shape != Shape::None
    }

    /// How high the place of the wave is in its card, which is so wide inside, and of which so much shows at once. It is so before
    /// the sound is fetched, and where there is no wave, so that nothing moves as one comes.
    pub(super) fn wave_height(&self, theme: &Theme, wide: f32, room: f32) -> Option<f32> {
        let has = self.is_recording() && !self.is_video();
        has.then(|| {
            in_card(theme, room)
                .min(theme.em(HIGH.0))
                .min(wide * HIGH.1)
                .round()
        })
    }

    /// Shows the wave, where there is one.
    pub(super) fn show_wave(&self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        self.await_shape(ui, place);
        let (Some(envelope), Some(now)) = (self.shape.told(self.feed.state()), &self.stands) else {
            return;
        };
        let told = Wave {
            at: now.place.as_secs_f64(),
            length: self.length(now).map(|it| it.as_secs_f64()),
            plays: now.state == Stands::Playing && !now.is_waiting,
            is_still: self.wants_less_motion,
            loudness: &|from, each, count| loudest(envelope, from, each, count),
        };
        wave(ui, theme, &told, place);
    }

    /// Asks for a frame that shows more of a sound that was still read as this frame began, and for none after that.
    pub(super) fn await_shape(&self, ui: &mut Ui<'_, Id>, place: Rect) {
        if self.shape == Shape::Part && ui.shows(place) {
            ui.backend.wake_after(READ);
        }
    }
}
