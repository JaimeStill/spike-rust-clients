//! [`Held`]: what came from the helper and waits for its time, how much more it may send, and which picture is due. It
//! does nothing itself, and reads no clock.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use native_sound::{Piece, Read};

use crate::wire::{AHEAD, Asked, Credit, LONGEST_PIECE, RATE, Said};
use crate::{Frame, Trouble};

/// Sound that lies this many frames beside where the last ended, 5 ms, is the next of it all the same: places are rounded
/// in files, and what is put between or cut off would be heard.
const BESIDE: u64 = 240;

/// The place in frames of sound.
fn frames(place: Duration) -> u64 {
    u64::try_from(place.as_nanos() * u128::from(RATE) / 1_000_000_000).unwrap_or(u64::MAX)
}

/// What is still to come of one kind.
#[derive(Debug, Clone, Copy)]
struct Coming {
    /// How much may still be sent under this number, and under those before it.
    credit: u32,
    stale: u32,
    /// How much was taken, and isn't told yet.
    owed: u32,
    is_ended: bool,
}

impl Coming {
    fn new(is_there: bool, credit: u32) -> Self {
        Self {
            credit,
            stale: 0,
            owed: 0,
            is_ended: !is_there,
        }
    }

    /// One came, under the number that counts or an earlier one. Fails where it may not have been sent.
    fn count(&mut self, is_current: bool) -> Result<(), Trouble> {
        if is_current && self.is_ended {
            return Err(Trouble::Broken);
        }
        let of = if is_current {
            &mut self.credit
        } else {
            &mut self.stale
        };
        *of = of.checked_sub(1).ok_or(Trouble::Broken)?;
        Ok(())
    }

    fn seek(&mut self, is_there: bool, credit: u32) {
        *self = Self {
            // What is on its way still comes, and was allowed.
            stale: self.stale.saturating_add(self.credit),
            ..Self::new(is_there, credit)
        };
    }
}

/// What was sent and isn't shown or heard yet.
#[derive(Debug)]
pub struct Held {
    has: (bool, bool),
    number: u32,
    frames: VecDeque<Arc<Frame>>,
    shown: Option<Arc<Frame>>,
    /// Whether a picture of this number was shown.
    is_there: bool,
    /// Whether who shows them waits for the next to come.
    is_awaited: bool,
    pictures: Coming,
    /// Where the last picture that came ends.
    pictured: Duration,
    pieces: VecDeque<(u64, Vec<f32>)>,
    sound: Coming,
    /// The frame of sound that is next.
    next: u64,
    /// Whether who plays the sound was told that there is none yet. The place stands until some comes.
    is_starved: bool,
    /// Whether nobody hears the sound any more: it is dropped as it comes.
    is_mute: bool,
}

/// What is to be shown at a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    /// The newest picture that is due. It stays until another is, across a seek too.
    pub frame: Option<Arc<Frame>>,
    /// When the next one is, where it is known. One that comes later wakes who waits.
    pub next: Option<Duration>,
}

impl Held {
    /// For a file that has a picture, has sound, or both.
    pub fn new(has_picture: bool, has_sound: bool) -> Self {
        Self {
            has: (has_picture, has_sound),
            number: 0,
            frames: VecDeque::new(),
            shown: None,
            is_there: false,
            is_awaited: true,
            pictures: Coming::new(has_picture, AHEAD.pictures),
            pictured: Duration::ZERO,
            pieces: VecDeque::new(),
            sound: Coming::new(has_sound, AHEAD.pieces),
            next: 0,
            is_starved: false,
            is_mute: false,
        }
    }

    /// Drops what lies elsewhere, and gives what the helper is to be asked. Each has a number that none before it had, whoever
    /// asks for it, so that what is still on its way for an earlier one is known by that.
    pub fn seek(&mut self, to: Duration) -> Asked {
        self.number = self.number.wrapping_add(1);
        self.frames.clear();
        self.pieces.clear();
        self.pictures.seek(self.has.0, AHEAD.pictures);
        self.sound.seek(self.has.1, AHEAD.pieces);
        self.is_there = false;
        self.is_awaited = true;
        self.pictured = to;
        self.is_starved = false;
        self.next = frames(to);
        Asked::Seek(self.number, to)
    }

