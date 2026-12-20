//! A service on loopback that tests script, and Mikoshi's answers as it writes them.
//!
//! [`server`] knows no particular service, [`uploads`] serves what every one built on go-web-sdk does, and
//! [`answers`], [`chat`], [`ingest`], and [`store`] hold what is Mikoshi's. None names a
//! type of the domain's, so the domain's own tests can use both. It is for tests alone: what goes wrong in it
//! panics, and so fails the test that uses it.

#![allow(
    clippy::unwrap_used,
    reason = "this crate is the support module of several crates' tests, and a panic fails the test"
)]

pub mod answers;
pub mod chat;
pub mod ingest;
pub mod server;
pub mod store;
pub mod uploads;
