//! Sends a native client's requests over HTTP and TLS, runs them, and keeps its files.
//!
//! # Purpose
//!
//! The input and output half of the client, in layer 2 (`docs/layers.md`), over `native-core`'s plain data. A
//! [`client::Client`] sends requests to one base URL, and [`page`] and [`events`] read what comes back in parts.
//! [`gather`] runs several requests at once, up to a limit. An [`upload::Upload`] sends a file too large to hold,
//! and a [`download::Download`] writes one. [`mod@file`] holds the files themselves, and [`digest`] what says that
//! they are whole. [`cache`] keeps what can be fetched again, [`copies`] what other programs open, [`settings`] keeps what a person chose, [`records`]
//! what isn't finished, [`leftovers`] what a crash left half written, and [`folders`] says where each system wants
//! those. The files are here rather than in a crate of their own because they run on this crate's
//! [`runtime::Runtime`], as the network does.
//!
//! # Owns, derives, keeps
//!
//! A client owns its connections and the random origin of its run, which every [`client::Client::write`] it makes
//! carries in its key, and whether the service is there ([`presence`]). It keeps what [`settings`], [`records`], [`copies`]
//! and [`cache`] write, in the folders [`folders`] names.
//!
//! # Queries, commands, events, reactors
//!
//! A read is a query, and a request that writes is a command that carries its [`native_core::request::Write`].
//! An event stream hands out its `Event`s as they arrive; a [`events::Follow`] takes a broken one up
//! again by itself, and what reads otherwise waits to try again by [`client::Client::rest`]: [`presence`] says when
//! that is, and never to a write.
//!
//! # Lets through
//!
//! `serde`'s traits, as `native-core` does. The async runtime and the HTTP library are private to `runtime` and
//! `transport`, and no type of theirs is public.
//!
//! # Limits
//!
//! The futures here run on a [`runtime::Runtime`], which the composition root makes and owns. Dropping a future,
//! a stream, or a [`runtime::Task`] cancels its request and closes its connection. Every read from the network is
//! bounded by [`client::Options`], in bytes and in time.

pub mod cache;
pub mod client;
pub mod copies;
pub mod digest;
pub mod download;
pub mod events;
pub mod file;
pub mod folders;
pub mod gather;
pub mod leftovers;
pub mod page;
pub mod presence;
pub mod records;
pub mod runtime;
pub mod settings;
mod transport;
pub mod upload;
