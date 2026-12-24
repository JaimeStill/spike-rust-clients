//! What a program's Reactors ask of it: plain data sent from any thread, which the program takes when it is next awake.
//!
//! **Owns** the orders on their way, from when each is sent until it is taken. **Keeps** nothing else. What an order
//! is belongs to the program, and so does what wakes it.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

/// Where a Reactor sends its orders, and how it wakes the program to take them.
pub struct Orders<O> {
    to: Sender<O>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl<O> Clone for Orders<O> {
    /// Another way to the same inbox, for another Reactor.
    fn clone(&self) -> Self {
        Self {
            to: self.to.clone(),
            wake: Arc::clone(&self.wake),
        }
    }
}

/// Where the program takes the orders from.
pub struct Inbox<O>(Receiver<O>);

impl<O> Inbox<O> {
    /// The orders sent since, oldest first. It never blocks.
    pub fn take(&self) -> Vec<O> {
        self.0.try_iter().collect()
    }
}

/// A way for Reactors to send orders to the program, which `wake` wakes to take them; `wake` must not block.
pub fn orders<O>(wake: Arc<dyn Fn() + Send + Sync>) -> (Orders<O>, Inbox<O>) {
    let (to, from) = std::sync::mpsc::channel();
    (Orders { to, wake }, Inbox(from))
}

impl<O> Orders<O> {
    /// Sends `order` and wakes the program. `false` once the inbox is gone, after which nobody will take one again.
    pub fn send(&self, order: O) -> bool {
        let is_sent = self.to.send(order).is_ok();
        (self.wake)();
        is_sent
    }
}