    /// Takes what the helper said, and gives whether somebody waits for it. Fails where it may not say so.
    pub fn came(&mut self, said: Said) -> Result<bool, Trouble> {
        match said {
            Said::Picture(number, frame) => {
                let is_current = number == self.number;
                self.pictures.count(is_current)?;
                if is_current {
                    self.pictured = self.pictured.max(frame.at.saturating_add(frame.lasts));
                    self.frames.push_back(Arc::new(frame));
                }
                Ok(is_current && std::mem::take(&mut self.is_awaited))
            }
            Said::Sound(number, at, samples) => {
                let is_current = number == self.number;
                self.sound.count(is_current)?;
                if is_current && self.is_mute {
                    self.sound.owed += 1;
                } else if is_current {
                    self.is_starved = false;
                    self.pieces.push_back((frames(at), samples));
                }
                Ok(false)
            }
            Said::PicturesEnd(number) => {
                let is_current = number == self.number;
                self.pictures.is_ended |= is_current;
                Ok(is_current)
            }
            Said::SoundEnd(number) => {
                self.sound.is_ended |= number == self.number;
                Ok(false)
            }
            Said::Hello(_) | Said::Ready { .. } | Said::Failed(_) | Said::Kinds(_) => {
                Err(Trouble::Broken)
            }
        }
    }

    /// Goes to this place, whether or not somebody looks: a picture makes room as soon as it is due, and the newest of those
    /// stays to be shown. The first after a seek is due at once, wherever it lies.
    pub fn pass(&mut self, place: Duration) {
        while let Some(first) = self.frames.front() {
            if self.is_there && first.at > place {
                break;
            }
            self.is_there = true;
            self.shown = self.frames.pop_front();
            self.pictures.owed += 1;
        }
    }

    /// What is to be shown at the place that it came to.
    pub fn due(&mut self) -> Due {
        self.is_awaited = self.frames.is_empty() && !self.pictures.is_ended;
        Due {
            frame: self.shown.clone(),
            next: self.frames.front().map(|it| it.at),
        }
    }

    /// Whether a clock at this place is to stand: its picture is still to come.
    pub fn lacks(&self, place: Duration) -> bool {
        let is_past = !self.is_there || place > self.pictured;
        is_past && self.frames.is_empty() && !self.pictures.is_ended
    }

    /// Where the last picture ends, once no more come.
    pub fn end(&self) -> Option<Duration> {
        self.pictures.is_ended.then_some(self.pictured)
    }

    /// The next sound, without a gap: silence where the file has none, before its first, between, and after its last for
    /// as long as there are pictures.
    pub fn read(&mut self) -> Read {
        let number = self.number;
        while let Some((at, mut samples)) = self.pieces.pop_front() {
            if at > self.next.saturating_add(BESIDE) {
                let gap = at - self.next;
                self.pieces.push_front((at, samples));
                return self.silence(gap);
            }
            self.sound.owed += 1;
            let early = self.next.saturating_sub(at);
            if early > BESIDE {
                let early = usize::try_from(early).unwrap_or(usize::MAX);
                samples.drain(..early.saturating_mul(2).min(samples.len()));
            }
            if !samples.is_empty() {
                let at = self.next;
                self.next += samples.len() as u64 / 2;
                return Read::Piece(Piece {
                    number,
                    at,
                    samples,
                });
            }
        }
        if !self.sound.is_ended {
            self.is_starved = true;
            return Read::Later;
        }
        match frames(self.pictured).saturating_sub(self.next) {
            0 if self.pictures.is_ended => Read::End {
                number,
                at: Some(self.next),
            },
            0 => Read::Later,
            rest => self.silence(rest),
        }
    }

    fn silence(&mut self, gap: u64) -> Read {
        let count = usize::try_from(gap).map_or(LONGEST_PIECE, |gap| gap.min(LONGEST_PIECE));
        let at = self.next;
        self.next += count as u64;
        Read::Piece(Piece {
            number: self.number,
            at,
            samples: vec![0.0; count * 2],
        })
    }

    /// Nobody hears the sound from now on.
    pub fn mute(&mut self) {
        self.is_mute = true;
        self.is_starved = false;
        self.sound.owed += u32::try_from(self.pieces.len()).unwrap_or(u32::MAX);
        self.pieces.clear();
    }

    /// Somebody hears it again, from the next seek on.
    pub fn unmute(&mut self) {
        self.is_mute = false;
    }

    /// What the helper is to be told that it may send, for what was taken since the last time.
    pub fn owed(&mut self) -> Option<Asked> {
        let of = |it: &mut Coming| {
            let owed = std::mem::take(&mut it.owed);
            it.credit += owed;
            owed
        };
        let credit = Credit {
            pictures: of(&mut self.pictures),
            pieces: of(&mut self.sound),
        };
        (credit != Credit::default()).then_some(Asked::More(self.number, credit))
    }

    /// Whether the helper has something to do. It has where sound may be sent and who plays it was given none: the pictures
    /// have no room then, since the place that would take them stands. Else it has while it isn't at the end and none of what it
    /// still sends waits for room: a decoder may wait for room of the other, so one that has some isn't enough.
    pub fn awaits(&self) -> bool {
        if self.is_starved && !self.sound.is_ended && self.sound.credit > 0 {
            return true;
        }
        let coming = [self.pictures, self.sound];
        let mut coming = coming.iter().filter(|it| !it.is_ended).peekable();
        coming.peek().is_some() && coming.all(|it| it.credit > 0)
    }
}
