//! Whether the service is there, as a client's requests find it, and how long a read that is to try again waits.
//!
//! **Owns** that one fact for a [`Client`](crate::client::Client) and its clones, which all their requests tell it: no
//! answer, a certificate that the system refuses, or one of 502, 503 and 504, by which a gateway or the service itself says
//! that nothing serves now (RFC 9110, 15.6), says that it is away; the next other answer, whatever its status, says that it is back. A stream that opens
//! and breaks off again was answered, so that says nothing. **Derives** from it when a [`Rest`] is over.
//!
//! The waits are a stream's reconnection time and the exponential backoff that the WHATWG's standard for event streams
//! leaves to its reader, each up to a [quarter](JITTER) longer by chance, so that all the clients of a service that went
//! away don't come back at once. What is added to that is the return: once the service is back, whoever waits needn't
//! wait for its clock. Where only a new start of the client can help, no clock ends a rest: an authority that the system
//! doesn't trust, on a system whose trust is read once. What the service itself asked for by `Retry-After` stands until it is over.
//!
//! # Limits
//!
//! Whatever ends its rests, a read tries again no sooner than the least that it names after its last try failed, once
//! for each, so a service that comes and goes is asked no more often than that by each read. Only a person who asks to try
//! again is quicker, once for each time they ask. The longest that a service can have a read wait is
//! [`LONGEST_ASKED`] and what chance adds, 375 s in all.

use std::time::{Duration, Instant};

use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use native_core::error::{Distrust, Error};

use crate::runtime::{Watched, pause};
use crate::transport::TRUST_IS_READ_ONCE;

/// The longest wait that a service's `Retry-After` is followed for, to which chance adds a [quarter](JITTER) at the most.
pub const LONGEST_ASKED: Duration = Duration::from_secs(300);
/// Which part of a wait chance may add to it.
pub const JITTER: u32 = 4;

#[derive(Debug, Clone, Copy, Default)]
struct Known {
    is_away: bool,
    /// How often it came back.
    returns: u64,
    /// How often a person asked to try again.
    asks: u64,
}

/// Whether the service is there.
#[derive(Debug, Default)]
pub(crate) struct Presence {
    known: Watched<Known>,
}

impl Presence {
    /// Takes the status of an answer.
    pub(crate) fn answered(&self, status: u16) {
        if matches!(status, 502..=504) {
            self.is_away();
            return;
        }
        self.known.change(|known| {
            let is_back = std::mem::take(&mut known.is_away);
            known.returns += u64::from(is_back);
            is_back
        });
    }

    /// Takes what came of a request that has no answer.
    pub(crate) fn failed(&self, error: &Error) {
        if matches!(
            error,
            Error::Network(_) | Error::Untrusted { .. } | Error::Timeout
        ) {
            self.is_away();
        }
    }

    fn is_away(&self) {
        self.known.change(|known| {
            known.is_away = true;
            false
        });
    }

    /// Ends every rest, since a person asked to try again.
    pub(crate) fn ask(&self) {
        self.known.change(|known| {
            known.asks += 1;
            true
        });
    }

    /// A rest that begins now, after `error`.
    pub(crate) fn rest(&self, error: &Error, wait: Duration, least: Duration) -> Rest {
        let asked = asked_wait(error).unwrap_or_default();
        let wait = wait.max(least).max(asked);
        let is_for_a_new_start = TRUST_IS_READ_ONCE
            && matches!(
                error,
                Error::Untrusted {
                    why: Distrust::UnknownAuthority,
                    ..
                }
            );
        let since = Instant::now();
        let known = self.known.get();
        Rest {
            until: (!is_for_a_new_start).then(|| since + wait + by_chance(wait / JITTER)),
            soonest: since + least,
            spread: by_chance(least / JITTER),
            // It was asked for this request, and an answer to another says nothing of that.
            is_held: !asked.is_zero(),
            returns: known.returns,
            asks: known.asks,
        }
    }

    /// Waits until `rest` is over. Cancelling this loses nothing.
    pub(crate) async fn is_over(&self, rest: &mut Rest) {
        let left = async |until: Option<Instant>| match until {
            Some(until) => pause(until.saturating_duration_since(Instant::now())).await,
            None => std::future::pending().await,
        };
        let (returns, asks, is_held) = (rest.returns, rest.asks, rest.is_held);
        let is_back = move |known: &Known| known.returns != returns && !is_held;
        let is_asked = move |known: &Known| known.asks != asks;
        let ended = |known: &Known| is_asked(known) || is_back(known);
        if self.known.until(ended, left(rest.until)).await && !is_asked(&self.known.get()) {
            let at = Instant::now().max(rest.soonest) + rest.spread;
            rest.until = Some(rest.until.map_or(at, |until| until.min(at)));
            // It ends by a person's word alone from here, or by its time.
            rest.is_held = true;
            _ = self.known.until(is_asked, left(rest.until)).await;
        }
    }
}

/// How long a read waits before it tries again.
#[derive(Debug, Clone)]
pub struct Rest {
    /// None where no clock ends it.
    until: Option<Instant>,
    /// Before this, only a person's word ends it.
    soonest: Instant,
    /// How long after the service is back it tries, so that all who wait don't at once.
    spread: Duration,
    /// Whether the service's return doesn't end it.
    is_held: bool,
    returns: u64,
    asks: u64,
}

/// How long the service asked to be left alone, by `Retry-After`, and no longer than [`LONGEST_ASKED`].
pub(crate) fn asked_wait(error: &Error) -> Option<Duration> {
    match error {
        Error::Refused(problem) => {
            Some(Duration::from_secs(problem.retry_after?.into()).min(LONGEST_ASKED))
        }
        _ => None,
    }
}

/// Any time up to `most`.
fn by_chance(most: Duration) -> Duration {
    let mut bytes = [0; 4];
    // Without chance it is none, and the wait is as long as was asked.
    _ = SystemRandom::new().fill(&mut bytes);
    most.mul_f64(f64::from(u32::from_ne_bytes(bytes)) / f64::from(u32::MAX))
}
