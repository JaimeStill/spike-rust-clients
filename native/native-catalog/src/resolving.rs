//! Fonts resolved on a thread of their own, from launch, so that the window, its graphics, and its event loop start
//! meanwhile: asking the desktop (up to [`PORTAL_TIME`](crate::PORTAL_TIME)), reading the system's collection, and
//! looking through the font folders for a family it misses take tens of milliseconds, and more on a slow disk.
//!
//! The backend takes the faces once, when it makes its first frame, and draws every frame in them. Faces aren't
//! swapped in after a frame is drawn, as a browser's `font-display: swap` does, because a list keeps the heights
//! it measured, and a change of face would leave them wrong.

use std::fmt;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};

use crate::{Feed, Fonts};

/// The faces for the stacks, being resolved.
pub struct Resolving(Inner);

enum Inner {
    Ready(Feed),
    Started(JoinHandle<Feed>, Vec<Vec<String>>),
}

impl Resolving {
    /// Starts resolving `stacks` with the system's faces and those in `folders`, as the desktop says them, and has
    /// each stack's result stated on the standard error after `who`, once.
    pub fn start(who: &'static str, folders: Vec<PathBuf>, stacks: Vec<Vec<String>>) -> Self {
        let asked = stacks.clone();
        let thread = thread::Builder::new()
            .name("fonts".to_owned())
            .spawn(move || {
                let feed = Fonts::read(&folders, crate::desktop()).feed(stacks);
                for stack in &feed.stacks {
                    eprintln!("{who}: fonts: {stack}");
                }
                feed
            });
        match thread {
            Ok(thread) => Self(Inner::Started(thread, asked)),
            Err(_) => Self::ready(Fonts::shipped().feed(asked)),
        }
    }

    /// Faces already resolved.
    pub fn ready(feed: Feed) -> Self {
        Self(Inner::Ready(feed))
    }

    /// The faces, waiting for them if they are not resolved yet. Where resolving failed, the shipped faces.
    pub fn feed(self) -> Feed {
        match self.0 {
            Inner::Ready(feed) => feed,
            Inner::Started(thread, stacks) => thread
                .join()
                .unwrap_or_else(|_| Fonts::shipped().feed(stacks)),
        }
    }
}

impl fmt::Debug for Resolving {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Inner::Ready(_) => "Resolving(ready)",
            Inner::Started(..) => "Resolving(started)",
        })
    }
}
