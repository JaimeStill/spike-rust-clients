//! [`Envelope`]: how loud a sound is from its beginning to its end, for whoever draws it.
//!
//! It is read by a [`Source`] of its own, beside the one that is heard: that one is only a little ahead of the ear, and gives
//! nothing in a pause.

mod heights;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::feed::{BEAT, Feed, SLOWEST};
use crate::{Fault, Read, Source};
use heights::Heights;

/// The longest sound whose envelope is read: 12 hours, which take 4.4 MB, and up to twice that as it
/// grows.
pub const LONGEST_DRAWN: Duration = Duration::from_secs(12 * 3_600);

/// How loud a sound is all along, to a hundredth of a second. It fills in from the beginning, as fast as the file can be
/// decoded, on threads that give way to all others where the system lets them. Dropping it ends that, and waits for
/// nothing.
///
/// Every call returns at once and can be made from the thread that draws.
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
    /// `None` until the source is open.
    heights: Option<Heights>,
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
    /// Reads what `open` gives, from its beginning. That is called on the envelope's own thread, and has a limit of its own to
    /// return in, as [`Decoder::at`](crate::Decoder::at) does.
    ///
    /// Whatever goes wrong is told by [`known`](Self::known), and what was read before that stays.
    pub fn read<S: Source + 'static>(
        open: impl FnOnce() -> Result<S, Fault> + Send + 'static,
    ) -> Self {
        Self::within(SLOWEST, open)
    }

    /// It, with less time for each piece of the source's work than [`SLOWEST`].
    pub fn within<S: Source + 'static>(
        slowest: Duration,
        open: impl FnOnce() -> Result<S, Fault> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            slots: Mutex::new(Slots {
                heights: None,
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
        let heights = slots.heights.as_ref();
        Known {
            until: heights.map_or(Duration::ZERO, |it| it.until(is_over)),
            progress: slots.progress,
        }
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
        let Some(heights) = &slots.heights else {
            return vec![None; count];
        };
        let mut ends = (from.as_nanos(), from.as_nanos());
        let stretches = std::iter::repeat_with(|| {
            ends = (ends.1, ends.1.saturating_add(each.as_nanos()));
            ends.0..ends.1
        });
        stretches
            .take(count)
            .map(|stretch| heights.loudest(stretch, is_over))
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
        open: impl FnOnce() -> Result<S, Fault>,
    ) -> Result<(), Fault> {
        let source = open()?;
        if source.length().is_some_and(|told| told > LONGEST_DRAWN) {
            return Err(Fault::TooLong);
        }
        self.slots().heights = Some(Heights::new(source.shape()));
        let fed = Arc::clone(self);
        // Its thread is begun from this one, so on Linux it gives way as this does.
        let mut feed = Feed::new(Box::new(source), slowest, move || {
            fed.slots().is_fed = true;
            fed.bell.notify_all();
        })?;
        loop {
            match feed.read()? {
                Read::Piece(piece) => {
                    let mut slots = self.slots();
                    if let Some(heights) = &mut slots.heights {
                        heights.take(piece.at, &piece.samples)?;
                    }
                }
                Read::End { .. } => return Ok(()),
                Read::Later => self.wait(),
            }
            if self.slots().is_closed {
                return Ok(());
            }
        }
    }

    /// Waits for the source, and looks now and then whether it has taken too long.
    fn wait(&self) {
        let stays = |slots: &mut Slots| !slots.is_fed && !slots.is_closed;
        let waited = self.bell.wait_timeout_while(self.slots(), BEAT, stays);
        waited.unwrap_or_else(PoisonError::into_inner).0.is_fed = false;
    }
}

/// Has this thread, and those that it begins, run only where nothing else wants to: the sound that is heard comes first.
/// Where that can't be, it is one thread among the others.
fn give_way() {
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setpriority_process(None, 19);
}
