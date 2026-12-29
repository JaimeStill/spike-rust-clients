//! [`Envelope`]: how loud a sound is from its beginning to its end, for whoever draws it.
//!
//! It is read by a [`Source`] of its own, beside the one that is heard: that one is only a little ahead of the ear, and gives
//! nothing in a pause.

mod heights;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::feed::{BEAT, Feed, SLOWEST, within};
use crate::{Fault, Piece, Read, Shape, Source};
use heights::{Heights, Reader};

/// The longest sound whose envelope is read: 12 hours, which take 4.4 MB.
pub const LONGEST_DRAWN: Duration = Duration::from_secs(12 * 3_600);
/// How many heights are put in at once, while whoever asks waits: 41 seconds of sound, in microseconds.
const PART: usize = 4_096;
/// How long the source's thread reads on before it says so. Two threads that wake each other for every piece, thousands of times
/// a second, took the processor from the sound that is heard, though both had the lowest priority.
const TURN: Duration = Duration::from_millis(20);

/// How loud a sound is all along, to a hundredth of a second. It fills in from the beginning, as fast as the file can be
/// decoded, on threads that give way to all others where the system lets them. Dropping it ends that, and waits for
/// nothing.
///
/// Every call returns at once and can be made from the thread that draws: samples are worked out before anything is held that a
/// call waits for.
#[derive(Debug)]
pub struct Envelope {
    shared: Arc<Shared>,
}

/// How far an [`Envelope`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    /// It is known from the beginning to here.
    pub until: Duration,
    /// Whether more comes.
    pub progress: Progress,
}

/// Whether more of an [`Envelope`] comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// It does.
    Reading,
    /// That is all of the sound.
    Whole,
    /// No more comes, though the sound may go on. That says nothing of whether it plays: one that is longer than
    /// [`LONGEST_DRAWN`] does, and is [`Fault::TooLong`] here.
    Stopped(Fault),
}

#[derive(Debug)]
struct Slots {
    heights: Heights,
    progress: Progress,
    /// Whether the source has something since it was last looked at.
    is_fed: bool,
    is_closed: bool,
}

#[derive(Debug)]
struct Shared {
    slots: Mutex<Slots>,
    bell: Condvar,
}

impl Envelope {
    /// Reads what `open` gives, from its beginning. That is called on a thread of the envelope's own, and has [`SLOWEST`] to
    /// return in.
    ///
    /// Whatever goes wrong is told by [`known`](Self::known), and what was read before that stays.
    pub fn read<S: Source + 'static>(
        open: impl FnOnce() -> Result<S, Fault> + Send + 'static,
    ) -> Self {
        Self::within(SLOWEST, open)
    }

    /// It, with less time to open the source and for each piece of its work than [`SLOWEST`].
    pub fn within<S: Source + 'static>(
        slowest: Duration,
        open: impl FnOnce() -> Result<S, Fault> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            slots: Mutex::new(Slots {
                heights: Heights::new(),
                progress: Progress::Reading,
                is_fed: false,
                is_closed: false,
            }),
            bell: Condvar::new(),
        });
        let read = Arc::clone(&shared);
        let thread = thread::Builder::new().name("native-sound-envelope".to_owned());
        let begun = thread.spawn(move || {
            give_way();
            let work = AssertUnwindSafe(|| read.go_through(slowest.min(SLOWEST), open));
            let done = catch_unwind(work).unwrap_or(Err(Fault::Broken));
            read.slots().progress = done.map_or_else(Progress::Stopped, |()| Progress::Whole);
        });
        if begun.is_err() {
            shared.slots().progress = Progress::Stopped(Fault::Broken);
        }
        Self { shared }
    }

    /// How far it is.
    pub fn known(&self) -> Known {
        let slots = self.shared.slots();
        let is_over = slots.progress != Progress::Reading;
        Known {
            until: slots.heights.until(is_over),
            progress: slots.progress,
        }
    }

    /// What to multiply all of [`loudest`](Self::loudest) by, so that a quiet recording is seen as well as a loud one: its own
    /// loud places come to 1 then, and one hundredth of a second in a hundred, at least one, is left out for that. It is from 1 to 8.
    ///
    /// It has two values at the most: that of the first ten minutes once they are read, and that of all of it once no more comes.
    /// Before the first it is `None`, and nothing is drawn yet: bars that come up at another height would leap to theirs, a quiet
    /// recording's to eight times as high.
    pub fn scale(&self) -> Option<f32> {
        let slots = self.shared.slots();
        let is_over = slots.progress != Progress::Reading;
        slots.heights.scale(is_over)
    }

    /// The loudest sample of each of so many stretches side by side, each this long, the first from this place on: from 0 to 1,
    /// to within 0.004. `None` for one that isn't known yet, or not all of it, and past the end. What is silent in the file is 0,
    /// and what 16 bits can tell from silence isn't.
    ///
    /// A stretch keeps what it was told, so that what was drawn stands still as more comes. Only a damaged file, which gives
    /// one place twice, has it rise.
    pub fn loudest(&self, from: Duration, each: Duration, count: usize) -> Vec<Option<f32>> {
        let slots = self.shared.slots();
        let is_over = slots.progress != Progress::Reading;
        let mut ends = (from.as_nanos(), from.as_nanos());
        let stretches = std::iter::repeat_with(|| {
            ends = (ends.1, ends.1.saturating_add(each.as_nanos()));
            ends.0..ends.1
        });
        stretches
            .take(count)
            .map(|stretch| slots.heights.loudest(stretch, is_over))
            .collect()
    }
}

