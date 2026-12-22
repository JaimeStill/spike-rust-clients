//! Work that gives many answers, one piece after another.
//!
//! It is to [`Jobs`] what a stream is to one answer. The state says which streams it listens to, and
//! [`Streams::keep`] makes that so. Each stream has room for so many pieces that nobody has taken yet. Once that
//! is full its work waits, so a slow reader costs no memory, and the service at the other end notices. How far
//! work is goes in a [`Slot`] instead, where the latest takes the place of the one before.
//!
//! A stream's end is delivered once and then acknowledged, as [`Jobs`] does with an answer: a stream whose end
//! [`Streams::next`] gave stays held, and is never started again, until its [`EndTag`] comes back to
//! [`Streams::acknowledge`]. The state hears the end between the two, so no order of `keep`, `next`, and the
//! hearing can start a write that isn't idempotent again, such as a message's send or an upload: the stream is
//! either running, or ended and held, or done.
//!
//! [`Jobs`]: ../jobs/struct.Jobs.html

use std::collections::VecDeque;
use std::fmt;
use std::future::{Future, poll_fn};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

use native_http::runtime::{Runtime, Task};

type Wake = Arc<dyn Fn() + Send + Sync>;

/// Running streams, by the request each answers. Dropping it cancels all of them.
pub struct Streams<R, I> {
    runtime: Arc<Runtime>,
    wake: Wake,
    room: NonZeroUsize,
    running: Vec<Stream<R, I>>,
    turn: usize,
    tickets: u64,
}

struct Stream<R, I> {
    ticket: u64,
    request: R,
    pipe: Pipe<I>,
    _work: Task,
    /// Whether its end was delivered, and so it waits for its acknowledgement.
    is_ended: bool,
}

/// What a stream gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece<I> {
    /// One of its pieces, in order.
    Item(I),
    /// Its end, after its last piece. It comes once, and nothing after it.
    End(End),
}

/// What [`Streams::next`] takes from a stream.
#[derive(Debug, PartialEq, Eq)]
pub enum Taken<I> {
    /// One of its pieces, in order.
    Item(I),
    /// Its end, which holds the stream until the tag is [acknowledged](Streams::acknowledge).
    End(End, EndTag),
}

impl<I> Taken<I> {
    /// The piece, with the end's tag acknowledged by `acknowledge`.
    pub fn into_piece(self, acknowledge: impl FnOnce(EndTag)) -> Piece<I> {
        match self {
            Self::Item(item) => Piece::Item(item),
            Self::End(end, tag) => {
                acknowledge(tag);
                Piece::End(end)
            }
        }
    }
}

/// Names one delivered end, to [acknowledge](Streams::acknowledge) it once it is heard. It can't be copied, so it is
/// acknowledged once. Dropped unacknowledged, its stream stays held, and is never started again by these streams:
/// for a write that isn't idempotent, never sent twice is the side to err on.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "its stream stays held until it is acknowledged"]
pub struct EndTag(u64);

/// How a stream's work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It gave everything there was.
    Finished,
    /// It panicked, or its runtime ended first, so more may have been to come.
    Lost,
}

/// Where a stream's work puts its pieces.
pub struct Sink<I> {
    pipe: Pipe<I>,
    room: NonZeroUsize,
    wake: Wake,
    end: End,
}

struct Pipe<I>(Arc<Mutex<Held<I>>>);

struct Held<I> {
    pieces: VecDeque<Piece<I>>,
    /// Whether the last of the pieces was [shown](Slot::show), and gives way to the next that is.
    is_shown: bool,
    blocked: Option<Waker>,
}

impl<I> Pipe<I> {
    fn held(&self) -> MutexGuard<'_, Held<I>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts a piece at the end, and says whether it is the only one.
    fn put(&self, piece: Piece<I>) -> bool {
        let mut held = self.held();
        held.is_shown = false;
        held.pieces.push_back(piece);
        held.pieces.len() == 1
    }
}

/// Where a stream's work shows how far it is. What was shown and nobody has read yet gives way to what is shown
/// next, so it needs no room, and work that shows often is never held back by a reader that is away.
pub struct Slot<I> {
    pipe: Pipe<I>,
    wake: Wake,
}

impl<I> Slot<I> {
    /// Shows `piece` after what was sent so far. It returns at once. What is shown after
    /// the stream's end is never read.
    pub fn show(&self, piece: I) {
        let mut held = self.pipe.held();
        if held.is_shown {
            held.pieces.pop_back();
        }
        held.is_shown = true;
        held.pieces.push_back(Piece::Item(piece));
        let wakes = held.pieces.len() == 1;
        drop(held);
        if wakes {
            (self.wake)();
        }
    }
}

impl<I> Clone for Pipe<I> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<I> Sink<I> {
    /// The place to show how far the work is.
    pub fn slot(&self) -> Slot<I> {
        Slot {
            pipe: self.pipe.clone(),
            wake: Arc::clone(&self.wake),
        }
    }

