//! Where the parts of a screen go, by CSS's own rules.
//!
//! A screen declares its parts as a value, in CSS's names and with CSS's meaning: rows and columns are `display: flex`, and `gap`, `padding`, `flex-grow` and the rest are what they are there. From a width,
//! [`Part::lay`] works out a rectangle for each part that has a key. Nothing is kept from one frame to the next: the value is made, laid out
//! and dropped, so this is a function from rectangles to rectangles still
//! ([0002](../../../../docs/decisions/0002-foundation.md)).
//!
//! A declaration is plain data: it can be compared, copied, and tested with made-up sizes. What it can't know, how large a
//! control or a text is, it asks by its key as it is laid out, through [`Measure`].
//!
//! What a declaration names has to be there, and what the page has must not be left out, nor stand in another order.
//! [`Part::lay`] is handed the page's own controls, in the page's order. A debug build ends over what is wrong; a release
//! gives a control that was left out a place at the end, and [keeps](Places::faults) what was wrong.
//!
//! It owns places and sizes alone. Scrolling, drawing, focus and accessibility are the toolkit's. What scrolls by itself is
//! one part here, and what is in it a layout of its own.
//!
//! What differs from CSS:
//!
//! - Every box is a `border-box`, and a length is in the theme's units: a token such as `theme.space.xs2`.
//! - A text goes on in another line where it has no room. A word that is wider than its place breaks
//!   (`overflow-wrap: break-word`). As in CSS a text in a row has the width of its longest word at the least, unless
//!   [`Part::min_width`] says 0.
//! - A [`Part::stack`] has no name in CSS: it is a grid whose parts are all in one cell.
//! - No margin is less than nothing, and nothing is placed `absolute`.
//! - What is [hidden](Part::hidden) is so with all in it.
//! - There is no `overflow`: what is higher than its place isn't cut, and what scrolls is one [part](Part::open) here.
//! - Places are rounded to whole units, each edge by itself, so that two parts that touch still do.
//!
//! The rules are worked out by `taffy`, which only this folder names (N6b).

mod inspect;
mod part;
mod places;
mod solve;

pub use inspect::outline;
pub use part::{Align, Length, Part, Room};
pub use places::{Outline, Places};

use native_surface::{Job, Laid};
use std::rc::Rc;

/// What a layout asks as it is laid out: a screen, by what it shows.
pub trait Measure<K> {
    /// Lays a text out, its lines broken to fit the job's width.
    fn lay(&mut self, job: Job) -> Rc<Laid>;

    /// How wide and high what has this key is, where there is this much room across, or `None` for a key that the screen
    /// knows nothing of: a [fault](Places::faults).
    fn size(&mut self, key: &K, room: Room) -> Option<(f32, f32)>;

    /// The words of what has this key, laid out this wide, where it is a text of the page's. It is asked for one that the
    /// layout left out, so that a person reads it all the same, beneath the rest: see [`Part::lay`].
    fn words(&mut self, _key: &K, _width: f32) -> Option<Rc<Laid>> {
        None
    }
}

/// How wide a window is at least to be [`Breadth::Wide`]: the web client's 48rem.
const WIDE: f32 = 768.0;

/// The named breaks that a layout may turn on, by the window's width (a media query) or by a part's own (a container
/// query). They are named here and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breadth {
    /// A phone, or a part as narrow as one: one thing under the other.
    Narrow,
    /// Room for the contexts beside the view.
    Wide,
}

impl Breadth {
    /// What a width is.
    pub fn of(width: f32) -> Self {
        if width >= WIDE {
            Self::Wide
        } else {
            Self::Narrow
        }
    }
}
