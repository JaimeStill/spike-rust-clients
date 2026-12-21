//! {{description}}.
//!
//! # Purpose
//!
//! The one concern this crate holds, and the layer it sits at (`context/layers.md`).
//!
//! # Owns, derives, keeps
//!
//! The data only this crate writes; what it works out from that data and never stores; and what it keeps between
//! runs, with where and for how long.
//!
//! # Queries, commands, events, reactors
//!
//! What a caller may ask of it without changing anything; what a caller may tell it to do; what it hands out from
//! `fn events(&mut self) -> Vec<Event>`; and what it does on its own when something outside it changes, which acts
//! only by sending commands.
//!
//! # Lets through
//!
//! Each type of a dependency that its public surface names, and why; none is the default.
//!
//! # Limits
//!
//! What it doesn't do, and the bounds in bytes and in time of everything it reads from outside the process.
