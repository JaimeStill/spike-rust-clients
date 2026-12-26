//! What a view of a PDF keeps: how large its pages are, those that are drawn, and which one it wants next.
//!
//! It is plain data, and does nothing by itself. Whoever drives it keeps the one page of [`Pages::wanted`] being drawn:
//! when that is another, or none, the work on the one before is dropped, and [`Pages::take`] is told what came of each. So
//! the latest wanted always goes first, and there is no line in which one that nobody wants could wait.
//!
//! **A width that changes,** as while a window is dragged, is said at each frame like any other. The pages that are drawn
//! stand, stretched to it by whoever shows them, and none is wanted until the width has stood for [`SETTLED`]. So a drag
//! starts no process for each of its frames. At [`Pages::settles`] the view is shown once more, without which the pages
//! would stay as they are.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{Ask, Drawn, Error, Room, Size};

/// The most that a view holds of pages that are drawn, in bytes: four of the largest.
pub const HELD: u64 = 256 << 20;
/// How many pages on either side of those in view are drawn before they come into it, and held after.
pub const NEAR: usize = 2;
/// How long another width has to stand before pages are drawn for it.
pub const SETTLED: Duration = Duration::from_millis(200);
/// How often a page is tried at the most, where the failure may have been the moment's and not the page's: it took too
/// long, or its process couldn't be started or made no sense.
pub const TRIES: usize = 2;

/// A PDF's pages, for one view of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pages {
    sizes: Arc<[Size]>,
    /// Those in view.
    seen: Range<usize>,
    /// The room that they are drawn for.
    room: Room,
    /// The room that they are shown in, and since when, until it has settled.
    coming: Option<(Room, Instant)>,
    drawn: BTreeMap<usize, Drawn>,
    /// Those that failed, each with why it last did and how often it was tried.
    failed: BTreeMap<usize, (Error, usize)>,
}

impl Pages {
    /// The pages of these sizes, with none of them in view.
    pub fn new(sizes: Vec<Size>) -> Self {
        Self {
            sizes: sizes.into(),
            seen: 0..0,
            room: Room::default(),
            coming: None,
            drawn: BTreeMap::new(),
            failed: BTreeMap::new(),
        }
    }

    /// How large each is, by which it has its place before it is drawn.
    pub fn sizes(&self) -> &Arc<[Size]> {
        &self.sizes
    }

    /// The page as it was last drawn, which may be of another width while the wanted one is drawn. `None` until it is.
    pub fn drawn(&self, index: usize) -> Option<&Drawn> {
        self.drawn.get(&index)
    }

    /// Why the page can't be shown, if it can't. One that is to be tried again hasn't failed yet.
    pub fn failed(&self, index: usize) -> Option<&Error> {
        let (why, _) = self.failed.get(&index)?;
        self.is_given_up(index).then_some(why)
    }

    /// Says which pages are in view, and what room there is for each, as of `now`. Those far from it are let
    /// go. Where none is in view, those that were stay and are finished: what a page says of itself may take its room. The first room is taken at once, and another once it has stood for [`SETTLED`].
    pub fn show(&mut self, seen: Range<usize>, room: Room, now: Instant) {
        let count = self.sizes.len();
        let seen = seen.start.min(count)..seen.end.min(count);
        if !seen.is_empty() {
            self.seen = seen;
        }
        let (latest, since) = self.coming.unwrap_or((self.room, now));
        if self.room.wide == 0 {
            self.settle(room);
        } else if room != latest {
            self.coming = Some((room, now));
        } else if now.saturating_duration_since(since) >= SETTLED {
            self.settle(room);
        }
        self.let_go();
    }

    /// Takes a room that stands. A page that was too much at another may do at this one, so what didn't fail by itself is
    /// tried as if it never was.
    fn settle(&mut self, room: Room) {
        if self.room != room {
            self.failed.retain(|_, (why, _)| why.is_the_files());
        }
        (self.room, self.coming) = (room, None);
    }

