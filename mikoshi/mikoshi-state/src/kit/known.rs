//! What some work has told, for other work to wait for.

use std::fmt;
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

/// The last value told under each key. Its clones are the same.
pub struct Known<K, V>(Arc<Mutex<Held<K, V>>>);

struct Held<K, V> {
    told: Vec<(K, V)>,
    waiting: Vec<Waker>,
}

impl<K: PartialEq, V> Known<K, V> {
    /// Takes `value` in the place of what was told under `key` before, or forgets that for `None`, and wakes
    /// whoever waits.
    pub fn tell(&self, key: K, value: Option<V>) {
        let mut held = self.held();
        held.told.retain(|(known, _)| *known != key);
        held.told.extend(value.map(|value| (key, value)));
        let waiting = std::mem::take(&mut held.waiting);
        drop(held);
        waiting.into_iter().for_each(Waker::wake);
    }

    /// Waits until what is told under `key` `is_enough`.
    pub async fn until(&self, key: &K, is_enough: impl Fn(&V) -> bool) {
        poll_fn(|context| {
            let mut held = self.held();
            let mut told = held.told.iter();
            if told.any(|(known, value)| known == key && is_enough(value)) {
                return Poll::Ready(());
            }
            if !held.waiting.iter().any(|it| it.will_wake(context.waker())) {
                held.waiting.push(context.waker().clone());
            }
            Poll::Pending
        })
        .await;
    }

    fn held(&self) -> MutexGuard<'_, Held<K, V>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<K, V> Default for Known<K, V> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Held {
            told: Vec::new(),
            waiting: Vec::new(),
        })))
    }
}

impl<K, V> Clone for Known<K, V> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<K, V> fmt::Debug for Known<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Known").finish_non_exhaustive()
    }
}
