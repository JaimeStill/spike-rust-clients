//! Several pieces of work at once, up to a limit.

use std::num::NonZeroUsize;

use futures_util::stream::{self, StreamExt};

/// Runs all of `work`, at most `at_once` pieces of it at a time, and gives their results in the order
/// of the work, whichever ends first. Dropping it cancels what runs, and the rest never starts.
pub async fn gather<F: Future>(at_once: NonZeroUsize, work: Vec<F>) -> Vec<F::Output> {
    stream::iter(work).buffered(at_once.get()).collect().await
}
