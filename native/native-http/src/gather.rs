//! Several pieces of work at once, up to a limit.

use std::num::NonZeroUsize;
use std::time::Duration;

use futures_util::stream::{self, StreamExt};
use tokio::time::{Instant, timeout_at};

/// Runs all of `work`, at most `at_once` pieces of it at a time, and gives their results in the order
/// of the work, whichever ends first. Dropping it cancels what runs, and the rest never starts.
pub async fn gather<F: Future>(at_once: NonZeroUsize, work: Vec<F>) -> Vec<F::Output> {
    stream::iter(work).buffered(at_once.get()).collect().await
}

/// The same, for `limit` in all at the most: what hasn't ended by then is cancelled or never starts, and gives `None`.
/// It panics outside a [`Runtime`](crate::runtime::Runtime).
pub async fn gather_within<F: Future>(
    at_once: NonZeroUsize,
    limit: Duration,
    work: Vec<F>,
) -> Vec<Option<F::Output>> {
    let end = Instant::now() + limit;
    let each = |piece: F| async move {
        if Instant::now() >= end {
            return None;
        }
        timeout_at(end, piece).await.ok()
    };
    gather(at_once, work.into_iter().map(each).collect()).await
}
