//! A service on loopback that tests script, and Mikoshi's answers as it writes them.
//!
//! [`server`], [`shrink`], [`tls`] and [`uploads`] are `native-fixture`'s, which knows no particular service, re-exported here; and
//! [`answers`], [`chat`], [`contexts`], [`ingest`], [`pages`], [`relay`], [`sessions`], and [`store`] hold what is
//! Mikoshi's. None names a type of the domain's, so the domain's own tests can use both.
//!
//! [`store::Store`] is the stand-in Mikoshi: it holds contexts, sessions, items, and uploads, and behaves as the
//! service does. A test scripts only what differs, in the `special` answer of [`store::Store::serve`]. It is for
//! tests alone: what goes wrong in it panics, and so fails the test that uses it.
//!
//! [`speaker::Quiet`] is what a sound plays by in a test and in the preview: to nobody.
//!
//! [`own::own`] is where the live tests find this experiment's own Mikoshi, and refuses any that `mise run live` didn't start.

#![allow(
    clippy::unwrap_used,
    reason = "this crate is the support module of several crates' tests, and a panic fails the test"
)]

pub mod answers;
pub mod chat;
pub mod contexts;
pub mod ingest;
pub mod own;
pub mod pages;
pub mod relay;
pub mod sessions;
pub mod speaker;
pub mod store;

pub use native_fixture::{server, shrink, tls, uploads};
