//! [`Heights`]: the loudest sample of each hundredth of a second, in one byte, and of each 64 of those. A [`Reader`] works them
//! out of the samples.

use std::ops::Range;
use std::time::Duration;

use crate::{Fault, LONGEST_DRAWN, Shape};

/// How many heights a second has.
const RATE: u64 = 100;
/// How long each stands for, in nanoseconds.
const EACH: u128 = 1_000_000_000 / RATE as u128;
/// How many of them one of the coarser ones holds, so that a long stretch is looked through in a 64th of the time.
const GROUP: usize = 64;
/// Of how many heights that aren't silent one is louder than the loudness that the sound is shown by: a click or a door may be
/// far over all else, and lasts a few hundredths. One is silent whose byte is 0: its loudest is under a 260,000th of the
/// loudest there can be, which no sample of 16 bits is but 0.
const RARE: u64 = 100;
/// By how much a quiet sound is lifted at the most, so that the noise of a silent recording doesn't look like speech.
const LIFTED: f32 = 8.0;
/// After how many heights a sound that is still read is shown by those: ten minutes, which a slow decoder reads in a second or two.
const BEGINNING: usize = 60_000;

/// Works out how loud a sound is, a piece at a time.
#[derive(Debug)]
pub(super) struct Reader {
    shape: Shape,
    /// How many frames were taken in, wherever they said that they belong.
    taken: u64,
}

impl Reader {
    pub fn new(shape: Shape) -> Self {
        Self { shape, taken: 0 }
    }

    /// The heights of these samples, which begin at this frame, and the place of the first.
    ///
    /// Fails for what is past [`LONGEST_DRAWN`], and for more than that in all: a file may say of every piece that it is the
    /// first.
    pub fn take(&mut self, at: u64, samples: &[f32]) -> Result<(usize, Vec<u8>), Fault> {
        let channels = self.shape.channels();
        let count = u64::try_from(samples.len() / channels).unwrap_or(u64::MAX);
        self.taken = self.taken.saturating_add(count);
        let most = self.shape.frames(LONGEST_DRAWN);
        if self.taken.max(at.saturating_add(count)) > most {
            return Err(Fault::TooLong);
        }
        let rate = u64::from(self.shape.rate());
        let first = usize::try_from(at * RATE / rate).unwrap_or(usize::MAX);
        let (mut at, mut rest) = (at, samples);
        let mut heights = Vec::new();
        while rest.len() >= channels {
            let next = ((at * RATE / rate + 1) * rate).div_ceil(RATE);
            let frames = usize::try_from(next - at).unwrap_or(usize::MAX);
            let (these, after) = rest.split_at(rest.len().min(frames.saturating_mul(channels)));
            heights.push(byte(these));
            (at, rest) = (next, after);
        }
        Ok((first, heights))
    }
}

/// What is known of a sound's loudness, from its beginning on.
#[derive(Debug)]
pub(super) struct Heights {
    fine: Vec<u8>,
    coarse: Vec<u8>,
    /// How many of the fine ones are of each height.
    counts: [u32; 256],
    /// What the beginning said of the scale, once that was read.
    early: Option<f32>,
}

impl Heights {
    /// None yet, with the room for all of [`LONGEST_DRAWN`]: it never moves as it grows, which would take a while. The system
    /// gives a program the memory itself only as it is written to.
    pub fn new() -> Self {
        let most = (LONGEST_DRAWN.as_nanos() / EACH) as usize;
        Self {
            fine: Vec::with_capacity(most),
            coarse: Vec::with_capacity(most.div_ceil(GROUP)),
            counts: [0; 256],
            early: None,
        }
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.fine.len()
    }

    /// Takes these in from this place on, which is no further than there are any: the louder counts where there is one.
    pub fn put(&mut self, from: usize, heights: &[u8]) {
        for (place, &height) in (from..).zip(heights) {
            let before = self.fine.get(place).copied();
            if let Some(before) = before {
                self.counts[usize::from(before)] -= 1;
            }
            self.counts[usize::from(height.max(before.unwrap_or(0)))] += 1;
            for (known, place) in [(&mut self.fine, place), (&mut self.coarse, place / GROUP)] {
                match known.get_mut(place) {
                    Some(known) => *known = height.max(*known),
                    None => known.push(height),
                }
            }
            if self.early.is_none() && self.fine.len() >= BEGINNING {
                self.early = Some(self.scale_so_far());
            }
        }
    }

    /// How many of them are known for good. The last one may still rise, until the end.
    fn firm(&self, is_over: bool) -> usize {
        self.fine.len().saturating_sub(usize::from(!is_over))
    }

    /// Up to where that is.
    pub fn until(&self, is_over: bool) -> Duration {
        let firm = u64::try_from(self.firm(is_over)).unwrap_or(u64::MAX);
        Duration::from_millis(firm.saturating_mul(1_000 / RATE))
    }

    /// The loudest of a stretch, in nanoseconds from the beginning, or `None` while not all of it is known.
    pub fn loudest(&self, stretch: Range<u128>, is_over: bool) -> Option<f32> {
        let place = |at: u128| usize::try_from(at).unwrap_or(usize::MAX);
        // Each hundredth belongs to the stretch that it begins in, so that none is in two and none is left out. A stretch
        // that none begins in has the one that it lies in.
        let mut from = place(stretch.start.div_ceil(EACH));
        let mut to = place(stretch.end.div_ceil(EACH));
        if to <= from {
            from = place(stretch.start / EACH);
            to = from.saturating_add(1);
        }
        let firm = self.firm(is_over);
        if from >= firm || (to > firm && !is_over) {
            return None;
        }
        let height = f32::from(self.highest(from..to.min(firm))) / 255.0;
        Some(height * height)
    }

    /// What to multiply each by, so that the sound's own loud places are as high as there is room.
    pub fn scale(&self, is_over: bool) -> Option<f32> {
        if is_over {
            Some(self.scale_so_far())
        } else {
            self.early
        }
    }

    fn scale_so_far(&self) -> f32 {
        let heard = self.counts[1..].iter().map(|&count| u64::from(count));
        let mut louder = (heard.sum::<u64>() / RARE).max(1);
        let loud = (1..=255_u8).rev().find(|&height| {
            let count = u64::from(self.counts[usize::from(height)]);
            let is_it = count > louder;
            louder = louder.saturating_sub(count);
            is_it
        });
        let loud = f32::from(loud.unwrap_or(255)) / 255.0;
        (loud * loud).recip().min(LIFTED)
    }

    fn highest(&self, places: Range<usize>) -> u8 {
        let top = |heights: &[u8]| heights.iter().fold(0, |top: u8, &height| top.max(height));
        let groups = places.start.div_ceil(GROUP)..places.end / GROUP;
        if groups.is_empty() {
            return top(&self.fine[places]);
        }
        let before = top(&self.fine[places.start..groups.start * GROUP]);
        let after = top(&self.fine[groups.end * GROUP..places.end]);
        before.max(after).max(top(&self.coarse[groups]))
    }
}

/// The root of the loudest, so that a byte tells quiet sounds apart too: a hundredth of the loudest is 26 of 255, where it
/// would be 3 by itself.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is from 0 to 255"
)]
fn byte(samples: &[f32]) -> u8 {
    // What is no number is never the louder one.
    let loudest = samples
        .iter()
        .fold(0.0_f32, |top, sample| top.max(sample.abs()));
    (loudest.min(1.0).sqrt() * 255.0).round() as u8
}
