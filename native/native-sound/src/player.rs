//! [`Player`]: what a person holds of one sound, and the thread behind it that does what [`Transport`] says. The source has
//! another, by its [`Feed`], so that nothing it does keeps this one from answering.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::desk::{Desk, News, Seen};
use crate::feed::{Feed, SLOWEST};
use crate::gain::Gain;
use crate::transport::{Do, Transport};
use crate::{Event, Fault, Now, Output, Read, Shape, Source, Speaker, State};

/// One sound, paused at its beginning until it is told otherwise. Dropping it ends the sound, its thread, and what it
/// holds of the sound server.
///
/// Every call returns at once and can be made from the thread that draws. What was asked is seen in [`now`](Self::now)
/// from then on, though the sound follows some milliseconds later.
#[derive(Debug)]
pub struct Player {
    desk: Arc<Desk>,
}

impl Player {
    /// Plays this source on this speaker. Nothing is opened until the first [`play`](Self::play). Each [`Event`] is told
    /// from the player's own thread: `tell` must return at once, and is for waking whoever looks.
    ///
    /// Fails where the system gives no thread, or too many are stuck: [`Fault::Stuck`].
    pub fn new(
        source: impl Source + 'static,
        speaker: impl Speaker + 'static,
        tell: impl FnMut(Event) + Send + 'static,
    ) -> Result<Self, Fault> {
        Self::within(SLOWEST, source, speaker, tell)
    }

    /// It, with less time for each piece of the source's work than [`SLOWEST`].
    pub fn within(
        slowest: Duration,
        source: impl Source + 'static,
        speaker: impl Speaker + 'static,
        tell: impl FnMut(Event) + Send + 'static,
    ) -> Result<Self, Fault> {
        let desk = Desk::new(source.length());
        let (shape, length) = (source.shape(), source.length());
        let fed = Arc::clone(&desk);
        let source = Feed::new(Box::new(source), slowest.min(SLOWEST), move || fed.feed())?;
        let driver = Driver {
            desk: Arc::clone(&desk),
            transport: Transport::new(shape, length),
            shape,
            source,
            speaker: Box::new(speaker),
            held: Vec::new(),
            gain: Gain::default(),
            tell: Box::new(tell),
            start: Instant::now(),
        };
        thread::Builder::new()
            .name("native-sound".to_owned())
            .spawn(move || driver.drive())
            .map_err(|_| Fault::Broken)?;
        Ok(Self { desk })
    }

    /// Play on: from the place, from the beginning after the end, and once more where [`Fault::is_passing`].
    pub fn play(&self) {
        self.desk.wish(|wishes| wishes.playing = Some(true));
    }

    /// Stop here.
    pub fn pause(&self) {
        self.desk.wish(|wishes| wishes.playing = Some(false));
    }

    /// Go to a place, playing or paused as it is. Past the end is the end.
    pub fn seek(&self, to: Duration) {
        self.desk.wish(|wishes| wishes.seek = Some(to));
    }

    /// How loud, from 0 to 1, of this sound alone. What is no number changes nothing.
    pub fn volume(&self, volume: f32) {
        if !volume.is_nan() {
            self.desk.volume(volume.clamp(0.0, 1.0));
        }
    }

    /// What is to be seen now. The place moves on between two calls while it plays, so it is asked for each frame.
    pub fn now(&self) -> Now {
        self.desk.now(Instant::now())
    }

    /// For another thread that has to keep to the place that is heard.
    pub fn watch(&self) -> Watch {
        Watch {
            desk: Arc::clone(&self.desk),
        }
    }
}

/// It sees what a [`Player`] does, and can't change it. It doesn't keep it either: once that is dropped, what was seen last
/// stays.
#[derive(Debug, Clone)]
pub struct Watch {
    desk: Arc<Desk>,
}

impl Watch {
    /// As [`Player::now`].
    pub fn now(&self) -> Now {
        self.desk.now(Instant::now())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.desk.close();
    }
}

/// What the player's thread holds.
struct Driver {
    desk: Arc<Desk>,
    transport: Transport,
    shape: Shape,
    source: Feed,
    speaker: Box<dyn Speaker>,
    /// The samples that were read and aren't written yet.
    held: Vec<f32>,
    gain: Gain,
    tell: Box<dyn FnMut(Event) + Send>,
    start: Instant,
}