    /// Gives the next piece, once there is room for it. A stream that nobody listens to any more is cancelled
    /// here, as anywhere else it waits.
    pub async fn send(&mut self, piece: I) {
        let mut piece = Some(piece);
        let is_first = poll_fn(|context| {
            let mut held = self.pipe.held();
            if held.pieces.len() >= self.room.get() {
                held.blocked = Some(context.waker().clone());
                return Poll::Pending;
            }
            held.is_shown = false;
            held.pieces.extend(piece.take().map(Piece::Item));
            Poll::Ready(held.pieces.len() == 1)
        });
        if is_first.await {
            (self.wake)();
        }
    }
}

impl<I> Drop for Sink<I> {
    /// Travels with the work, and so says how it ended, however it did. The end needs no room.
    fn drop(&mut self) {
        if self.pipe.put(Piece::End(self.end)) {
            (self.wake)();
        }
    }
}

impl<R: PartialEq, I: Send + 'static> Streams<R, I> {
    /// Makes one with nothing running, and room for `room` pieces of each stream. `wake` is called on another
    /// thread when there is a piece to take and there was none before. It must not block or panic.
    pub fn new(
        runtime: Arc<Runtime>,
        room: NonZeroUsize,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            runtime,
            wake: Arc::new(wake),
            room,
            running: Vec::new(),
            turn: 0,
            tickets: 0,
        }
    }

    /// Makes `wanted` the requests that run: cancels every other, with the pieces it gave that nobody took, and
    /// starts with `work` those that don't run yet. It returns at once. One whose end was [taken](Self::next) and
    /// not yet [acknowledged](Self::acknowledge) is held: it isn't started again, wanted or not. Once acknowledged,
    /// wanted again it is a new one.
    ///
    /// `work` puts its pieces in the sink it gets, and gives the sink back at its end, which is how that is
    /// told from a loss.
    pub fn keep<F>(&mut self, wanted: Vec<R>, work: impl Fn(&R, Sink<I>) -> F)
    where
        F: Future<Output = Sink<I>> + Send + 'static,
    {
        self.running
            .retain(|stream| stream.is_ended || wanted.contains(&stream.request));
        for request in wanted {
            if self.running.iter().any(|stream| stream.request == request) {
                continue;
            }
            let pipe = Pipe(Arc::new(Mutex::new(Held {
                pieces: VecDeque::new(),
                is_shown: false,
                blocked: None,
            })));
            let sink = Sink {
                pipe: pipe.clone(),
                room: self.room,
                wake: Arc::clone(&self.wake),
                end: End::Lost,
            };
            let pieces = work(&request, sink);
            self.tickets += 1;
            self.running.push(Stream {
                ticket: self.tickets,
                is_ended: false,
                request,
                pipe,
                _work: self.runtime.spawn(async move {
                    pieces.await.end = End::Finished;
                }),
            });
        }
    }

    /// The next piece that has come and that `is_ready` lets through, without waiting. Every stream gets its
    /// turn, so a fast one doesn't keep the others back. One that isn't let through keeps its place, and the
    /// pieces after it theirs.
    ///
    /// Take pieces until there are none, or call the `wake` again: it isn't called for one that comes after a
    /// piece nobody took.
    pub fn next(&mut self, is_ready: impl Fn(&R, &Piece<I>) -> bool) -> Option<(R, Taken<I>)>
    where
        R: Clone,
    {
        let count = self.running.len();
        for step in 0..count {
            let index = (self.turn + step) % count;
            let stream = &mut self.running[index];
            if stream.is_ended {
                continue;
            }
            let mut held = stream.pipe.held();
            if !held
                .pieces
                .front()
                .is_some_and(|it| is_ready(&stream.request, it))
            {
                continue;
            }
            let Some(piece) = held.pieces.pop_front() else {
                continue;
            };
            held.is_shown &= !held.pieces.is_empty();
            let blocked = held.blocked.take();
            drop(held);
            if let Some(blocked) = blocked {
                blocked.wake();
            }
            self.turn = index + 1;
            let taken = match piece {
                Piece::Item(item) => Taken::Item(item),
                Piece::End(end) => {
                    stream.is_ended = true;
                    Taken::End(end, EndTag(stream.ticket))
                }
            };
            return Some((stream.request.clone(), taken));
        }
        None
    }

    /// Says that the end `tag` names is heard, so its stream is done: wanted again, it is a new one.
    pub fn acknowledge(&mut self, tag: EndTag) {
        self.running
            .retain(|stream| stream.ticket != tag.0 || !stream.is_ended);
    }
}

impl<R: fmt::Debug, I> fmt::Debug for Streams<R, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let running = self.running.iter().map(|stream| &stream.request);
        f.debug_list().entries(running).finish()
    }
}

impl<I> fmt::Debug for Slot<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Slot").finish_non_exhaustive()
    }
}

impl<I> fmt::Debug for Sink<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sink").finish_non_exhaustive()
    }
}
