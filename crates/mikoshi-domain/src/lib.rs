//! Mikoshi's entities, and the operations over them, for any native client.
//!
//! Each domain is one service over a [`Client`](native_sdk::client::Client):
//! [`contexts::Contexts`], [`items::Items`], and [`search::Searches`]. Each of their methods is one
//! operation. It takes and returns plain data, holds no state, and knows nothing of who called it, so
//! a view, a key, a test, a command line, and another app use it unchanged. A service's queries and
//! its commands are separate `impl` blocks, and a read-only client refuses every command before it
//! reaches the network.
//!
//! # What the service sends
//!
//! An answer is read once, here, into types that can't hold what the service could never mean.
//!
//! - A **word this client doesn't know**, such as a new ingest state, is kept as the type's `Unknown`,
//!   so a newer service's list still shows.
//! - A **stored filter** or an **analysis's origin** in a form this client doesn't know is marked as
//!   unreadable, and its context or item still reads.
//! - A member this client doesn't know is passed over.
//! - A **broken promise** fails the whole read: an id that isn't one, a missing member, a context
//!   other than the root with no parent. Leaving out the entry would hide it from a person.
//!
//! The client's [`Options`](native_sdk::client::Options) bound every read in bytes and in time.
//!
//! # What it shares
//!
//! `native-sdk`'s [`Client`](native_sdk::client::Client), [`Page`](native_sdk::page::Page),
//! [`Pages`](native_sdk::page::Pages), and [`Error`](native_sdk::error::Error) are in this interface
//! by design: they are what every client's crates share. The crates for ids, times, and JSON aren't.

mod word;

pub mod contexts;
pub mod digest;
pub mod error;
pub mod filter;
pub mod id;
pub mod items;
pub mod occurrence;
pub mod paging;
pub mod search;
pub mod time;
