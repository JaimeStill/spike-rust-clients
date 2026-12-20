//! A service on loopback that tests script, and Mikoshi's answers as it writes them.
//!
//! [`server`] knows no particular service, and [`answers`] holds what is Mikoshi's. Neither names a type
//! of the domain's, so the domain's own tests can use both. It is for tests alone: what goes wrong in it
//! panics, and so fails the test that uses it.

#![allow(
    clippy::unwrap_used,
    reason = "this crate is the support module of several crates' tests, and a panic fails the test"
)]

pub mod answers;
pub mod server;
