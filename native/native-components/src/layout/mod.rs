//! Where the parts of a screen go, by CSS's own rules.
//!
//! A screen declares its parts as a value, in CSS's names and with CSS's meaning: rows and columns are `display: flex`, a
//! [`Part::grid`] is `display: grid`, and `gap`, `padding`, `flex-grow` and the rest are what they are there. From a width,
//! [`Part::lay`] works out a rectangle for each part that has a key. Nothing is kept from one frame to the next: the value is made, laid out
//! and dropped, so this is a function from rectangles to rectangles still
//! ([0002](../../../../docs/decisions/0002-foundation.md)).
//!
//! It owns places and sizes alone. Scrolling, drawing, focus and accessibility are the toolkit's. What scrolls by itself is
//! one part here, and what is in it a layout of its own.
//!
//! What differs from CSS:
//!
//! - Every box is a `border-box`, and a length is in the theme's units: a token such as `theme.space.xs2`.
//! - A word that is wider than its place breaks (`overflow-wrap: break-word`). As in CSS a text in a row has the width of its
//!   longest word at the least, unless [`Part::min_width`] says 0.
//! - Places are rounded to whole units, each edge by itself, so that two parts that touch still do.
//!
//! The rules are worked out by `taffy`, which only this folder names (N6b).

mod inspect;
mod part;
mod places;
mod solve;

pub use inspect::outline;
pub use part::{Align, Justify, Length, Part, Room, Track};
pub use places::{Outline, Places};

use native_toolkit::{Job, Laid, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// What lays out the texts of a layout.
pub trait Lays {
    /// Lays a text out, its lines broken to fit the job's width.
    fn lay(&mut self, job: Job) -> Rc<Laid>;
}

impl<I: Clone + PartialEq + Hash> Lays for Ui<'_, I> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.backend.lay(job)
    }
}

/// How wide a window is at least, or a part of it, to be [`Breadth::Middle`] and [`Breadth::Wide`]: the web client's 36rem
/// and 48rem.
const BREAKS: (f32, f32) = (576.0, 768.0);

/// The named breaks that a layout may turn on, by the window's width (a media query) or by a part's own (a container
/// query). They are named here and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breadth {
    /// A phone, or a part as narrow as one: one thing under the other.
    Narrow,
    /// Room for columns.
    Middle,
    /// Room for the contexts beside the view.
    Wide,
}

impl Breadth {
    /// What a width is.
    pub fn of(width: f32) -> Self {
        let (middle, wide) = BREAKS;
        match width {
            _ if width >= wide => Self::Wide,
            _ if width >= middle => Self::Middle,
            _ => Self::Narrow,
        }
    }
}
