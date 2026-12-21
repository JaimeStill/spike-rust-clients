//! Waiting on one thread for work that ends on others.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Instant;

/// A bell that work rings when there is something to take. Its clones are the same bell. One that rings while
/// nobody waits is heard by the next wait.
#[derive(Debug, Clone, Default)]
pub struct Bell(Arc<(Mutex<bool>, Condvar)>);

impl Bell {
    /// Rings it. It never blocks for long, so a `wake` can.
    pub fn ring(&self) {
        let (has_rung, waiting) = &*self.0;
        *has_rung.lock().unwrap_or_else(PoisonError::into_inner) = true;
        waiting.notify_one();
    }

    /// Waits until it rings, and says whether it did before `deadline`. It is for tests and command lines: a UI
    /// thread never calls it.
    pub fn wait(&self, deadline: Instant) -> bool {
        let (has_rung, waiting) = &*self.0;
        let held = has_rung.lock().unwrap_or_else(PoisonError::into_inner);
        let left = deadline.saturating_duration_since(Instant::now());
        let waited = waiting.wait_timeout_while(held, left, |has_rung| !*has_rung);
        let (mut held, _) = waited.unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *held)
    }
}