impl Driver {
    fn drive(mut self) {
        let desk = Arc::clone(&self.desk);
        let start = self.start;
        // `tell` may panic, and so may a speaker that isn't ours. That ends this sound, and never the program.
        let ended = catch_unwind(AssertUnwindSafe(|| self.go_on()));
        if ended.is_ok() || desk.is_closed() {
            return;
        }
        // What was seen last stays, but for the fault: nothing is left that a wish could move.
        let now = desk.now(Instant::now());
        desk.show(
            Seen {
                number: u32::MAX,
                state: State::Failed(Fault::Broken),
                place: now.place,
                at: start,
                until: None,
                length: now.length,
                waits_from: None,
            },
            u64::MAX,
        );
        // It may be the one that panicked.
        drop(catch_unwind(AssertUnwindSafe(|| {
            (self.tell)(Event::Failed(Fault::Broken));
        })));
    }

    fn go_on(&mut self) {
        // Not kept in the driver, since what the system's sound gives may stay on one thread alone.
        let mut output = None;
        loop {
            let news = self.desk.take();
            if news.is_closed {
                return;
            }
            self.hear(&news);
            let next = self.transport.next(self.time());
            self.show(news.count);
            for event in self.transport.events() {
                (self.tell)(event);
            }
            match next {
                Some(next) => {
                    if let Err(fault) = self.act(next, &mut output) {
                        self.transport.failed(fault, self.time());
                    }
                }
                None => self
                    .desk
                    .wait(self.transport.due().map(|due| self.start + due)),
            }
        }
    }

    fn time(&self) -> Duration {
        self.start.elapsed()
    }

    fn hear(&mut self, news: &News) {
        self.gain.set(news.volume);
        if news.is_fed {
            self.transport.fed();
        }
        let told = news.told;
        self.transport.wants(told.wants);
        if let Some((run, frames, at)) = told.heard {
            let at = at.saturating_duration_since(self.start);
            self.transport.heard(run, frames, at);
        }
        if let Some(run) = told.drained {
            self.transport.drained(run);
        }
        if let Some(fault) = told.gone {
            self.transport.failed(fault, self.time());
        }
        // The place first: play after the end begins again, but not where a person has just gone elsewhere.
        if let Some(to) = news.wishes.seek {
            self.transport.seek(to);
        }
        match news.wishes.playing {
            Some(true) => self.transport.play(),
            Some(false) => self.transport.pause(self.time()),
            None => {}
        }
    }

    fn show(&self, count: u64) {
        let now = self.time();
        let (place, until) = self.transport.moving(now);
        let seen = Seen {
            number: self.transport.number(),
            state: self.transport.state(),
            place,
            at: self.start + now,
            until: until.map(|until| self.start + until),
            length: self.transport.length(),
            waits_from: self.transport.waits_from().map(|from| self.start + from),
        };
        self.desk.show(seen, count);
    }

    fn act(&mut self, next: Do, open: &mut Option<Box<dyn Output>>) -> Result<(), Fault> {
        match (next, open.as_mut()) {
            (Do::Open, _) => {
                *open = Some(self.speaker.open(self.shape, self.desk.ear())?);
                self.transport.opened(self.time());
            }
            (Do::Close, _) => *open = None,
            (Do::Seek { number, to }, _) => {
                self.held.clear();
                self.source.seek(number, self.shape.time(to));
            }
            (Do::Read, _) => self.read()?,
            (Do::Write(frames), Some(output)) => {
                let count = frames * self.shape.channels();
                let rest = self.held.split_off(count);
                self.gain.apply(&mut self.held, self.shape);
                output.write(&self.held)?;
                self.held = rest;
            }
            (Do::Run(runs), Some(output)) => output.run(runs)?,
            (Do::Flush(run), Some(output)) => output.flush(run)?,
            (Do::Finish, Some(output)) => output.finish()?,
            (Do::Ask, Some(output)) => output.ask()?,
            (Do::Write(_) | Do::Run(_) | Do::Flush(_) | Do::Finish | Do::Ask, None) => {
                return Err(Fault::Broken);
            }
        }
        Ok(())
    }

    fn read(&mut self) -> Result<(), Fault> {
        match self.source.read()? {
            Read::Piece(piece) => {
                let frames = piece.samples.len() / self.shape.channels();
                if self.transport.piece(piece.number, piece.at, frames) {
                    self.held = piece.samples;
                    self.held.truncate(frames * self.shape.channels());
                }
            }
            Read::End { number, at } => self.transport.ended(number, at),
            Read::Later => self.transport.later(self.time()),
        }
        Ok(())
    }
}
