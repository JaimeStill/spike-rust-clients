//! How a program starts its parts in layers, stops them in reverse, runs as one copy, and takes orders from its reactors.
//!
//! # Purpose
//!
//! What a program's composition root runs its parts by, in layer 2 (`docs/layers.md`), on the standard library, on `libc` and `rustix` for what a child
//! asks of the system, and on `seccompiler` for what holds it to its work.
//! The [`lifecycle::Lifecycle`] starts the subsystems that the root declares and shuts them down again, and an
//! [`instance::Instance`] is the subsystem that lets one copy run for each person. By [`orders::orders`], the threads that
//! wait on something outside, the program's Reactors, ask it to act, in its own words. A [`worker::Worker`] is a
//! subsystem's own thread, whose end is waited for within a time. A [`child::Child`] is another program, started bare and
//! gone once it is dropped; within it, [`child::confine`] gives up all that its work doesn't take.
//!
//! # Owns, derives, keeps
//!
//! The coordinator owns the subsystems while they run, and derives their order from what each needs. An instance owns
//! the claim on being the one copy, a lock and a socket in the folder that the root names. The
//! claim is held until the process ends, and not only until the run does; the lock's empty file stays after that, and
//! says nothing without the lock. Where a subsystem was late to shut down, what it needs stays until the process ends too.
//! What a person is told of any of it is the program's to word: this crate hands out [`instance::Trouble`] and
//! [`lifecycle::Failure`].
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
//! Nothing.
//!
//! # Limits
//!
//! - Subsystems start one at a time, and the coordinator calls every one on the thread that runs it.
//! - Each subsystem is given a moment by which to have shut down. One that ignores it and blocks still holds up those
//!   after it: a call can't be left from outside.
//! - A thread that hangs can't be stopped. It is let go of, and ends with the process.
//! - A second launch hands over by a Unix socket. Without one it waits for the lock, and then says that
//!   another copy runs.
//! - Connecting to that socket has no limit, neither for a launch that hands over nor for the running copy, which wakes
//!   its listener so as it shuts down: the standard library has none to set. It waits only where a listener that hangs
//!   has a full queue of launches.
//! - An inbox holds what is sent until it is taken, with no limit on how much: a Reactor sends seldom, and the program
//!   takes everything each time it wakes.
//! - A child closes what was left open to it, on Unix. On macOS, and before Linux 5.9, descriptors above 65,535 aren't
//!   looked at. On Windows the standard library hands on what is marked to be, and nothing here holds that back.
//! - A child is confined on Linux and macOS, and nowhere else. On macOS nothing limits its memory but its own allocator.
//! - Where memory runs short, Linux is asked to end a child first. Other systems aren't.
//! - Dropping a child waits until it is gone. One that the system can't end, as while it waits for a disk, holds that up.
//! - A handover is read up to a stated length and within 2 seconds.

pub mod child;
pub mod instance;
pub mod lifecycle;
pub mod orders;
pub mod worker;
