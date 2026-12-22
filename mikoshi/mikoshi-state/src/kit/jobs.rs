//! The work a state waits for, one piece for each request.
//!
//! The state says what it waits for, and [`Jobs::keep`] makes that so: it starts what is missing and cancels
//! what nobody waits for any more. So a read that a newer one replaced ends by itself, and no caller has to
//! remember to cancel it.
//!
//! An answer is delivered once and then acknowledged, as a message queue does with a delivery and its ack: work
//! whose answer [`Jobs::ended`] gave stays held, and is never started again, until its [`DeliveryTag`] comes back
//! to [`Jobs::acknowledge`]. The state applies the answer between the two, so once its work has ended, no order of
//! `keep` and the answer can send a write that isn't idempotent twice: the request is either running, or delivered
//! and held, or done. Before then, a request that `keep` is told nobody wants is cancelled, and wanted again it is
//! started again: so a state must not stop wanting a write in flight. That rule is still kept by convention (issue
//! 40). Every write now carries an `Idempotency-Key`, minted once for each run of its work and kept across that run's
//! attempts, but the service doesn't keep the keys it saw (`docs/proposals/safe-writes.md`), so a write started again
//! would be applied again. Once it does, the key moves into the request a state waits on, and starting it again is
//! safe.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use native_http::runtime::{Runtime, Task};

type Wake = Arc<dyn Fn() + Send + Sync>;

/// Running work, by the request it answers. Dropping it cancels all of it.
pub struct Jobs<R, A> {
    runtime: Arc<Runtime>,
    wake: Wake,
    running: Vec<Job<R>>,
    tickets: u64,
    sender: Sender<(u64, Option<A>)>,
    ended: Receiver<(u64, Option<A>)>,
}

struct Job<R> {
    ticket: u64,
    request: R,
    _work: Task,
    /// Whether its answer was delivered, and so it waits for its acknowledgement.
    is_delivered: bool,
}

/// A request whose work has ended.
#[derive(Debug, PartialEq, Eq)]
pub struct Ended<R, A> {
    /// The request.
    pub request: R,
    /// Its answer, or `None` when the work panicked or its runtime ended first.
    pub answer: Option<A>,
    /// What acknowledges it, once the answer is applied.
    pub tag: DeliveryTag,
}

/// Names one delivered answer, to [acknowledge](Jobs::acknowledge) it once it is applied. It can't be copied, so it
/// is acknowledged once. Dropped unacknowledged, its request stays held, and is never started again by these jobs:
/// for a write that isn't idempotent, never sent twice is the side to err on.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "its request stays held until it is acknowledged"]
pub struct DeliveryTag(u64);

impl<R: PartialEq + Clone, A: Send + 'static> Jobs<R, A> {
    /// Makes one with nothing running. `wake` is called on another thread each time work ends, such as to
    /// have a UI draw a frame. It must not block or panic.
    pub fn new(runtime: Arc<Runtime>, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (sender, ended) = channel();
        Self {
            runtime,
            wake: Arc::new(wake),
            running: Vec::new(),
            tickets: 0,
            sender,
            ended,
        }
    }

    /// Makes `wanted` the requests that run: cancels every other, and starts with `work` those that don't
    /// run yet. One whose answer was delivered and not yet acknowledged is held: it isn't started again, wanted or
    /// not. It returns at once.
    pub fn keep<F>(&mut self, wanted: Vec<R>, work: impl Fn(&R) -> F)
    where
        F: Future<Output = A> + Send + 'static,
    {
        self.running
            .retain(|job| job.is_delivered || wanted.contains(&job.request));
        for request in wanted {
            if self.running.iter().any(|job| job.request == request) {
                continue;
            }
            self.tickets += 1;
            let report = Report {
                ticket: self.tickets,
                answer: None,
                sender: self.sender.clone(),
                wake: Arc::clone(&self.wake),
            };
            let answer = work(&request);
            self.running.push(Job {
                ticket: self.tickets,
                request,
                _work: self.runtime.spawn(async move {
                    report.end(answer.await);
                }),
                is_delivered: false,
            });
        }
    }

    /// The next work that has ended, without waiting. What was cancelled never comes, even when its answer
    /// was already on the way. Its request is held until its tag is [acknowledged](Self::acknowledge).
    pub fn ended(&mut self) -> Option<Ended<R, A>> {
        loop {
            let (ticket, answer) = self.ended.try_recv().ok()?;
            if let Some(ended) = self.claim(ticket, answer) {
                return Some(ended);
            }
        }
    }

    /// Says that the answer `tag` names is applied, so its request is done: wanted again, it is a new one.
    pub fn acknowledge(&mut self, tag: DeliveryTag) {
        self.running
            .retain(|job| job.ticket != tag.0 || !job.is_delivered);
    }

    fn claim(&mut self, ticket: u64, answer: Option<A>) -> Option<Ended<R, A>> {
        let job = self.running.iter_mut().find(|job| job.ticket == ticket)?;
        job.is_delivered = true;
        Some(Ended {
            request: job.request.clone(),
            answer,
            tag: DeliveryTag(ticket),
        })
    }
}

impl<R: fmt::Debug, A> fmt::Debug for Jobs<R, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let running = self.running.iter().map(|job| &job.request);
        f.debug_list().entries(running).finish()
    }
}

/// Travels with the work, and reports when it is dropped, however the work ends.
struct Report<A> {
    ticket: u64,
    answer: Option<A>,
    sender: Sender<(u64, Option<A>)>,
    wake: Wake,
}

impl<A> Report<A> {
    fn end(mut self, answer: A) {
        self.answer = Some(answer);
    }
}

impl<A> Drop for Report<A> {
    fn drop(&mut self) {
        _ = self.sender.send((self.ticket, self.answer.take()));
        (self.wake)();
    }
}
