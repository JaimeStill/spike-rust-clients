//! Where the controls of a frame were drawn: what a press, a pointer that rests, and an accessibility tool find there.

use crate::{Point, Rect};
use native_interface::Key;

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
/// It owns that, derives nothing, and is a part of the [frame as it was shown](crate::interaction::scene::Scene): a component says each
/// place as it draws. The list that is open over everything has places [of its own](crate::interaction::select), which go with it.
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
    fn is_seen(&self) -> bool {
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

    /// What is drawn at a place, on top.
    pub fn hit(&self, at: Point) -> Option<&Drawn<I>> {
        self.drawn.iter().rev().find(|it| it.shown.contains(at))
    }

    /// How much shows of each of these controls.
    pub fn shown_of(&self, is_it: impl Fn(&I) -> bool) -> Vec<Rect> {
        let own = self.drawn.iter().filter(|it| is_it(&it.id));
        own.map(|it| it.shown).collect()
    }

    /// How much a box would cover of these controls, in square points.
    pub fn covered_by(&self, rect: Rect, is_it: impl Fn(&I) -> bool) -> f32 {
        let own = self.drawn.iter().filter(|it| it.part == Part::Whole);
        own.filter(|it| is_it(&it.id))
            .map(|it| it.shown.cut(&rect))
            .map(|it| it.width().max(0.0) * it.height().max(0.0))
            .sum()
    }
}

impl<I: PartialEq> Places<I> {
    /// Where a part of a control is.
    pub fn of(&self, id: &I, part: Part) -> Option<Rect> {
        let own = self.drawn.iter().find(|it| it.id == *id && it.part == part);
        own.map(|it| it.rect)
    }

    /// What follows a drag at a place, of these controls, on top: for a finger that goes down there only a handle.
    pub fn drags_at(&self, at: Point, around: &[I], is_handle: bool) -> Option<&I> {
        let mut drawn = self.drawn.iter().rev();
        let own = drawn.find(|it| {
            it.drags
                && (it.handle || !is_handle)
                && it.shown.contains(at)
                && around.contains(&it.id)
        });
        own.map(|it| &it.id)
    }
}

/// All that a person sees of a frame: the page, and the open list of a select over all of it.
///
/// It owns nothing: it is the one place that says which of the two is on top.
pub(crate) struct Layers<'a, I> {
    page: &'a Places<I>,
    list: Option<&'a Places<I>>,
}

impl<'a, I> Layers<'a, I> {
    /// The page's places, with those of the list where one is open.
    pub fn new(page: &'a Places<I>, list: Option<&'a Places<I>>) -> Self {
        Self { page, list }
    }

    /// All of it, the topmost last.
    pub fn all(&self) -> impl Iterator<Item = &'a Drawn<I>> + Clone + use<'a, I> {
        let list = self.list.into_iter().flat_map(|it| &it.drawn);
        self.page.drawn.iter().chain(list)
    }

    /// Whether the open list is at a place, over all else.
    pub fn is_list(&self, at: Point) -> bool {
        self.list.is_some_and(|it| it.hit(at).is_some())
    }

    /// What is drawn at a place, on top.
    pub fn hit(&self, at: Point) -> Option<&'a Drawn<I>> {
        let list = self.list.and_then(|it| it.hit(at));
        list.or_else(|| self.page.hit(at))
    }
}

impl<'a, I: PartialEq> Layers<'a, I> {
    fn of(&self, id: &I) -> impl Iterator<Item = &'a Drawn<I>> {
        self.all().filter(move |it| it.id == *id)
    }

    /// Whether a person can see that a control is there.
    pub fn shows(&self, id: &I) -> bool {
        self.of(id).any(Drawn::is_seen)
    }

    /// Whether a control was drawn, and nothing of it shows.
    pub fn is_hidden(&self, id: &I) -> bool {
        self.of(id).next().is_some() && !self.shows(id)
    }

    /// How much shows of a control, by the first that was drawn of it.
    pub fn shown(&self, id: &I) -> Option<Rect> {
        self.of(id).next().map(|it| it.shown)
    }
}
