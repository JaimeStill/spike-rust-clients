//! The work a state waits for, one piece for each request.
//!
//! The state says what it waits for, and [`Jobs::keep`] makes that so: it starts what is missing and cancels
//! what nobody waits for any more. So a read that a newer one replaced ends by itself, and no caller has to
//! remember to cancel it.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use native_sdk::runtime::{Runtime, Task};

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
}

/// A request whose work has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended<R, A> {
    /// The request.
    pub request: R,
    /// Its answer, or `None` when the work panicked or its runtime ended first.
    pub answer: Option<A>,
}

impl<R: PartialEq, A: Send + 'static> Jobs<R, A> {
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
    /// run yet. It returns at once.
    pub fn keep<F>(&mut self, wanted: Vec<R>, work: impl Fn(&R) -> F)
    where
        F: Future<Output = A> + Send + 'static,
    {
        self.running.retain(|job| wanted.contains(&job.request));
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
            });
        }
    }

    /// The next work that has ended, without waiting. What was cancelled never comes, even when its answer
    /// was already on the way.
    pub fn ended(&mut self) -> Option<Ended<R, A>> {
        loop {
            let (ticket, answer) = self.ended.try_recv().ok()?;
            if let Some(ended) = self.claim(ticket, answer) {
                return Some(ended);
            }
        }
    }

    /// The next work that has ended, waiting for it until `deadline`. It is for tests and command lines: a
    /// UI thread never calls it.
    pub fn wait(&mut self, deadline: Instant) -> Option<Ended<R, A>> {
        loop {
            if self.running.is_empty() {
                return None;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let (ticket, answer) = self.ended.recv_timeout(left).ok()?;
            if let Some(ended) = self.claim(ticket, answer) {
                return Some(ended);
            }
        }
    }

    fn claim(&mut self, ticket: u64, answer: Option<A>) -> Option<Ended<R, A>> {
        let index = self.running.iter().position(|job| job.ticket == ticket)?;
        let request = self.running.swap_remove(index).request;
        Some(Ended { request, answer })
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
