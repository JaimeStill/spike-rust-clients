//! [`Fit`]: samples of one rate as samples of another, for a device that runs at its own.

use crate::Shape;

/// How many samples on either side of a place are looked at: the more, the sharper the edge at the highest tones.
const REACH: usize = 32;
/// How finely the table tells the places between two samples; between its lines it is read as a straight line.
const LINES: usize = 512;
/// The highest tone that is kept, as a share of the highest there can be. What is above it fades, or it would be folded
/// back as another tone.
const KEPT: f64 = 0.94;
/// The shape of the window, by which what should be silent lies 100 dB down: Kaiser's beta.
const BETA: f64 = 10.0;

/// Converts sound from one rate to another by a windowed sinc, the textbook's way (J. O. Smith, *Digital Audio Resampling
/// Home Page*). Its first sample out is at the place of the first in, so no delay is added.
#[derive(Debug)]
pub struct Fit {
    from: u64,
    to: u64,
    channels: usize,
    reach: usize,
    /// The factors, a line for each place between two samples.
    table: Vec<f32>,
    /// What came in and is still looked at. The frames before the first are silent.
    held: Vec<f32>,
    /// The frame in `held` at or before the next one out, and how far past it that is, in parts of `to`.
    at: usize,
    past: u64,
}

impl Fit {
    /// From this shape to a rate, on as many channels. `None` for a rate that isn't played.
    pub fn new(from: Shape, to: u32) -> Option<Self> {
        let to = Shape::RATES.contains(&to).then_some(to)?;
        // Towards a lower rate, each sample out stands for more of those that come in.
        let squeeze = (f64::from(to) / f64::from(from.rate())).min(1.0);
        let reach = (whole(REACH) / squeeze).ceil();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the rates' limits keep it within some twelve thousand"
        )]
        let reach = reach as usize;
        Some(Self {
            from: u64::from(from.rate()),
            to: u64::from(to),
            channels: from.channels(),
            reach,
            table: table(reach, squeeze * KEPT),
            held: vec![0.0; (reach - 1) * from.channels()],
            at: reach - 1,
            past: 0,
        })
    }

    /// Takes these frames, and adds to `out` those that can be told from what came so far.
    pub fn push(&mut self, frames: &[f32], out: &mut Vec<f32>) {
        self.held.extend_from_slice(frames);
        let count = self.held.len() / self.channels;
        while self.at + self.reach < count {
            self.one(out);
            self.past += self.from;
            let steps = self.past / self.to;
            self.past %= self.to;
            self.at += usize::try_from(steps).unwrap_or(usize::MAX);
        }
        // What lies before the reach of the next one out is done with.
        let done = (self.at + 1 - self.reach).min(count);
        self.held.drain(..done * self.channels);
        self.at -= done;
    }

    /// Adds the last frames to `out`, those near the end of what came, and forgets everything.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        let silence = vec![0.0; self.reach * self.channels];
        self.push(&silence, out);
        self.reset();
    }

    /// Forgets what came, as before a sound that doesn't follow on.
    pub fn reset(&mut self) {
        self.held.clear();
        self.held.resize((self.reach - 1) * self.channels, 0.0);
        self.at = self.reach - 1;
        self.past = 0;
    }

    fn one(&self, out: &mut Vec<f32>) {
        let place = whole(self.past) / whole(self.to) * whole(LINES);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is from 0 to LINES"
        )]
        let line = (place as usize).min(LINES - 1);
        #[expect(clippy::cast_possible_truncation, reason = "it is less than one")]
        let part = (place - whole(line)) as f32;
        let width = 2 * self.reach;
        let near = &self.table[line * width..][..width];
        let next = &self.table[(line + 1) * width..][..width];
        let first = (self.at + 1 - self.reach) * self.channels;
        let held = &self.held[first..][..width * self.channels];
        for channel in 0..self.channels {
            let samples = held[channel..].iter().step_by(self.channels);
            let factors = near.iter().zip(next).map(|(a, b)| a + (b - a) * part);
            out.push(samples.zip(factors).map(|(sample, by)| sample * by).sum());
        }
    }
}

/// A count as a number to reckon with: each here is far below what it holds whole.
#[expect(
    clippy::cast_precision_loss,
    reason = "rates and reaches are below 2^20"
)]
fn whole<T: TryInto<u64>>(count: T) -> f64 {
    count.try_into().unwrap_or(0) as f64
}

/// For each place between two samples, the factors of those within reach on either side, which add up to one, so that no
/// tone comes from the table's own unevenness.
fn table(reach: usize, kept: f64) -> Vec<f32> {
    let mut table = Vec::with_capacity((LINES + 1) * 2 * reach);
    for line in 0..=LINES {
        let past = whole(line) / whole(LINES);
        let factors: Vec<f64> = (0..2 * reach)
            .map(|index| {
                let away = whole(index) - whole(reach - 1) - past;
                let turn = std::f64::consts::PI * away * kept;
                let sinc = if turn.abs() < 1e-9 {
                    1.0
                } else {
                    turn.sin() / turn
                };
                let share = away / whole(reach);
                sinc * bessel(BETA * (1.0 - share * share).max(0.0).sqrt())
            })
            .collect();
        let sum: f64 = factors.iter().sum();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a sample has no finer steps"
        )]
        table.extend(factors.iter().map(|factor| (factor / sum) as f32));
    }
    table
}

/// The modified Bessel function of the first kind and order zero, by its series, which Kaiser's window is made of.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for step in 1..40 {
        term *= (x / 2.0 / f64::from(step)).powi(2);
        sum += term;
    }
    sum
}
