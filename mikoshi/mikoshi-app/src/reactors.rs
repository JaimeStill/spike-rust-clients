//! The Reactors: entry points woken by an occurrence rather than a caller, declared in the root and run by the
//! coordinator. Each acts only by sending an [`Order`] to the window, whose thread runs it as it runs a key or a
//! click.
//!
//! **Owns** each Reactor's thread, from its start to its shutdown. **Derives** whether the catalog changed from the
//! names, sizes, and times of the files in its folders, and keeps the last of those to compare.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use native_catalog::{Following, follow_scheme};
use native_components::tokens::Scheme;

use native_lifecycle::lifecycle::{Failure, Shutdown, Start};
use native_lifecycle::orders::Orders;
use native_lifecycle::worker::Worker;

/// What a Reactor asks the window to do: a Command of the shell's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Read the sets again, since a file of them changed. Sending it twice is safe.
    ReadSets,
    /// The system prefers this scheme now, which a person who chose the system's sees. Sending it twice is safe.
    Prefer(Scheme),
}

/// Watches the folders of a person's sets and of the system's, and asks for them to be read again when a file
/// in them is added, changed, or removed. It looks every `every`, since a change a person makes by hand is seldom
/// and a second is soon enough.
pub struct CatalogWatcher {
    folders: Vec<PathBuf>,
    every: Duration,
    orders: Orders<Order>,
    watching: Option<Worker>,
}

impl CatalogWatcher {
    /// One that looks at `folders` every `every`, and sends to `orders`.
    pub fn new(folders: Vec<PathBuf>, every: Duration, orders: Orders<Order>) -> Self {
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
        if let Some(watching) = &self.watching {
            watching.nudge();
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
        let (folders, every, orders) = (self.folders.clone(), self.every, self.orders.clone());
        // What is there as it starts, so that a change made right after is seen as one.
        let mut last = seen(&folders);
        let watching = Worker::start("mikoshi-catalog", move |over| {
            while !over.is_so() {
                std::thread::park_timeout(every);
                let now = seen(&folders);
                if now != last && !over.is_so() {
                    last = now;
                    if !orders.send(Order::ReadSets) {
                        return;
                    }
                }
            }
        });
        let failed = |error| Failure::Failed(format!("can't watch the sets: {error}"));
        self.watching = Some(watching.map_err(failed)?);
        Ok(())
    }
}

impl Shutdown for CatalogWatcher {
    /// It is late where a look at a folder hangs, as on a network share that is gone.
    fn shutdown(&mut self, by: Instant) -> Result<(), Failure> {
        match self.watching.take() {
            Some(watching) => watching.stop(by, || ()),
            None => Ok(()),
        }
    }
}

/// Follows whether the system prefers light or dark, and tells the window each time it changes, the first time as it
/// is.
pub struct SchemeWatcher {
    orders: Orders<Order>,
    following: Option<Following>,
}

impl SchemeWatcher {
    /// One that sends to `orders` what the system prefers.
    pub fn new(orders: Orders<Order>) -> Self {
        Self {
            orders,
            following: None,
        }
    }
}

impl Start for SchemeWatcher {
    /// It never waits for the desktop: the window opens light where that hasn't answered by then.
    fn start(&mut self) -> Result<(), Failure> {
        let orders = self.orders.clone();
        let tell = move |scheme| orders.send(Order::Prefer(scheme));
        self.following = Some(follow_scheme(tell));
        Ok(())
    }
}

impl Shutdown for SchemeWatcher {
    /// It never waits.
    fn shutdown(&mut self, _by: Instant) -> Result<(), Failure> {
        self.following = None;
        Ok(())
    }
}
