//! A service on loopback that tests script, knowing no particular service.
//!
//! [`server`] answers what a test scripts and keeps what it was asked, and [`uploads`] serves resumable uploads as
//! every service built on go-web-sdk does. [`ledger`] keeps a list whose writes are safe to send again, by
//! idempotency keys and entity tags. `desktop` is a Linux desktop's portal, over a bus that is a test's own. [`tls`] puts TLS before any of them, with an authority of its own. It is for tests alone: what goes wrong in it panics, and so fails the test
//! that uses it.

#![allow(
    clippy::unwrap_used,
    reason = "this crate is the support module of several crates' tests, and a panic fails the test"
)]

#[cfg(target_os = "linux")]
pub mod desktop;
pub mod ledger;
pub mod server;
pub mod tls;
pub mod uploads;
