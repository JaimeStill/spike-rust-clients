//! The Reactors: entry points woken by an occurrence rather than a caller, declared in the root and run by the
//! coordinator. Each acts only by sending an [`Order`] to the window, whose thread runs it as it runs a key or a
//! click.
//!
//! **Owns** each Reactor's thread, from its start to its shutdown. **Derives** whether the catalog changed from the
//! names, sizes, and times of the files in its folders, and keeps the last of those to compare.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use native_catalog::{Following, follow_scheme};
use native_components::tokens::Scheme;

use crate::lifecycle::{Failure, Shutdown, Start};

/// What a Reactor asks the window to do: a Command of the shell's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Read the sets again, since a file of them changed. Sending it twice is safe.
    ReadSets,
    /// The system prefers this scheme now, which a person who chose the system's sees. Sending it twice is safe.
    Prefer(Scheme),
}

/// Where a Reactor sends its orders, and how it wakes the window to take them.
#[derive(Clone)]
pub struct Orders {
    to: Sender<Order>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// Where the window takes the orders from.
pub struct Inbox(Receiver<Order>);

impl Inbox {
    /// The orders sent since, oldest first. It never blocks.
    pub fn take(&self) -> Vec<Order> {
        self.0.try_iter().collect()
    }
}

/// A way for Reactors to send orders to the window, which `wake` wakes to take them; `wake` must not block.
pub fn orders(wake: Arc<dyn Fn() + Send + Sync>) -> (Orders, Inbox) {
    let (to, from) = std::sync::mpsc::channel();
    (Orders { to, wake }, Inbox(from))
}

impl Orders {
    fn send(&self, order: Order) -> bool {
        let is_sent = self.to.send(order).is_ok();
        (self.wake)();
        is_sent
    }
}

/// Watches the folders of a person's sets and of the system's, and asks for them to be read again when a file
/// in them is added, changed, or removed. It looks every `every`, since a change a person makes by hand is seldom
/// and a second is soon enough.
pub struct CatalogWatcher {
    folders: Vec<PathBuf>,
    every: Duration,
    orders: Orders,
    watching: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}

impl CatalogWatcher {
    /// One that looks at `folders` every `every`, and sends to `orders`.
    pub fn new(folders: Vec<PathBuf>, every: Duration, orders: Orders) -> Self {
        Self {
            folders,
            every,
            orders,
            watching: None,
        }
    }

    /// Has it look now rather than at its next turn, as a system's notice of a change in a folder would. It does
    /// nothing before it starts.
    pub fn nudge(&self) {
        if let Some((_, thread)) = &self.watching {
            thread.thread().unpark();
        }
    }
}

/// What a folder holds, as far as the catalog could tell a change: each file's name, size, and last change.
fn seen(folders: &[PathBuf]) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
    let mut seen = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                seen.push((entry.path(), meta.len(), meta.modified().ok()));
            }
        }
    }
    seen.sort();
    seen
}

impl Start for CatalogWatcher {
    fn start(&mut self) -> Result<(), Failure> {
        let is_over = Arc::new(AtomicBool::new(false));
        let over = Arc::clone(&is_over);
        let (folders, every, orders) = (self.folders.clone(), self.every, self.orders.clone());
        // What is there as it starts, so that a change made right after is seen as one.
        let mut last = seen(&folders);
        let thread = std::thread::Builder::new()
            .name("mikoshi-catalog".to_owned())
            .spawn(move || {
                while !over.load(Ordering::Acquire) {
                    std::thread::park_timeout(every);
                    let now = seen(&folders);
                    if now != last && !over.load(Ordering::Acquire) {
                        last = now;
                        if !orders.send(Order::ReadSets) {
                            return;
                        }
                    }
                }
            })
            .map_err(|error| Failure::Failed(format!("can't watch the sets: {error}")))?;
        self.watching = Some((is_over, thread));
        Ok(())
    }
}

impl Shutdown for CatalogWatcher {
    fn shutdown(&mut self) -> Result<(), Failure> {
        if let Some((is_over, thread)) = self.watching.take() {
            is_over.store(true, Ordering::Release);
            thread.thread().unpark();
            _ = thread.join();
        }
        Ok(())
    }
}

/// Follows whether the system prefers light or dark, and tells the window each time it changes, the first time as it
/// is.
pub struct SchemeWatcher {
    /// What stands in for the system's, which is then not asked, as for a capture.
    stand_in: Option<Scheme>,
    orders: Orders,
    following: Option<Following>,
}

impl SchemeWatcher {
    /// One that sends to `orders` what the system prefers, or `stand_in` once in its place.
    pub fn new(stand_in: Option<Scheme>, orders: Orders) -> Self {
        Self {
            stand_in,
            orders,
            following: None,
        }
    }
}

impl Start for SchemeWatcher {
    /// It never waits for the desktop: the window opens light where that hasn't answered by then.
    fn start(&mut self) -> Result<(), Failure> {
        let orders = self.orders.clone();
        match self.stand_in {
            Some(scheme) => _ = orders.send(Order::Prefer(scheme)),
            None => {
                let tell = move |scheme| orders.send(Order::Prefer(scheme));
                self.following = Some(follow_scheme(tell));
            }
        }
        Ok(())
    }
}

impl Shutdown for SchemeWatcher {
    fn shutdown(&mut self) -> Result<(), Failure> {
        self.following = None;
        Ok(())
    }
}
