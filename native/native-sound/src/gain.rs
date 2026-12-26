//! [`Gain`]: the volume, as a factor on the samples.

use crate::Shape;

/// How long a change of the volume takes, as a share of a second: a step would be heard as a click.
const SMOOTH: f32 = 100.0;

/// The volume that is asked for, and the one that the last sample had.
#[derive(Debug)]
pub(crate) struct Gain {
    to: f32,
    now: Option<f32>,
}

impl Default for Gain {
    fn default() -> Self {
        Self { to: 1.0, now: None }
    }
}

impl Gain {
    pub fn set(&mut self, to: f32) {
        self.to = to;
    }

    /// Makes these samples as loud as was asked, moving there within a hundredth of a second. What a file holds that is no
    /// number, or louder than the loudest, is made silent or cut, before it comes to an ear.
    pub fn apply(&mut self, samples: &mut [f32], shape: Shape) {
        // No rate that is played is past what an f32 holds whole.
        #[expect(clippy::cast_precision_loss, reason = "the fastest rate is 384,000")]
        let step = SMOOTH / shape.rate() as f32;
        let mut now = self.now.unwrap_or(self.to);
        for frame in samples.chunks_mut(shape.channels()) {
            now += (self.to - now).clamp(-step, step);
            for sample in frame {
                let whole = if sample.is_finite() { *sample } else { 0.0 };
                *sample = whole.clamp(-1.0, 1.0) * now;
            }
        }
        self.now = Some(now);
    }
}
