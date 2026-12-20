//! The threads the client's futures run on, and the tasks that own them.
//!
//! The composition root makes one [`Runtime`] and keeps it. A UI thread only spawns on it: the work
//! hands its results back through whatever the caller gave it, such as a channel.
//!
//! This is the one module that names the async runtime.

use std::future::Future;
use std::time::{Duration, Instant};

use tokio::runtime::{Builder, Handle};
use tokio::task::JoinHandle;

use crate::error::Error;

const WORKERS: usize = 2;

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
            .thread_name("native-sdk")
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
        Task(self.handle.spawn(work))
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
pub struct Task(JoinHandle<()>);

impl Task {
    /// Whether the work has ended, by finishing, by panicking, or by being cancelled.
    pub fn is_finished(&self) -> bool {
        self.0.is_finished()
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    tokio::time::timeout(limit, work)
        .await
        .unwrap_or(Err(Error::Timeout))
}

pub(crate) async fn until(moment: Instant) {
    tokio::time::sleep_until(moment.into()).await;
}
