//! [`Mix`]: many channels into two.

use symphonia::core::audio::{Channels, Position};

/// How much of each channel goes to the left and to the right. One or two channels are left as they are.
#[derive(Debug)]
pub(super) struct Mix {
    parts: Vec<(f32, f32)>,
}

/// What a channel in the middle gives to either side: half its power, by ITU-R BS.775.
const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

impl Mix {
    pub fn new(channels: &Channels) -> Self {
        let count = channels.count();
        let mut parts: Vec<_> = match channels {
            // Side by side they lie in the order of their positions.
            Channels::Positioned(at) => at.iter().map(part).collect(),
            _ => vec![(HALF, HALF); count],
        };
        parts.resize(count, (HALF, HALF));
        // So that the loudest of all at once is no louder than one may be.
        let sum = |side: fn(&(f32, f32)) -> f32| parts.iter().map(side).sum::<f32>();
        let most = sum(|part| part.0).max(sum(|part| part.1)).max(1.0);
        for part in &mut parts {
            *part = (part.0 / most, part.1 / most);
        }
        Self { parts }
    }

    pub fn channels(&self) -> usize {
        self.parts.len()
    }

    pub fn apply(&self, samples: &mut Vec<f32>) {
        let count = self.parts.len();
        if count <= 2 {
            return;
        }
        let frames = samples.len() / count;
        for frame in 0..frames {
            let (mut left, mut right) = (0.0, 0.0);
            for (channel, part) in self.parts.iter().enumerate() {
                let sample = samples[frame * count + channel];
                left += sample * part.0;
                right += sample * part.1;
            }
            // Never past what is still to be read, since two are fewer than there were.
            samples[frame * 2] = left;
            samples[frame * 2 + 1] = right;
        }
        samples.truncate(frames * 2);
    }
}

fn part(at: Position) -> (f32, f32) {
    match at {
        Position::FRONT_LEFT => (1.0, 0.0),
        Position::FRONT_RIGHT => (0.0, 1.0),
        Position::REAR_LEFT | Position::SIDE_LEFT | Position::FRONT_LEFT_CENTER => (HALF, 0.0),
        Position::REAR_RIGHT | Position::SIDE_RIGHT | Position::FRONT_RIGHT_CENTER => (0.0, HALF),
        // What shakes the floor isn't for a pair of loudspeakers.
        Position::LFE1 | Position::LFE2 => (0.0, 0.0),
        _ => (HALF, HALF),
    }
}
