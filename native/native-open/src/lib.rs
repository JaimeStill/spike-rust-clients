//! Asks the desktop's portal, for a program that needs a dialog or another program of a person's system.
//!
//! # Purpose
//!
//! What a client asks a person's own system for, in layer 2 (`docs/layers.md`). On Linux that is the desktop's portal, by
//! its `portal` module, and there is nothing here yet for another system.
//!
//! # Owns, derives, keeps
//!
//! One ask owns its connection to the session bus, and closes it as it ends. Nothing is kept.
//!
//! # Queries, commands, events, reactors
//!
//! - **Commands:** `portal::ask`, which answers once, on a thread of its own.
//!
//! # Lets through
//!
//! `zbus`, in the arguments and the answers of an ask.
//!
//! # Limits
//!
//! - A call has 25 seconds, which may be what starts the portal. A dialog has no limit, since a person is at it: it ends by
//!   them, as its `portal::Asking` is dropped, or with the portal.
//! - zbus has no limit for connecting: a bus that never authenticates holds the ask's thread until the program ends, and
//!   nothing else.

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub mod portal;
