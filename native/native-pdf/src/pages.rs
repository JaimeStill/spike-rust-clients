//! What a view of a PDF keeps: how large its pages are, those that are drawn, and which one it wants next.
//!
//! It is plain data, and does nothing by itself. Whoever drives it keeps the one page of [`Pages::wanted`] being drawn:
//! when that is another, the work on the one before is dropped, and [`Pages::take`] is told what came of each. So the
//! latest wanted always goes first, and there is no line in which one that nobody wants could wait.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::{Drawn, Error, Size};

/// The most that a view holds of pages that are drawn, in bytes: four of the largest.
pub const HELD: u64 = 256 << 20;
/// How many pages on either side of those in view are drawn before they come into it, and held after.
pub const NEAR: usize = 2;

/// A page to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ask {
    /// Its number, counted from 0.
    pub index: usize,
    /// How many pixels wide it is wanted.
    pub wide: u32,
}

/// A PDF's pages, for one view of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pages {
    sizes: Vec<Size>,
    /// Those in view.
    seen: Range<usize>,
    /// How many pixels wide they are shown.
    wide: u32,
    /// Those that are drawn, each with the width that it was asked for.
    drawn: BTreeMap<usize, (u32, Drawn)>,
    failed: BTreeMap<usize, Error>,
}

impl Pages {
    /// The pages of these sizes, with none of them in view.
    pub fn new(sizes: Vec<Size>) -> Self {
        Self {
            sizes,
            seen: 0..0,
            wide: 0,
            drawn: BTreeMap::new(),
            failed: BTreeMap::new(),
        }
    }

    /// How large each is, by which it has its place before it is drawn.
    pub fn sizes(&self) -> &[Size] {
        &self.sizes
    }

    /// The page as it was last drawn, which may be of another width while the wanted one is drawn. `None` until it is.
    pub fn drawn(&self, index: usize) -> Option<&Drawn> {
        self.drawn.get(&index).map(|(_, drawn)| drawn)
    }

    /// Why the page can't be shown, if it can't.
    pub fn failed(&self, index: usize) -> Option<&Error> {
        self.failed.get(&index)
    }

    /// Says which pages are in view, and how many of the display's own pixels wide. Those far from it are let go.
    pub fn show(&mut self, seen: Range<usize>, wide: u32) {
        let count = self.sizes.len();
        self.seen = seen.start.min(count)..seen.end.min(count);
        self.wide = wide;
        self.let_go();
    }

    /// The one page to be drawn now, if any: the first of those in view that isn't drawn as it is wanted, then those
    /// near. One that failed is wanted again only by [`try_again`](Self::try_again).
    pub fn wanted(&self) -> Option<Ask> {
        let is_missing = |index: &usize| {
            let is_there = self.drawn.get(index).is_some_and(|it| it.0 == self.wide);
            !is_there && !self.failed.contains_key(index)
        };
        let index = self.near().into_iter().find(is_missing)?;
        let wide = self.wide;
        Some(Ask { index, wide })
    }

    /// Takes what came of drawing a page. A late answer, for a page that isn't near any more or for a width that isn't
    /// wanted, changes nothing that is better.
    pub fn take(&mut self, ask: Ask, came: Result<Drawn, Error>) {
        let is_current = ask.wide == self.wide;
        match came {
            Ok(drawn) if is_current || !self.drawn.contains_key(&ask.index) => {
                self.failed.remove(&ask.index);
                self.drawn.insert(ask.index, (ask.wide, drawn));
                self.let_go();
            }
            // Nobody waited for it, so nothing is known of the page.
            Ok(_) | Err(Error::Unwanted) => {}
            Err(why) => {
                if ask.index < self.sizes.len() {
                    self.failed.insert(ask.index, why);
                }
            }
        }
    }

    /// Forgets that the page failed, so that it is wanted again where it is near.
    pub fn try_again(&mut self, index: usize) {
        self.failed.remove(&index);
    }

    /// The pages that are drawn and held, the most wanted first: those in view from the first on, then those after them
    /// and before them in turn, until [`HELD`] is full. At the least it is the first page in view.
    fn near(&self) -> Vec<usize> {
        if self.seen.is_empty() || self.wide == 0 {
            return Vec::new();
        }
        let around = (1..=NEAR).flat_map(|by| {
            let after = (self.seen.end - 1).checked_add(by);
            [after, self.seen.start.checked_sub(by)]
        });
        let wanted = self.seen.clone().map(Some).chain(around).flatten();
        let mut room = HELD;
        let mut near = Vec::new();
        for (index, size) in wanted.filter_map(|index| Some((index, self.sizes.get(index)?))) {
            let (across, down) = size.pixels(self.wide);
            let bytes = 4 * u64::from(across) * u64::from(down);
            let Some(left) = room.checked_sub(bytes) else {
                break;
            };
            room = left;
            near.push(index);
        }
        near
    }

    fn let_go(&mut self) {
        let near = self.near();
        self.drawn.retain(|index, _| near.contains(index));
        // One that was drawn for a larger width takes more than its place among those near was counted with.
        let mut room = HELD;
        for index in near {
            let Some((_, drawn)) = self.drawn.get(&index) else {
                continue;
            };
            match room.checked_sub(drawn.pixels().len() as u64) {
                Some(left) => room = left,
                None => _ = self.drawn.remove(&index),
            }
        }
    }
}
