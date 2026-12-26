//! Hands a file to the program that a person's own system has for it, and asks the desktop's portal.
//!
//! # Purpose
//!
//! What a client asks a person's own system for, in layer 2 (`docs/layers.md`). An [`opener::Opener`] hands over a file
//! that came from somebody else, and [`kind`] says which may be: documents, pictures and recordings, by a list of those
//! allowed, and never a program. On Linux it asks by the `portal` module, as a file dialog can too.
//!
//! # Owns, derives, keeps
//!
//! It owns the list of what may be opened, and the system's mark on a file from elsewhere, which it sets on macOS and Windows
//! before the file is handed over. Linux has none. One ask of the portal owns its connection to the session bus, and closes
//! it as it ends. The file is the caller's, and so is how long it stays. Nothing is kept.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`kind::may_open`], from what is known of a file before it is here.
//! - **Commands:** [`opener::Opener::open`], and `portal::ask` beneath it. Each answers once, on another thread.
//!
//! # Lets through
//!
//! `zbus`, in the arguments and the answers of `portal::ask`.
//!
//! # Limits
//!
//! - [`opener::Answer::Opened`] says that the system took the file. Whether a program then showed it, nothing tells.
//! - A file is checked as it is handed over. A program of the person's that changes it in that moment is past the check.
//! - Of an archive, as an office document is one, 5 MiB are read at the most, by its directory of some 50,000 parts mostly, which
//!   is held in memory. One that has more isn't opened. Nor is one with a comment or anything else after its end, with a
//!   directory elsewhere than its end tells, with two parts of one name, or with the record for more than 65,534 parts or 4 GB.
//! - Of an office document, what it says it holds is read, up to 1 MiB of it, and the names of its parts. A Word, Excel or
//!   PowerPoint file from before 2007 may hold a macro, and any document may lead to others by a link: what runs or fetches
//!   them is the program that shows it, and what holds it back is that program's own settings.
//! - Let go of before the system was asked, a file isn't opened. In the moment of asking it may still be.
//! - A call to the portal has 25 seconds, which may be what starts it. A dialog has no limit, since a person is at it: it
//!   ends by them, as its `portal::Asking` is dropped, or with the portal.
//! - zbus has no limit for connecting: a bus that never authenticates holds the ask's thread until the program ends, and
//!   nothing else.
//! - The portal's dialog stands by itself and not over the program's window, and a program may open behind it: the window's
//!   name and the token for its activation aren't given.

pub mod kind;
mod mark;
pub mod opener;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub mod portal;
