//! [`Made`]: a player that is made up, for tests and the preview. It has no thread and no clock: what is asked of it is done as it
//! is asked, and the place stands though it plays.

use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{iter, thread};

use super::recording::video::{Colours, Frame, Matrix, Turn};
use super::recording::{Envelope, Film, Helps, Now, Plays, Progress, State, Trouble};
use native_sound::{Fault, Piece, Read, Shape, Source};

/// One of this kind, and where Play brings it.
#[derive(Debug, Clone)]
pub struct Made {
    now: Now,
    plays: State,
}

impl Made {
    /// A sound of this length, which plays on and on.
    pub fn sound(length: Duration) -> Self {
        Self {
            now: Now {
                state: State::Paused,
                place: Duration::ZERO,
                length: Some(length),
                volume: 1.0,
                is_waiting: false,
                film: None,
                lacks: None,
            },
            plays: State::Playing,
        }
    }

    /// It with a picture this many pixels wide and high, which is the same all through.
    #[must_use]
    pub fn watched(mut self, size: (u32, u32)) -> Self {
        let frame = Some(Arc::new(picture(size)));
        self.now.film = Some(Film { frame, next: None });
        self
    }

    /// It, made for a brighter screen.
    #[must_use]
    pub fn bright(mut self) -> Self {
        let frame = self.now.film.as_mut().and_then(|it| it.frame.as_mut());
        if let Some(frame) = frame {
            Arc::make_mut(frame).colours.is_hdr = true;
        }
        self
    }

    /// It before its first picture has come.
    #[must_use]
    pub fn unseen(mut self) -> Self {
        if let Some(film) = &mut self.now.film {
            film.frame = None;
        }
        self
    }

    /// It without its sound or its picture, for this.
    #[must_use]
    pub fn lacking(mut self, why: impl Into<Trouble>) -> Self {
        self.now.lacks = Some(why.into());
        self
    }

    /// It, whose length nobody knows.
    #[must_use]
    pub fn unmeasured(mut self) -> Self {
        self.now.length = None;
        self
    }

    /// It, which Play brings to its end at once.
    #[must_use]
    pub fn ends(self) -> Self {
        let plays = State::Ended;
        Self { plays, ..self }
    }

    /// It, which stops half way for this.
    #[must_use]
    pub fn fails(self, why: impl Into<Trouble>) -> Self {
        let plays = State::Failed(why.into());
        Self { plays, ..self }
    }

    /// It, of which nothing comes though it plays.
    #[must_use]
    pub fn waits(mut self) -> Self {
        self.now.is_waiting = true;
        self
    }

    fn is_over(&self) -> bool {
        matches!(&self.now.state, State::Failed(why) if why.helps != Helps::Play)
    }
}

/// What a person asks of one that failed for good does nothing.
impl Plays for Made {
    fn play(&mut self) {
        if self.is_over() {
            return;
        }
        if self.now.state == State::Ended {
            self.now.place = Duration::ZERO;
        }
        self.now.state = self.plays.clone();
        match self.now.state {
            State::Ended => self.now.place = self.now.length.unwrap_or_default(),
            State::Failed(_) => self.now.place = self.now.length.unwrap_or_default() / 2,
            State::Paused | State::Playing => {}
        }
    }

    fn pause(&mut self) {
        if self.now.state == State::Playing {
            self.now.state = State::Paused;
        }
    }

    fn seek(&mut self, to: Duration) {
        // A video that stopped may still be moved, and a sound that broke may not.
        if self.is_over() && self.now.film.is_none() {
            return;
        }
        self.now.place = self.now.length.map_or(to, |length| to.min(length));
        if self.now.state == State::Ended {
            self.now.state = State::Paused;
        }
    }

    fn volume(&mut self, volume: f32) {
        self.now.volume = volume;
    }

    fn now(&mut self) -> Now {
        Now {
            is_waiting: self.now.is_waiting && self.now.state == State::Playing,
            ..self.now.clone()
        }
    }
}

/// The envelope of a sound that is made up: how loud each hundredth of a second is, from 0 to 1, how long it is, and up to where
/// it is read. It is read so far when this returns, and more is waited for for ever where that isn't its end.
///
/// # Panics
///
/// When that takes 20 seconds, which nothing here does.
pub fn envelope(loud: fn(u32) -> f32, length: Duration, until: Duration) -> Envelope {
    let envelope = Envelope::read(move || Ok(Loud::new(loud, length, until)));
    let begun = Instant::now();
    // One hundredth less, since the last may still rise.
    let least = until.min(length).saturating_sub(HUNDREDTH);
    while envelope.known().until < least
        || (until >= length && envelope.known().progress == Progress::Reading)
    {
        assert!(begun.elapsed() < Duration::from_secs(20), "it isn't read");
        thread::sleep(Duration::from_millis(1));
    }
    envelope
}

