//! What tests stand on: a service on loopback that they script, knowing no particular service, and a walk at random made short.
//!
//! [`server`] answers what a test scripts and keeps what it was asked, and [`uploads`] serves resumable uploads as
//! every service built on go-web-sdk does. [`ledger`] keeps a list whose writes are safe to send again, by
//! idempotency keys and entity tags. `desktop` is a Linux desktop's portal, over a bus that is a test's own. [`tls`] puts TLS before any of them, with an authority of its own.
//!
//! [`shrink`] knows no service: it cuts the steps of a random walk that fails down to the few that make it fail.
//!
//! It is for tests alone: what goes wrong in it panics, and so fails the test that uses it.

#![allow(
    clippy::unwrap_used,
    reason = "this crate is the support module of several crates' tests, and a panic fails the test"
)]

#[cfg(target_os = "linux")]
pub mod desktop;
pub mod ledger;
pub mod server;
pub mod shrink;
pub mod tls;
pub mod uploads;
