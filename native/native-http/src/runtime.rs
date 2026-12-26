//! The threads the client's futures run on, and the tasks that own them.
//!
//! The composition root makes one [`Runtime`] and keeps it. A UI thread only spawns on it: the work
//! hands its results back through whatever the caller gave it, such as a channel.
//!
//! This is the one module that names the async runtime.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, OnceLock, Weak};
use std::task::Poll;
use std::time::Duration;

use tokio::runtime::{Builder, Handle};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinHandle;

use native_core::error::Error;

const WORKERS: usize = 2;

/// Where work is done that keeps a processor busy and takes much memory, such as decoding: apart from the futures, and
/// one piece at a time, so that the program takes no more for it than one piece does.
#[derive(Debug, Clone)]
pub struct Bench {
    turn: Arc<Semaphore>,
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            turn: Arc::new(Semaphore::new(1)),
        }
    }
}

/// Whether anybody still waits for work that has begun, for the work to ask as it goes.
#[derive(Debug)]
pub struct Wanted(Weak<()>);

impl Wanted {
    /// Whether somebody does. Once nobody does, nobody will again.
    pub fn is_so(&self) -> bool {
        self.0.strong_count() > 0
    }
}

impl Bench {
    /// Runs `work` once what came before it is done. Work that is dropped while it waits never begins. A thread can't be
    /// stopped from outside, so work that has begun holds up the next until it ends, and asks what it is given whether it
    /// is still [`Wanted`].
    pub async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Wanted) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let turn = Arc::clone(&self.turn).acquire_owned().await;
        let turn = turn.map_err(|error| Error::Setup(error.to_string()))?;
        // It goes with whoever waits here.
        let waits = Arc::new(());
        let wanted = Wanted(Arc::downgrade(&waits));
        let done = blocking(move || {
            let _turn = turn;
            work(&wanted)
        });
        let done = done.await;
        drop(waits);
        done
    }
}

/// A small pool of threads for the client's futures. Dropping it cancels whatever still runs, and
/// doesn't wait.
#[derive(Debug)]
pub struct Runtime {
    handle: Handle,
    pool: Option<tokio::runtime::Runtime>,
}

impl Runtime {
    /// Starts the threads.
    pub fn new() -> Result<Self, Error> {
        let pool = Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .thread_name("native-http")
            .enable_io()
            .enable_time()
            .build()
            .map_err(|error| Error::Setup(error.to_string()))?;
        Ok(Self {
            handle: pool.handle().clone(),
            pool: Some(pool),
        })
    }

    /// Runs `work` on the pool and returns at once with the task that owns it.
    #[must_use = "dropping the task cancels its work"]
    pub fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) -> Task {
        let end = Arc::new(OnceLock::new());
        let record = Record(Arc::clone(&end));
        let work = self.handle.spawn(async move {
            let record = record;
            work.await;
            _ = record.0.set(End::Finished);
        });
        Task { work, end }
    }

    /// Runs `work` and blocks the calling thread until it ends, for tests and command-line tools. A
    /// UI thread never calls this.
    pub fn block_on<F: Future>(&self, work: F) -> F::Output {
        self.handle.block_on(work)
    }
}

impl Drop for Runtime {
    /// The pool's own drop would wait for a name lookup in progress, and this may be the UI thread.
    fn drop(&mut self) {
        if let Some(pool) = self.pool.take() {
            pool.shutdown_background();
        }
    }
}

/// Work running on a [`Runtime`]. Dropping it cancels the work.
#[derive(Debug)]
pub struct Task {
    work: JoinHandle<()>,
    end: Arc<OnceLock<End>>,
}

/// How a [`Task`]'s work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It ran to its end.
    Finished,
    /// It panicked.
    Panicked,
    /// Its [`Runtime`] was dropped first.
    Cancelled,
}

impl Task {
    /// How the work ended, or `None` while it runs.
    pub fn end(&self) -> Option<End> {
        self.end.get().copied()
    }
}

/// Travels with a task's work, and is dropped with it however it ends.
struct Record(Arc<OnceLock<End>>);

impl Drop for Record {
    fn drop(&mut self) {
        // A finished task has already said so, and the first word stands.
        _ = self.0.set(if std::thread::panicking() {
            End::Panicked
        } else {
            End::Cancelled
        });
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        self.work.abort();
    }
}

/// Runs `work` for at most `limit`. With no time left it is still polled once, and that poll decides.
/// The runtime's own timer needs a second poll to notice, which never comes to a caller that cancels
/// after each one.
pub(crate) async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    if limit.is_zero() {
        let mut work = pin!(work);
        return poll_fn(|context| match work.as_mut().poll(context) {
            Poll::Pending => Poll::Ready(Err(Error::Timeout)),
            ready => ready,
        })
        .await;
    }
    tokio::time::timeout(limit, work)
        .await
        .unwrap_or(Err(Error::Timeout))
}

/// A value that several futures wait on to change.
#[derive(Debug)]
pub(crate) struct Watched<T>(watch::Sender<T>);

impl<T: Default> Default for Watched<T> {
    fn default() -> Self {
        Self(watch::Sender::default())
    }
}

impl<T: Copy> Watched<T> {
    pub(crate) fn get(&self) -> T {
        *self.0.borrow()
    }

    /// Changes it. `change` says whether that is anything to those who wait.
    pub(crate) fn change(&self, change: impl FnOnce(&mut T) -> bool) {
        self.0.send_if_modified(change);
    }

    /// Waits until `is_so` holds of it, or `end` is over, and says whether it was the first.
    pub(crate) async fn until(
        &self,
        is_so: impl Fn(&T) -> bool,
        end: impl Future<Output = ()>,
    ) -> bool {
        let mut values = self.0.subscribe();
        // The sender is borrowed here, so it isn't dropped meanwhile.
        let mut held = pin!(values.wait_for(|value| is_so(value)));
        let mut end = pin!(end);
        poll_fn(|context| match held.as_mut().poll(context) {
            Poll::Ready(_) => Poll::Ready(true),
            Poll::Pending => end.as_mut().poll(context).map(|()| false),
        })
        .await
    }
}

/// Waits for `length`, such as before sending something again. It panics outside a [`Runtime`].
pub async fn pause(length: Duration) {
    tokio::time::sleep(length).await;
}

/// Begins what answers by a call from a thread of its own, such as a dialog of the system's, and waits for that. `begin` may
/// block for a moment, and what it returns is held until the answer has come or this is dropped. Where the call is let go
/// of and never made, this is [`Error::Ended`].
pub async fn called<T: Send + 'static, H: Send + 'static>(
    begin: impl FnOnce(Box<dyn FnOnce(T) + Send>) -> H + Send + 'static,
) -> Result<T, Error> {
    let (tell, told) = tokio::sync::oneshot::channel();
    let begun = blocking(move || Ok(begin(Box::new(move |it| _ = tell.send(it)))));
    let held = begun.await?;
    let answer = told.await;
    drop(held);
    answer.map_err(|_| Error::Ended)
}

/// Runs `work`, which blocks, where it holds up no other future. Reading and writing files is such work, and
/// a file on a network share can take minutes. Cancelling this doesn't stop `work`, so each piece is short.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        Err(_) => Err(Error::Setup("the runtime is shutting down".to_owned())),
    }
}
