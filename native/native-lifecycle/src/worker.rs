//! A subsystem's own thread, and the wait for its end.
//!
//! **Owns** the thread from its start until it has ended, or until nobody waits for it any longer.
//!
//! The standard library can't wait for a thread with a limit, nor stop one from outside. So the thread holds one end of
//! a channel that nothing is sent on, which closes however the thread ends, by its return or by a panic, and a wait on
//! the other end has a limit. A thread that outlives the limit is let go of: it goes on until the process ends, and
//! takes what it holds with it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::{Builder, JoinHandle};
use std::time::Instant;

use crate::lifecycle::Failure;

/// Whether the thread was asked to end, which its work asks as it goes.
pub struct Over(Arc<AtomicBool>);

impl Over {
    /// Whether it was. Once it was, it stays so.
    pub fn is_so(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// A thread that ends when it is asked to.
pub struct Worker {
    thread: JoinHandle<()>,
    is_over: Arc<AtomicBool>,
    ended: Receiver<()>,
}

impl Worker {
    /// Starts `work` on a thread called `name`. It has to return soon after what it is given says that it is over.
    pub fn start(name: &str, work: impl FnOnce(&Over) + Send + 'static) -> std::io::Result<Self> {
        let is_over = Arc::new(AtomicBool::new(false));
        let over = Over(Arc::clone(&is_over));
        let (ends, ended) = channel();
        let thread = Builder::new().name(name.to_owned()).spawn(move || {
            let _ends = ends;
            work(&over);
        })?;
        Ok(Self {
            thread,
            is_over,
            ended,
        })
    }

    /// Wakes the thread where it is parked, such as to look now rather than at its next turn.
    pub fn nudge(&self) {
        self.thread.thread().unpark();
    }

    /// Asks the thread to end, wakes it where it is parked, and by `wake` where it waits for something else, and waits
    /// for its end until `by`. One that hasn't ended by then is [`Failure::Late`]; one that panicked has ended. `wake`
    /// must not block.
    pub fn stop(self, by: Instant, wake: impl FnOnce()) -> Result<(), Failure> {
        self.is_over.store(true, Ordering::Release);
        self.nudge();
        wake();
        let left = by.saturating_duration_since(Instant::now());
        if self.ended.recv_timeout(left) == Err(RecvTimeoutError::Timeout) {
            let name = self.thread.thread().name().unwrap_or("its thread");
            return Err(Failure::Late(format!("{name} didn't stop in time")));
        }
        _ = self.thread.join();
        Ok(())
    }
}
