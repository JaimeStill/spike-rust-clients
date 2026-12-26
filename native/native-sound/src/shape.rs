//! [`Shape`]: how many samples a second a sound has, and on how many channels; and its frames as time.

use std::time::Duration;

/// How a sound's samples lie: so many frames a second, each of one sample for each channel, side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    rate: u32,
    channels: u8,
}

impl Shape {
    /// The slowest and the fastest rate that is played. The upper one is the sound server's own.
    pub const RATES: std::ops::RangeInclusive<u32> = 1_000..=384_000;

    /// `None` for a rate outside [`RATES`](Self::RATES), or for more than two channels: what has more is mixed to two
    /// before it is played.
    pub fn new(rate: u32, channels: u8) -> Option<Self> {
        (Self::RATES.contains(&rate) && matches!(channels, 1 | 2))
            .then_some(Self { rate, channels })
    }

    /// Frames a second.
    pub fn rate(self) -> u32 {
        self.rate
    }

    /// One, or two.
    pub fn channels(self) -> usize {
        usize::from(self.channels)
    }

    /// How long so many frames last.
    pub fn time(self, frames: u64) -> Duration {
        let rate = u64::from(self.rate);
        let nanos = u128::from(frames % rate) * 1_000_000_000 / u128::from(rate);
        Duration::new(frames / rate, u32::try_from(nanos).unwrap_or(0))
    }

    /// How many frames have begun by a time, so that `frames(time(n))` is `n`.
    pub fn frames(self, time: Duration) -> u64 {
        let frames = (time.as_nanos() * u128::from(self.rate)).div_ceil(1_000_000_000);
        u64::try_from(frames).unwrap_or(u64::MAX)
    }
}
