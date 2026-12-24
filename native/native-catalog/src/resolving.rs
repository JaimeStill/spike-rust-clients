//! Fonts resolved on a thread of their own, from launch, so that the window, its graphics, and its event loop start
//! meanwhile: asking the desktop (up to [`PORTAL_TIME`](crate::PORTAL_TIME)), reading the system's collection, and
//! looking through the font folders for a family it misses take tens of milliseconds, and more on a slow disk.
//!
//! The faces are waited for until [`FONTS_TIME`] after the start, and no longer: past it, whatever holds them up, the
//! shipped faces are drawn in, and that is said on the standard error.
//!
//! The backend takes the faces once, when it makes its first frame, and draws every frame in them. Faces aren't
//! swapped in after a frame is drawn, as a browser's `font-display: swap` does, because a list keeps the heights
//! it measured, and a change of face would leave them wrong.

use std::fmt;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Feed, Fonts};

/// How long after the start the faces are waited for. They take tens of milliseconds on the Linux machine this is built
/// on; a Windows runner that ran other tests beside took over two seconds (issue 167).
pub const FONTS_TIME: Duration = Duration::from_secs(2);

/// The faces for the stacks, being resolved.
pub struct Resolving(Inner);

enum Inner {
    Ready(Feed),
    Started {
        who: &'static str,
        told: Receiver<Feed>,
        limit: Duration,
        until: Instant,
        stacks: Vec<Vec<String>>,
    },
}

impl Resolving {
    /// Starts resolving `stacks` with the system's faces and those in `folders`, as the desktop says them, and has
    /// each stack's result stated on the standard error after `who`, once.
    pub fn start(who: &'static str, folders: Vec<PathBuf>, stacks: Vec<Vec<String>>) -> Self {
        Self::by(who, FONTS_TIME, folders, stacks)
    }

    /// As [`Self::start`], waiting at most `limit`.
    fn by(
        who: &'static str,
        limit: Duration,
        folders: Vec<PathBuf>,
        stacks: Vec<Vec<String>>,
    ) -> Self {
        let asked = stacks.clone();
        Self::within(who, limit, asked, move || {
            Fonts::read(&folders, crate::desktop()).feed(stacks)
        })
    }

    /// Starts `work`, which resolves `stacks`, and waits for it at most `limit` from now.
    fn within(
        who: &'static str,
        limit: Duration,
        stacks: Vec<Vec<String>>,
        work: impl FnOnce() -> Feed + Send + 'static,
    ) -> Self {
        let until = Instant::now() + limit;
        let (tell, told) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("fonts".to_owned())
            .spawn(move || {
                _ = tell.send(work());
            });
        match thread {
            Ok(_) => Self(Inner::Started {
                who,
                told,
                limit,
                until,
                stacks,
            }),
            Err(_) => Self::ready(Fonts::shipped().feed(stacks)),
        }
    }

    /// Faces already resolved.
    pub fn ready(feed: Feed) -> Self {
        Self(Inner::Ready(feed))
    }

    /// The faces, waiting for them until [`FONTS_TIME`] after the start; each stack's result is stated on the standard
    /// error, once. Where resolving failed or took longer, the shipped faces, and that is said.
    pub fn feed(self) -> Feed {
        let (who, feed) = match self.0 {
            Inner::Ready(feed) => return feed,
            Inner::Started {
                who,
                told,
                limit,
                until,
                stacks,
            } => {
                let left = until.saturating_duration_since(Instant::now());
                let feed = told.recv_timeout(left).unwrap_or_else(|_| {
                    eprintln!(
                        "{who}: fonts: not resolved within {limit:?}, so drawn in the shipped faces"
                    );
                    Fonts::shipped().feed(stacks)
                });
                (who, feed)
            }
        };
        for stack in &feed.stacks {
            eprintln!("{who}: fonts: {stack}");
        }
        for note in &feed.notes {
            eprintln!("{who}: fonts: {note}");
        }
        feed
    }
}

impl fmt::Debug for Resolving {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Inner::Ready(_) => "Resolving(ready)",
            Inner::Started { .. } => "Resolving(started)",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Longer than any machine needs: what is held here is what comes back, and not how fast.
    const AMPLE: Duration = Duration::from_secs(60);

    #[test]
    fn faces_resolved_on_their_own_thread_are_those_resolved_where_asked() {
        let stack = |names: &[&str]| names.iter().map(|it| (*it).to_owned()).collect::<Vec<_>>();
        let stacks = vec![
            stack(&["ui-monospace", "Cascadia Code", "Consolas", "monospace"]),
            stack(&["No Such Family", "sans-serif"]),
        ];
        let there = Resolving::by("test", AMPLE, Vec::new(), stacks.clone()).feed();
        let here = Fonts::read(&[], crate::desktop()).feed(stacks.clone());
        for asked in &stacks {
            let (there, here) = (there.get(asked), here.get(asked));
            assert!(there.is_some(), "{asked:?} resolved");
            assert_eq!(there.map(|it| &it.family), here.map(|it| &it.family));
        }
    }

    #[test]
    fn faces_that_never_come_are_given_up_after_the_limit_and_the_shipped_stand_in() {
        let mono = vec!["monospace".to_owned()];
        let limit = Duration::from_millis(100);
        let start = Instant::now();
        let feed = Resolving::within("test", limit, vec![mono.clone()], || {
            loop {
                thread::park();
            }
        })
        .feed();
        let took = start.elapsed();
        // How soon after it isn't held: a machine that stalls would break any bound.
        assert!(took >= limit, "{took:?}");
        assert_eq!(feed, Fonts::shipped().feed(vec![mono]));
    }
}
