//! [`Feed`]: a source on a thread of its own, so that one that never returns holds up nobody. And [`within`], the same for
//! one piece of work that somebody waits for.
//!
//! Nothing can stop a thread. One that is stuck is left behind with its file and what it takes of the machine, and is
//! counted: past [`MOST_STUCK`] no more are begun.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Fault, Read, Source};

/// How long one piece of work with a file may take: opening it, a seek, or the next samples. A slow disk is far from it.
pub const SLOWEST: Duration = Duration::from_secs(20);
/// How many threads may be stuck before nothing more is opened or played.
pub const MOST_STUCK: usize = 3;
/// How often it is looked how the work stands. A look that comes later than this counts as one: then it was the machine
/// that slept, or this program, and not the work that took so long.
pub(crate) const BEAT: Duration = Duration::from_millis(100);
/// How soon a source that had nothing is asked again.
const LATER: Duration = Duration::from_millis(5);

/// What was left while it worked: held by its thread alone, and since when it works.
static LEFT: Mutex<Vec<(Weak<()>, Instant)>> = Mutex::new(Vec::new());

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Remembers a thread that is left at its work, which it has been at for so long.
fn leave(alive: &Arc<()>, worked: Duration) {
    let now = Instant::now();
    let since = now.checked_sub(worked).unwrap_or(now);
    let mut left = open(&LEFT);
    left.retain(|(alive, _)| alive.strong_count() > 0);
    left.push((Arc::downgrade(alive), since));
}

/// Fails where too many are stuck. One that was left and comes to its end within the time isn't.
pub(crate) fn may_begin(slowest: Duration) -> Result<(), Fault> {
    let mut left = open(&LEFT);
    left.retain(|(alive, _)| alive.strong_count() > 0);
    let stuck = left.iter().filter(|(_, since)| since.elapsed() >= slowest);
    if stuck.count() < MOST_STUCK {
        Ok(())
    } else {
        Err(Fault::Stuck)
    }
}

/// Counts how long something shows no sign.
#[derive(Debug)]
struct Patience {
    slowest: Duration,
    waited: Duration,
    looked: Instant,
}

impl Patience {
    fn new(slowest: Duration) -> Self {
        Self {
            slowest,
            waited: Duration::ZERO,
            looked: Instant::now(),
        }
    }

    fn sign(&mut self) {
        self.waited = Duration::ZERO;
        self.looked = Instant::now();
    }

    /// Whether it is over, at this look.
    fn is_over(&mut self) -> bool {
        let now = Instant::now();
        self.waited += now.saturating_duration_since(self.looked).min(BEAT);
        self.looked = now;
        self.waited >= self.slowest
    }
}

/// Does this on a thread of its own, and waits for it no longer than that.
pub(crate) fn within<T: Send + 'static>(
    slowest: Duration,
    work: impl FnOnce() -> Result<T, Fault> + Send + 'static,
) -> Result<T, Fault> {
    may_begin(slowest)?;
    let (tell, told) = channel();
    let alive = Arc::new(());
    let held = Arc::clone(&alive);
    begin("native-sound-open", move || {
        let done = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Fault::Broken));
        // What came too late is dropped here, and only then does the thread count as gone.
        drop(tell.send(done));
        drop(held);
    })?;
    let mut patience = Patience::new(slowest);
    loop {
        match told.recv_timeout(BEAT) {
            Ok(done) => return done,
            Err(RecvTimeoutError::Timeout) if patience.is_over() => {
                leave(&alive, patience.waited);
                return Err(Fault::TooSlow);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Fault::Broken),
        }
    }
}

fn begin(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), Fault> {
    let thread = thread::Builder::new().name(name.to_owned()).spawn(work);
    thread.map(drop).map_err(|_| Fault::Broken)
}

/// What the player and the source's thread leave for each other.
#[derive(Default)]
struct Slots {
    wish: Option<(u32, Duration)>,
    given: Option<Result<Read, Fault>>,
    /// Whether samples are wanted: from the first time that they are asked for, until the end or a fault.
    is_wanted: bool,
    /// Whether it is at a piece of work, and how many it began.
    is_working: bool,
    began: u64,
    is_closed: bool,
    /// Its thread is gone by a panic, whatever is asked of it.
    is_broken: bool,
}

#[derive(Default)]
struct Shared {
    slots: Mutex<Slots>,
    bell: Condvar,
}

/// A source at work ahead of who reads it, by one piece. Dropping it ends its thread after the piece of work that it is in,
/// and waits for nothing.
pub(crate) struct Feed {
    shared: Arc<Shared>,
    /// Held until its thread is left at its work, which is counted once.
    alive: Option<Arc<()>>,
    seen: u64,
    patience: Patience,
}

