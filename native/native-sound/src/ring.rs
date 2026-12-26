//! [`Ring`]: samples on their way to a device that may never wait for them. It is what `system` plays by on macOS and
//! Windows, and is built for its tests on every system.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::Shape;

/// How much sound lies ready for the device: long enough for a busy machine, and short enough for a volume to be heard at
/// once. The player looks ten times a second, so it is twice that and a little.
const AHEAD: Duration = Duration::from_millis(250);

/// Samples on their way from the player's thread to the device's, each a cell of its own that either side writes or reads
/// whole. Places are counted from the opening on and never go back; a cell is a place's rest by the length.
pub(crate) struct Ring {
    cells: Vec<AtomicU32>,
    shape: Shape,
    channels: usize,
    /// The frame that is taken next, which the device's thread moves, and the one that is put next, which the player's does.
    head: AtomicU64,
    tail: AtomicU64,
    /// Frames before this one are dropped: the player's thread set it when it was emptied.
    from: AtomicU64,
    runs: AtomicBool,
    /// The frame that the device was last given first, when it was given, and how long after that it is heard. The device's
    /// thread only tries this lock, and leaves the news out where it is held.
    last: Mutex<Option<(u64, Instant, Duration)>>,
}

impl Ring {
    pub fn new(shape: Shape) -> Self {
        let frames = usize::try_from(shape.frames(AHEAD)).unwrap_or(1).max(1);
        Self {
            cells: (0..frames * shape.channels())
                .map(|_| AtomicU32::new(0))
                .collect(),
            shape,
            channels: shape.channels(),
            head: AtomicU64::new(0),
            tail: AtomicU64::new(0),
            from: AtomicU64::new(0),
            runs: AtomicBool::new(false),
            last: Mutex::new(None),
        }
    }

    fn frames(&self) -> u64 {
        u64::try_from(self.cells.len() / self.channels).unwrap_or(1)
    }

    fn cell(&self, frame: u64, channel: usize) -> &AtomicU32 {
        let frame = usize::try_from(frame % self.frames()).unwrap_or(0);
        &self.cells[frame * self.channels + channel]
    }

    /// The frame that is taken next, those that are dropped left out.
    fn next(&self) -> u64 {
        let from = self.from.load(Ordering::Acquire);
        self.head.load(Ordering::Acquire).max(from)
    }

    /// How many frames more it holds.
    pub fn room(&self) -> u64 {
        let held = self
            .tail
            .load(Ordering::Acquire)
            .saturating_sub(self.next());
        self.frames().saturating_sub(held)
    }

    /// Lets the device have what is held, or silence.
    pub fn run(&self, runs: bool) {
        self.runs.store(runs, Ordering::Release);
    }

    /// Drops what is held, and gives the frame that is put next. A device that is just taking some may hear a mixture of old
    /// and new for as long as that lasts.
    pub fn empty(&self) -> u64 {
        let next = self.put_so_far();
        self.from.store(next, Ordering::Release);
        next
    }

    /// How many frames were put in.
    pub fn put_so_far(&self) -> u64 {
        self.tail.load(Ordering::Acquire)
    }

    /// Puts frames in, of which there are no more than there is [`room`](Self::room) for.
    pub fn put(&self, samples: &[f32]) {
        let mut tail = self.tail.load(Ordering::Relaxed);
        for frame in samples.chunks_exact(self.channels) {
            for (channel, sample) in frame.iter().enumerate() {
                self.cell(tail, channel)
                    .store(sample.to_bits(), Ordering::Relaxed);
            }
            tail += 1;
        }
        self.tail.store(tail, Ordering::Release);
    }

    /// Gives the device what it asks for, and silence where there is nothing. It neither waits nor allocates.
    pub fn fill(&self, to: &mut [f32], channels: usize, now: Instant, late: Duration) {
        let mut head = self.next();
        let first = head;
        let tail = if self.runs.load(Ordering::Acquire) {
            self.tail.load(Ordering::Acquire)
        } else {
            head
        };
        for out in to.chunks_mut(channels) {
            out.fill(0.0);
            if head >= tail {
                continue;
            }
            let sample = |channel| f32::from_bits(self.cell(head, channel).load(Ordering::Relaxed));
            let left = sample(0);
            let right = if self.channels == 2 { sample(1) } else { left };
            match out {
                [one] => *one = (left + right) / 2.0,
                [one, two, ..] => (*one, *two) = (left, right),
                [] => {}
            }
            head += 1;
        }
        self.head.store(head, Ordering::Release);
        // Silence is no news of a frame: the last ones that were given are still on their way.
        if head > first
            && let Ok(mut last) = self.last.try_lock()
        {
            *last = Some((first, now, late));
        }
    }

