//! [`Made`]: a player that is made up, for tests and the preview. It has no thread and no clock: what is asked of it is done as it
//! is asked, and the place stands though it plays.

use std::sync::Arc;
use std::time::Duration;

use super::recording::video::{Colours, Frame, Matrix, Turn};
use super::recording::{Drawn, Film, Helps, Known, Now, Plays, Progress, State, Trouble};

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

/// How loud a made-up sound is, by the hundredth of a second, and how much of that is known.
#[derive(Debug, Clone, Copy)]
pub struct Loud {
    /// From 0 to 1.
    pub of: fn(u32) -> f32,
    /// How long the sound is.
    pub length: Duration,
    /// Up to where it is known. More comes where that isn't its end.
    pub until: Duration,
}

/// How long each hundredth is.
const HUNDREDTH: Duration = Duration::from_millis(10);

impl Drawn for Loud {
    fn known(&self) -> Known {
        let is_whole = self.until >= self.length;
        Known {
            until: self.until,
            progress: if is_whole {
                Progress::Whole
            } else {
                Progress::Reading
            },
        }
    }

    fn loudest(&self, from: Duration, each: Duration, count: usize) -> Vec<Option<f32>> {
        let at = |time: Duration| time.as_nanos().div_ceil(HUNDREDTH.as_nanos()) as u32;
        let stretch = |begin: Duration| {
            let end = begin + each;
            let is_known = end <= self.until || (begin < self.until && self.until >= self.length);
            is_known.then(|| {
                let first = at(begin);
                let hundredths = first..at(end).max(first + 1);
                hundredths.map(self.of).fold(0.0, f32::max)
            })
        };
        (0..count as u32)
            .map(|it| stretch(from + each * it))
            .collect()
    }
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