impl Feed {
    /// `wake` is called from the source's thread each time that there is something to read.
    pub fn new(
        source: Box<dyn Source>,
        slowest: Duration,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, Fault> {
        may_begin(slowest)?;
        let shared = Arc::new(Shared::default());
        let alive = Arc::new(());
        let (at, held) = (Arc::clone(&shared), Arc::clone(&alive));
        begin("native-sound-file", move || {
            // A source that isn't ours may panic, and so may its end.
            let done = catch_unwind(AssertUnwindSafe(|| at.feed(source, &wake)));
            if done.is_err() {
                open(&at.slots).is_broken = true;
                wake();
            }
            drop(held);
        })?;
        Ok(Self {
            shared,
            alive: Some(alive),
            seen: 0,
            patience: Patience::new(slowest),
        })
    }

    /// Sends the source there, once it is done with what it is at. What it had ready is dropped.
    pub fn seek(&mut self, number: u32, to: Duration) {
        let mut slots = open(&self.shared.slots);
        slots.wish = Some((number, to));
        slots.given = None;
        slots.is_wanted = true;
        drop(slots);
        self.shared.bell.notify_all();
    }

    /// What there is now. It never waits, but fails once the source has shown no sign for too long.
    pub fn read(&mut self) -> Result<Read, Fault> {
        let mut slots = open(&self.shared.slots);
        let given = slots.given.take();
        if slots.is_broken {
            return Err(Fault::Broken);
        }
        // Nothing is read ahead after the end, or a fault.
        slots.is_wanted = !matches!(given, Some(Ok(Read::End { .. }) | Err(_)));
        let is_working = slots.is_working;
        let began = slots.began;
        drop(slots);
        self.shared.bell.notify_all();
        if given.is_some() || !is_working || began != self.seen {
            self.seen = began;
            self.patience.sign();
        } else if self.patience.is_over() {
            // Counted now, since who shows this may keep it for as long as they like.
            self.leave();
            return Err(Fault::TooSlow);
        }
        given.unwrap_or(Ok(Read::Later))
    }
}

impl Feed {
    fn leave(&mut self) {
        if let Some(alive) = self.alive.take() {
            leave(&alive, self.patience.waited);
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let mut slots = open(&self.shared.slots);
        slots.is_closed = true;
        let is_working = slots.is_working;
        drop(slots);
        self.shared.bell.notify_all();
        if is_working {
            self.leave();
        }
    }
}

impl Shared {
    fn feed(&self, mut source: Box<dyn Source>, wake: &impl Fn()) {
        while let Some(wish) = self.next() {
            let done = match wish {
                // What a seek fails by is read like all else.
                Some((number, to)) => match source.seek(number, to) {
                    Ok(()) => Ok(Read::Later),
                    Err(fault) => Err(fault),
                },
                None => source.read(),
            };
            let is_idle = wish.is_none() && matches!(done, Ok(Read::Later));
            if !matches!(done, Ok(Read::Later)) {
                self.give(done);
                wake();
            }
            open(&self.slots).is_working = false;
            if is_idle {
                self.pause();
            }
        }
    }

    /// Waits for something to do: the last seek that was asked for, or `Some(None)` for the next samples. `None` once the
    /// feed is dropped.
    fn next(&self) -> Option<Option<(u32, Duration)>> {
        let slots = open(&self.slots);
        let is_idle = |slots: &mut Slots| {
            let is_wanted = slots.is_wanted && slots.given.is_none();
            !slots.is_closed && slots.wish.is_none() && !is_wanted
        };
        let waited = self.bell.wait_while(slots, is_idle);
        let mut slots = waited.unwrap_or_else(PoisonError::into_inner);
        if slots.is_closed {
            return None;
        }
        slots.is_working = true;
        slots.began += 1;
        Some(slots.wish.take())
    }

    fn give(&self, given: Result<Read, Fault>) {
        let mut slots = open(&self.slots);
        // What was asked for meanwhile lies elsewhere.
        if slots.wish.is_none() {
            slots.given = Some(given);
        }
    }

    fn pause(&self) {
        let slots = open(&self.slots);
        let stays = |slots: &mut Slots| !slots.is_closed && slots.wish.is_none();
        drop(self.bell.wait_timeout_while(slots, LATER, stays));
    }
}

/// Here, since no file that a test can write holds up its opening.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_that_never_returns_is_given_up_and_counted_until_it_ends() {
        let slowest = Duration::from_millis(200);
        let mut held = Vec::new();
        for _ in 0..MOST_STUCK {
            let (lets_go, goes_on) = channel::<()>();
            let never = move || goes_on.recv().map_err(|_| Fault::Broken);
            assert_eq!(within(slowest, never), Err(Fault::TooSlow));
            held.push(lets_go);
        }
        assert_eq!(within(slowest, || Ok(1)), Err(Fault::Stuck));
        held.pop();
        let begin = Instant::now();
        while within(slowest, || Ok(1)) != Ok(1) {
            assert!(begin.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            within::<()>(slowest, || panic!("a decoder's")),
            Err(Fault::Broken)
        );
    }
}