    /// The frame that is heard at this moment.
    pub fn heard(&self, now: Instant) -> u64 {
        let last = *self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = self.head.load(Ordering::Acquire);
        let Some((first, at, late)) = last else {
            return 0;
        };
        let since = now.saturating_duration_since(at);
        if since >= late {
            (first.saturating_add(self.shape.frames(since - late))).min(taken)
        } else {
            first.saturating_sub(self.shape.frames(late - since))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame is a millisecond, and 250 are held.
    fn ring() -> Ring {
        Ring::new(Shape::new(1_000, 2).unwrap())
    }

    fn sound(from: u16, frames: u16) -> Vec<f32> {
        (from..from + frames)
            .flat_map(|frame| [f32::from(frame), -f32::from(frame)])
            .collect()
    }

    fn taken(ring: &Ring, frames: usize, channels: usize) -> Vec<f32> {
        let mut out = vec![9.0; frames * channels];
        ring.fill(&mut out, channels, Instant::now(), Duration::ZERO);
        out
    }

    #[test]
    fn what_is_put_comes_out_once_in_order_and_silence_after_it() {
        let ring = ring();
        ring.run(true);
        let mut all = Vec::new();
        // Around the ring several times, by steps that don't divide it.
        for step in 0..30 {
            assert_eq!(ring.room(), 250);
            ring.put(&sound(step * 97, 97));
            assert_eq!(ring.room(), 153);
            all.extend(taken(&ring, 60, 2));
            all.extend(taken(&ring, 37, 2));
        }
        assert_eq!(all, sound(0, 30 * 97));
        assert_eq!(taken(&ring, 3, 2), [0.0; 6]);
        assert_eq!(ring.next(), 30 * 97, "silence isn't counted as sound");
    }

    #[test]
    fn a_pause_keeps_what_is_held_and_an_emptying_drops_it() {
        let ring = ring();
        ring.put(&sound(1, 100));
        assert_eq!(taken(&ring, 10, 2), [0.0; 20]);
        ring.run(true);
        assert_eq!(taken(&ring, 10, 2), sound(1, 10));
        assert_eq!(ring.empty(), 100);
        assert_eq!(ring.room(), 250);
        ring.put(&sound(500, 5));
        assert_eq!(taken(&ring, 5, 2), sound(500, 5));
    }

    #[test]
    fn a_device_of_one_channel_hears_both_and_one_of_six_the_first_two() {
        let ring = ring();
        ring.run(true);
        ring.put(&[1.0, 0.5, 1.0, 0.5]);
        assert_eq!(taken(&ring, 1, 1), [0.75]);
        assert_eq!(taken(&ring, 1, 6), [1.0, 0.5, 0.0, 0.0, 0.0, 0.0]);
        let mono = Ring::new(Shape::new(1_000, 1).unwrap());
        mono.run(true);
        mono.put(&[0.25]);
        assert_eq!(taken(&mono, 1, 2), [0.25, 0.25]);
    }

    #[test]
    fn a_frame_is_heard_as_late_as_the_device_says_and_the_last_though_silence_follows() {
        let ring = ring();
        let begin = Instant::now();
        let after = |ms| begin + Duration::from_millis(ms);
        assert_eq!(ring.heard(begin), 0);
        ring.run(true);
        ring.put(&sound(0, 200));
        let mut out = vec![0.0; 200];
        let late = Duration::from_millis(40);
        ring.fill(&mut out, 2, begin, late);
        assert_eq!(ring.heard(after(30)), 0);
        assert_eq!(ring.heard(after(90)), 50);
        ring.fill(&mut out, 2, after(100), late);
        assert_eq!(ring.heard(after(120)), 80);
        // Nothing is left, and the device goes on asking.
        for turn in 2..5 {
            ring.fill(&mut out, 2, after(turn * 100), late);
        }
        assert_eq!(ring.heard(after(230)), 190);
        assert_eq!(ring.heard(after(240)), 200);
        assert_eq!(ring.heard(after(9_000)), 200, "no more than was given");
    }
}