    /// When the view is to be shown again though nothing else changes, since its width will have settled then.
    pub fn settles(&self) -> Option<Instant> {
        self.coming.map(|(_, since)| since + SETTLED)
    }

    /// The one page to be drawn now, if any: the first of those in view that isn't drawn as it is wanted, then those
    /// near, and after them what failed and is tried again. One that was given up is wanted again only by
    /// [`try_again`](Self::try_again).
    pub fn wanted(&self) -> Option<Ask> {
        if self.coming.is_some() {
            return None;
        }
        let near = self.near().into_iter();
        let missing = near.filter(|ask| {
            let is_there = self.drawn.get(&ask.index);
            is_there.is_none_or(|it| it.size() != ask.pixels) && !self.is_given_up(ask.index)
        });
        missing.min_by_key(|ask| self.failed.get(&ask.index).map_or(0, |it| it.1))
    }

    /// Takes what came of drawing a page. A late answer, for a page that isn't near any more or for a width that isn't
    /// wanted, changes nothing that is better.
    pub fn take(&mut self, ask: Ask, came: Result<Drawn, Error>) {
        let Some(size) = self.sizes.get(ask.index) else {
            return;
        };
        let is_current = ask.pixels == size.pixels(size.wide_in(self.room));
        let came = came.and_then(|drawn| {
            let is_asked = drawn.size() == ask.pixels;
            let why = || Error::Failed("another page came than was asked for".to_owned());
            is_asked.then_some(drawn).ok_or_else(why)
        });
        match came {
            Ok(drawn) if is_current || !self.drawn.contains_key(&ask.index) => {
                self.failed.remove(&ask.index);
                self.drawn.insert(ask.index, drawn);
                self.let_go();
            }
            // Nobody waited for it, so nothing is known of the page.
            Ok(_) | Err(Error::Unwanted) => {}
            Err(why) if is_current && self.coming.is_none() => {
                let tried = self.failed.get(&ask.index).map_or(0, |it| it.1);
                self.failed.insert(ask.index, (why, tried + 1));
            }
            // It may do better at the width that is wanted now.
            Err(_) => {}
        }
    }

    /// Forgets that the page failed, so that it is wanted again where it is near.
    pub fn try_again(&mut self, index: usize) {
        self.failed.remove(&index);
    }

    fn is_given_up(&self, index: usize) -> bool {
        let failed = self.failed.get(&index);
        failed.is_some_and(|(why, tried)| !why.may_pass() || *tried >= TRIES)
    }

    /// The pages that are drawn and held, the most wanted first: those in view from the first on, then those after them
    /// and before them in turn, until [`HELD`] is full.
    ///
    /// This is the one count of it. A page takes what it holds or what it will hold, whichever is more, so that there is
    /// room for it before it is drawn, and none that was drawn has to go again for want of it.
    fn near(&self) -> Vec<Ask> {
        if self.seen.is_empty() || self.room.wide == 0 {
            return Vec::new();
        }
        let around = (1..=NEAR).flat_map(|by| {
            let after = (self.seen.end - 1).checked_add(by);
            [after, self.seen.start.checked_sub(by)]
        });
        let wanted = self.seen.clone().map(Some).chain(around).flatten();
        let asks = wanted.filter_map(|it| {
            let size = self.sizes.get(it)?;
            Some(Ask::new(it, size, size.wide_in(self.room)))
        });
        let mut room = HELD;
        let fits = |ask: &Ask| {
            let held = self.drawn.get(&ask.index);
            let held = held.map_or(0, |it| it.pixels().len() as u64);
            let left = room.checked_sub(held.max(ask.bytes()));
            room = left.unwrap_or(0);
            left.is_some()
        };
        asks.take_while(fits).collect()
    }

    fn let_go(&mut self) {
        let near = self.near();
        self.drawn
            .retain(|index, _| near.iter().any(|it| it.index == *index));
    }
}