impl Drop for Envelope {
    fn drop(&mut self) {
        self.shared.slots().is_closed = true;
        self.shared.bell.notify_all();
    }
}

impl Shared {
    /// Nothing that can panic leaves what it guards by halves, so what a poisoned lock guards is whole.
    fn slots(&self) -> MutexGuard<'_, Slots> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn go_through<S: Source + 'static>(
        self: &Arc<Self>,
        slowest: Duration,
        open: impl FnOnce() -> Result<S, Fault> + Send + 'static,
    ) -> Result<(), Fault> {
        // Threads that are begun from this one give way as it does, on Linux.
        let source = within(slowest, open)?;
        if source.length().is_some_and(|told| told > LONGEST_DRAWN) {
            return Err(Fault::TooLong);
        }
        let source = Heard {
            reader: Reader::new(source.shape()),
            shared: Arc::clone(self),
            source,
        };
        let fed = Arc::clone(self);
        let mut feed = Feed::new(Box::new(source), slowest, move || {
            fed.slots().is_fed = true;
            fed.bell.notify_all();
        })?;
        loop {
            match feed.read()? {
                Read::Piece(_) => {}
                Read::End { .. } => return Ok(()),
                Read::Later => self.wait(),
            }
            if self.slots().is_closed {
                return Ok(());
            }
        }
    }

    /// Takes these in from this place on. What was skipped before them counts as silent. Whoever asks waits for a part at the most.
    fn put(&self, from: usize, heights: &[u8]) {
        // Nobody else puts any in.
        let known = self.slots().heights.len();
        for place in (known..from).step_by(PART) {
            let silent = [0; PART];
            self.put_part(place, &silent[..PART.min(from - place)]);
        }
        for (place, part) in (from..).step_by(PART).zip(heights.chunks(PART)) {
            self.put_part(place, part);
        }
    }

    fn put_part(&self, from: usize, heights: &[u8]) {
        let mut slots = self.slots();
        // A source that was given up may come to its end after all, and it was told that no more comes.
        if slots.progress == Progress::Reading {
            slots.heights.put(from, heights);
        }
    }

    /// Whether nobody wants any more.
    fn is_over(&self) -> bool {
        let slots = self.slots();
        slots.is_closed || slots.progress != Progress::Reading
    }

    /// Waits for the source, and looks now and then whether it has taken too long.
    fn wait(&self) {
        let stays = |slots: &mut Slots| !slots.is_fed && !slots.is_closed;
        let waited = self.bell.wait_timeout_while(self.slots(), BEAT, stays);
        waited.unwrap_or_else(PoisonError::into_inner).0.is_fed = false;
    }
}

/// A source whose samples go no further than its own thread: they are worked out there, and each piece that it gives is empty and
/// says that there were some.
struct Heard<S> {
    source: S,
    reader: Reader,
    shared: Arc<Shared>,
}

impl<S: Source> Source for Heard<S> {
    fn shape(&self) -> Shape {
        self.source.shape()
    }

    fn length(&self) -> Option<Duration> {
        self.source.length()
    }

    fn seek(&mut self, number: u32, to: Duration) -> Result<(), Fault> {
        self.source.seek(number, to)
    }

    fn read(&mut self) -> Result<Read, Fault> {
        let begun = Instant::now();
        loop {
            let piece = match self.source.read()? {
                Read::Piece(piece) => piece,
                other => return Ok(other),
            };
            let (from, heights) = self.reader.take(piece.at, &piece.samples)?;
            self.shared.put(from, &heights);
            if begun.elapsed() >= TURN || self.shared.is_over() {
                let samples = Vec::new();
                return Ok(Read::Piece(Piece { samples, ..piece }));
            }
        }
    }
}

/// Has this thread, and those that it begins, run only where nothing else wants to: the sound that is heard comes first.
/// Where that can't be, it is one thread among the others.
fn give_way() {
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setpriority_process(None, 19);
}