const HUNDREDTH: Duration = Duration::from_millis(10);
/// How many frames a second a made-up sound has, and how many of its hundredths are read at once.
const RATE: u32 = 1_000;
const PIECE: u32 = 1_000;

/// A sound that is made up, a hundredth of a second after the other.
struct Loud {
    of: fn(u32) -> f32,
    length: Duration,
    until: Duration,
    /// Which hundredth is next.
    at: u32,
}

impl Loud {
    fn new(of: fn(u32) -> f32, length: Duration, until: Duration) -> Self {
        Self {
            of,
            length,
            until,
            at: 0,
        }
    }
}

impl Source for Loud {
    #[expect(
        clippy::expect_used,
        reason = "a constant, and only tests and the preview come here"
    )]
    fn shape(&self) -> Shape {
        Shape::new(RATE, 1).expect("it is a shape that plays")
    }

    fn length(&self) -> Option<Duration> {
        Some(self.length)
    }

    fn seek(&mut self, _: u32, to: Duration) -> Result<(), Fault> {
        self.at = hundredths(to);
        Ok(())
    }

    fn read(&mut self) -> Result<Read, Fault> {
        let last = hundredths(self.until.min(self.length));
        if self.at >= last {
            let is_whole = self.until >= self.length;
            let end = Read::End {
                number: 0,
                at: None,
            };
            return Ok(if is_whole { end } else { Read::Later });
        }
        let frames = RATE / 100;
        let first = self.at;
        self.at = last.min(first + PIECE);
        let heights = (first..self.at).map(self.of);
        Ok(Read::Piece(Piece {
            number: 0,
            at: u64::from(first * frames),
            samples: heights
                .flat_map(|height| iter::repeat_n(height, frames as usize))
                .collect(),
        }))
    }
}

fn hundredths(time: Duration) -> u32 {
    u32::try_from(time.as_millis() / HUNDREDTH.as_millis()).unwrap_or(u32::MAX)
}

/// A harbor at night, whatever its size: a moon over dark water, and a crane.
fn picture((wide, high): (u32, u32)) -> Frame {
    let (w, h) = (wide.max(1) as f32, high.max(1) as f32);
    let shade = |x: u32, y: u32| {
        let (x, y) = (x as f32 / w, y as f32 / h);
        let short = w.min(h);
        let far = (((x - 0.72) * w).powi(2) + ((y - 0.25) * h).powi(2)).sqrt() / short;
        let is_crane = (0.18..0.22).contains(&x) && (0.3..0.7).contains(&y)
            || (0.1..0.5).contains(&x) && (0.3..0.34).contains(&y);
        let is_quay = y > 0.68 && x < 0.55 && y < 0.72;
        if is_crane || is_quay {
            (22.0, 128.0, 128.0)
        } else if far < 0.09 {
            (215.0, 112.0, 138.0)
        } else if y > 0.7 {
            let glint = (y * 90.0).sin().max(0.0) * (1.0 - ((x - 0.72) * 5.0).abs()).max(0.0);
            (34.0 + 90.0 * glint, 140.0, 122.0)
        } else {
            (40.0 + 55.0 * y, 150.0, 120.0)
        }
    };
    let mut pixels = Vec::new();
    for y in 0..high {
        pixels.extend((0..wide).map(|x| shade(x, y).0 as u8));
    }
    let (across, down) = (wide.div_ceil(2), high.div_ceil(2));
    for is_blue in [true, false] {
        for y in 0..down {
            pixels.extend((0..across).map(|x| {
                let (_, blue, red) = shade(2 * x, 2 * y);
                (if is_blue { blue } else { red }) as u8
            }));
        }
    }
    Frame {
        at: Duration::ZERO,
        lasts: Duration::ZERO,
        size: (wide, high),
        pixel: (1, 1),
        turn: Turn::default(),
        colours: Colours {
            matrix: Matrix::Bt709,
            is_full: false,
            is_hdr: false,
        },
        pixels: Arc::new(pixels),
    }
}
