//! The latest events, as they came.

use std::collections::VecDeque;
use std::ops::Index;

use super::signal::Signal;
use crate::entry::Entry;
use crate::time::Timestamp;

/// How many events are kept: over twice what the largest job of a service of our own had.
pub const KEPT_EVENTS: usize = 5_000;

/// How many bytes the kept events take, about. That many of the usual size take half of it.
pub const KEPT_BYTES: usize = 32 << 20;

/// An event as it arrived.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    /// Its place among all that were read, counted from 1, which it keeps when others are let go of.
    pub number: u64,
    /// When it arrived.
    pub at: Timestamp,
    /// The event, or why it can't be read.
    pub event: Entry<Signal, String>,
}

impl Arrival {
    fn weight(&self) -> usize {
        match &self.event {
            Ok(signal) => signal.weight(),
            Err(unreadable) => {
                let id = unreadable.id.as_ref().map_or(0, String::len);
                size_of::<Self>() + id + unreadable.reason.len()
            }
        }
    }
}

/// The latest events, the oldest of them first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Log {
    kept: VecDeque<Arrival>,
    bytes: usize,
    read: u64,
}

/// One of them by its place among those that are kept, for who counted them.
///
/// # Panics
///
/// Where there is none. [`Log::get`] says so instead.
impl Index<usize> for Log {
    type Output = Arrival;

    fn index(&self, index: usize) -> &Arrival {
        &self.kept[index]
    }
}

impl Log {
    pub(super) fn put(&mut self, event: Entry<Signal, String>, at: Timestamp) {
        self.read += 1;
        let number = self.read;
        let arrival = Arrival { number, at, event };
        self.bytes += arrival.weight();
        self.kept.push_back(arrival);
        while self.kept.len() > KEPT_EVENTS || self.bytes > KEPT_BYTES {
            let Some(oldest) = self.kept.pop_front() else {
                break;
            };
            self.bytes -= oldest.weight();
        }
    }

    /// How many events were read, those included that aren't kept any more.
    pub fn read(&self) -> u64 {
        self.read
    }

    /// How many are kept.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// One of them, by its place among those that are kept.
    pub fn get(&self, index: usize) -> Option<&Arrival> {
        self.kept.get(index)
    }

    /// All that are kept.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Arrival> + ExactSizeIterator {
        self.kept.iter()
    }
}
