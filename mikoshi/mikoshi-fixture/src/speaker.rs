//! A speaker that plays to nobody: it takes no device and asks no sound server, and says that it was heard as time goes by.
//! With it all of a player runs, and nothing is ever loud. [`Tone`] is a sound that is no file, for it to play.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use native_sound::{Ear, Output, Piece, Read, Shape, Source};
pub use native_sound::{Fault, Speaker};

/// How much it takes ahead of what was heard.
const AHEAD: Duration = Duration::from_millis(500);

/// Speakers of one kind, and how many of them run.
#[derive(Debug, Clone, Default)]
pub struct Quiet {
    running: Arc<AtomicUsize>,
    pace: Pace,
    refuses: Option<Fault>,
}

/// How soon what a speaker is given was heard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Pace {
    /// In the time that a person would hear it.
    #[default]
    Real,
    /// Never.
    Still,
    /// At once.
    Instant,
}

impl Quiet {
    /// One that takes its time for ever, so that the place in what it plays stands: for a picture of what plays.
    pub fn still() -> Self {
        Self {
            pace: Pace::Still,
            ..Self::default()
        }
    }

    /// One that never opens, for this.
    pub fn refusing(why: Fault) -> Self {
        Self {
            refuses: Some(why),
            ..Self::default()
        }
    }

    /// One by which all was heard as soon as it is given, for a test that waits for an end.
    pub fn instant() -> Self {
        Self {
            pace: Pace::Instant,
            ..Self::default()
        }
    }

    /// How many sounds play by it now.
    pub fn running(&self) -> usize {
        self.running.load(Ordering::SeqCst)
    }
}

impl Speaker for Quiet {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        if let Some(why) = self.refuses {
            return Err(why);
        }
        ear.wants(shape.frames(AHEAD));
        Ok(Box::new(Played {
            running: Arc::clone(&self.running),
            shape,
            pace: self.pace,
            ear,
            run: 0,
            since: None,
            before: 0,
            taken: 0,
            told: 0,
            is_whole: false,
        }))
    }
}

struct Played {
    running: Arc<AtomicUsize>,
    shape: Shape,
    pace: Pace,
    ear: Ear,
    run: u32,
    /// Since when it runs, and how much was heard before that.
    since: Option<Instant>,
    before: u64,
    /// How many frames it was given, and how many of them it told as heard.
    taken: u64,
    told: u64,
    is_whole: bool,
}

impl Played {
    fn heard(&self, now: Instant) -> u64 {
        let heard = match (self.since, self.pace) {
            (None, _) | (_, Pace::Still) => self.before,
            (Some(since), Pace::Real) => self.before + self.shape.frames(now - since),
            (Some(_), Pace::Instant) => self.taken,
        };
        heard.min(self.taken)
    }

    fn stop(&mut self) {
        self.before = self.heard(Instant::now());
        if self.since.take().is_some() {
            self.running.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

impl Output for Played {
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
        self.taken += (samples.len() / self.shape.channels()) as u64;
        // Else the player would ask only as often as it does of a device.
        if self.pace == Pace::Instant {
            self.ask()?;
        }
        Ok(())
    }

    fn run(&mut self, runs: bool) -> Result<(), Fault> {
        self.stop();
        if runs {
            self.since = Some(Instant::now());
            self.running.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }

    fn flush(&mut self, run: u32) -> Result<(), Fault> {
        let was_running = self.since.is_some();
        self.run(false)?;
        // What it held and didn't play makes room again.
        self.ear.wants(self.taken - self.told);
        (self.run, self.before, self.taken, self.told) = (run, 0, 0, 0);
        self.is_whole = false;
        self.run(was_running)
    }

    fn finish(&mut self) -> Result<(), Fault> {
        self.is_whole = true;
        Ok(())
    }

    fn ask(&mut self) -> Result<(), Fault> {
        let now = Instant::now();
        let heard = self.heard(now);
        self.ear.wants(heard - self.told);
        self.told = heard;
        self.ear.heard(self.run, heard, now);
        if self.is_whole && heard == self.taken {
            self.ear.drained(self.run);
        }
        Ok(())
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How many samples a second a [`Tone`] has, on one channel.
const RATE: u32 = 8_000;
/// How many frames it gives at once: five seconds, so that a long one is soon through.
const PIECE: u64 = 40_000;

/// A sound of this length with nothing in it, that comes from no file.
#[derive(Debug, Clone)]
pub struct Tone {
    shape: Shape,
    frames: u64,
    until: Then,
    at: (u32, u64),
    #[expect(dead_code, reason = "it is only held")]
    held: Option<Arc<()>>,
}

/// What a [`Tone`] comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// Its end.
    Ends,
    /// Nothing more comes, and nothing says so, as from a disk that hangs.
    Waits,
    /// It is damaged from its middle on.
    Fails,
}

impl Tone {
    /// One this long, which comes to this.
    ///
    /// # Panics
    ///
    /// Never: its shape is one that plays.
    #[expect(clippy::expect_used, reason = "a constant, and a crate for tests")]
    pub fn new(length: Duration, until: Then) -> Self {
        let shape = Shape::new(RATE, 1).expect("it is a shape that plays");
        Self {
            shape,
            frames: shape.frames(length),
            until,
            at: (0, 0),
            held: None,
        }
    }

    /// It, which holds this for as long as it is open, so that a test can tell.
    #[must_use]
    pub fn holding(self, held: Arc<()>) -> Self {
        let held = Some(held);
        Self { held, ..self }
    }
}

impl Source for Tone {
    fn shape(&self) -> Shape {
        self.shape
    }

    fn length(&self) -> Option<Duration> {
        Some(self.shape.time(self.frames))
    }

    fn seek(&mut self, number: u32, to: Duration) -> Result<(), Fault> {
        self.at = (number, self.shape.frames(to).min(self.frames));
        Ok(())
    }

    fn read(&mut self) -> Result<Read, Fault> {
        let (number, at) = self.at;
        let half = self.frames / 2;
        let last = match self.until {
            Then::Ends => self.frames,
            Then::Waits | Then::Fails => half,
        };
        if at >= last {
            return match self.until {
                Then::Ends => Ok(Read::End { number, at: None }),
                Then::Waits => Ok(Read::Later),
                Then::Fails => Err(Fault::Damaged),
            };
        }
        let many = PIECE.min(last - at);
        self.at.1 += many;
        let samples = vec![0.0; usize::try_from(many).unwrap_or_default()];
        Ok(Read::Piece(Piece {
            number,
            at,
            samples,
        }))
    }
}
