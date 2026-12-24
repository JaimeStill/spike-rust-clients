//! How a program starts its parts in layers, stops them in reverse, runs as one copy, and takes orders from its reactors.
//!
//! # Purpose
//!
//! What a program's composition root runs its parts by, in layer 2 (`docs/layers.md`), on the standard library alone.
//! The [`lifecycle::Lifecycle`] starts the subsystems that the root declares and shuts them down again, and an
//! [`instance::Instance`] is the subsystem that lets one copy run for each person. By [`orders::orders`], the threads that
//! wait on something outside, the program's Reactors, ask it to act, in its own words. A [`worker::Worker`] is a
//! subsystem's own thread, whose end is waited for within a time.
//!
//! # Owns, derives, keeps
//!
//! The coordinator owns the subsystems while they run, and derives their order from what each needs. An instance owns
//! the claim on being the one copy, a lock and a socket in the folder that the root names. Neither keeps anything once
//! the run has ended: the lock's empty file stays, and says nothing without the lock. Where a subsystem was late to
//! shut down, what it needs stays until the process ends, the claim with it.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`lifecycle::Lifecycle::layers`], the order the subsystems start in.
//! - **Commands:** [`lifecycle::Lifecycle::run`], which runs the program once.
//!   [`orders::Orders::send`] carries a program's own.
//! - **Events:** none; how the run ended is what it returns, [`lifecycle::Ended`].
//! - **Reactors:** an [`instance::Instance`], woken by another launch, which calls what the root gave it.
//!
//! What a subsystem is told to do beside starting and stopping, and what it tells, is its own interface and never the
//! coordinator's: [`lifecycle::Start`] and [`lifecycle::Shutdown`] say nothing of either.
//!
//! # Lets through
//!
//! Nothing: it has no dependencies.
//!
//! # Limits
//!
//! - Subsystems start one at a time, and the coordinator calls every one on the thread that runs it.
//! - Each subsystem is given a moment by which to have shut down. One that ignores it and blocks still holds up those
//!   after it: a call can't be left from outside.
//! - A thread that hangs can't be stopped. It is let go of, and ends with the process.
//! - A second launch hands over by a Unix socket. Without one it waits for the lock, and then says that the program
//!   runs.
//! - An inbox holds what is sent until it is taken, with no limit on how much: a Reactor sends seldom, and the program
//!   takes everything each time it wakes.
//! - A handover is read up to a stated length and within 2 seconds.

pub mod instance;
pub mod lifecycle;
pub mod orders;
pub mod worker;
