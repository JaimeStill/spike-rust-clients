//! Mikoshi's entities, and the operations over them, for any native client.
//!
//!
//! Each domain is one service over a [`Client`](native_http::client::Client):
//! [`contexts::Contexts`], [`items::Items`], [`search::Searches`], [`chat::Sessions`], [`rules::Rules`],
//! [`events::Events`], and [`uploads::Uploads`]. Each of their methods is one
//! operation. It takes and returns plain data, holds no state, and knows nothing of who called it, so
//! a view, a key, a test, a command line, and another app use it unchanged. A service's queries and
//! its commands are separate `impl` blocks, and a read-only client refuses every command before it
//! reaches the network.
//!
//! [`content`] says what an item's file is shown as, and makes its text ready to show. [`legible`] sets out what an agent
//! wrote for a tool, and [`hidden`] marks the characters that change how what comes from outside shows.
//!
//! # What the service sends
//!
//! An answer is read once, here, into types that can't hold what the service could never mean.
//!
//! - A **word this client doesn't know**, such as a new ingest state, is kept as the type's `Unknown`.
//! - An **optional part it can't read**, a stored filter or an analysis's origin, is marked as
//!   unreadable, and its context or item still reads.
//! - A **member it doesn't know** is passed over.
//! - A **broken promise**, such as an id that isn't one or a missing member, costs an entry of a list
//!   its own row: an [`Unreadable`](entry::Unreadable) in its place, with its id if that could be read.
//!   A read of one thing fails.
//!
//! - An **operation that an older service hasn't got** is refused as [`Error::Lacks`](error::Error::Lacks), which says that and
//!   nothing about what was asked for.
//!
//! An event of an answer, or of the service, is read the same way: one that breaks a promise is named in
//! its place, and the ones after it still come.
//!
//! The client's [`Options`](native_http::client::Options) bound every read in bytes and in time.
//!
//! # What it shares
//!
//! `native-http`'s [`Client`](native_http::client::Client), [`Page`](native_core::page::Page),
//! [`PageRequest`](native_core::page::PageRequest), and [`Error`](native_core::error::Error) are in this interface
//! by design: they are what every client's crates share. The crates for ids, times, and JSON aren't.

pub mod chat;
pub mod content;
pub mod contexts;
pub mod digest;
pub mod entry;
pub mod error;
pub mod events;
pub mod filter;
pub mod hidden;
pub mod id;
mod ingest;
pub mod items;
pub mod legible;
pub mod occurrence;
pub mod operation;
pub mod phrase;
pub mod rules;
pub mod search;
pub mod signals;
pub mod stages;
pub mod story;
pub mod time;
pub mod uploads;
pub mod word;
