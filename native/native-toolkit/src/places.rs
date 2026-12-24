//! Where the controls of a frame were drawn: what a press, a pointer that rests, and an accessibility tool find there.

use crate::{Point, Rect};
use native_controls::Key;

/// Where a control was drawn, and what a click there does.
pub(crate) struct Drawn<I> {
    pub id: I,
    /// Where it is, and how much of that shows.
    pub rect: Rect,
    pub shown: Rect,
    /// What of it this is.
    pub part: Part,
    /// Whether it follows a drag that begins there, or on something in it.
    pub drags: bool,
    /// Whether a finger drags it too, from the moment it touches, as the handles of a selection.
    pub handle: bool,
}

/// What of a control is drawn somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    /// All of it.
    Whole,
    /// What does as one of its keys.
    Key(Key),
    /// One of a choice's options, or of a select's in its open list.
    Option(usize),
    /// The open list of a select, around its options.
    List,
}

/// The places of one frame's controls on the screen, the topmost last.
///
/// It is neither the page's order, in which [`Page::place`](crate::Page::place) counts, nor a layout: it decides nowhere
/// that something goes, and says only where it went.
///
/// It owns that, derives nothing, and keeps it until the next frame is shown: a component says each place as it draws. The
/// list that is open over everything has places [of its own](crate::select), which go with it.
pub(crate) struct Places<I> {
    drawn: Vec<Drawn<I>>,
}

impl<I> Default for Places<I> {
    fn default() -> Self {
        Self { drawn: Vec::new() }
    }
}

impl<I> Drawn<I> {
    /// Whether enough of it shows for a person to see that it is there.
    pub fn is_seen(&self) -> bool {
        self.shown.width() >= 1.0 && self.shown.height() >= 1.0
    }
}

impl<I> Places<I> {
    /// Forgets all of them.
    pub fn clear(&mut self) {
        self.drawn.clear();
    }

    /// Adds one, over those that are there.
    pub fn add(&mut self, drawn: Drawn<I>) {
        self.drawn.push(drawn);
    }

    /// Whether nothing was drawn.
    pub fn is_empty(&self) -> bool {
        self.drawn.is_empty()
    }

    /// All of them, the topmost last.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &Drawn<I>> + Clone {
        self.drawn.iter()
    }

    /// What is drawn at a place, on top.
    pub fn hit(&self, at: Point) -> Option<&Drawn<I>> {
        self.all().rev().find(|it| it.shown.contains(at))
    }
}

impl<I: PartialEq> Places<I> {
    /// Where a part of a control is.
    pub fn of(&self, id: &I, part: Part) -> Option<Rect> {
        let own = self.all().find(|it| it.id == *id && it.part == part);
        own.map(|it| it.rect)
    }
}
