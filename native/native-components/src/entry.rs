//! A list of things, each a [row](crate::Row) that opens it.

use crate::{Row, RowLaid, Theme, Tone, look};
use native_interface::Many;
use native_surface::{Backend, Rect};
use native_view::{List, Look, Page, Painter, Ui, width_inside};
use std::hash::Hash;
use std::marker::PhantomData;
use std::rc::Rc;

/// A list of things.
pub trait Entries<I, C>: Many<I, C> {
    /// What stands in a place of it: one of the things, or why there is none.
    fn entry(&self, index: usize) -> Result<Row, String>;

    /// Whether it is the one that a person chose, where what they chose stands beside the list.
    fn is_chosen(&self, _index: usize) -> bool {
        false
    }
}

/// Shows the rows of a list that are in view, however many there are. They fill its place from one edge to the other, and
/// their words keep off those by what whoever shows it says, so that they begin where all else does over and under them.
pub struct EntryList<I> {
    list: List<I, Option<Rc<RowLaid>>>,
}

impl<I: Clone + PartialEq + Hash> EntryList<I> {
    /// One at its top. `name` tells it from other lists in the same window.
    pub fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
        }
    }

    /// Declares its controls, in the region that is open, which it scrolls.
    pub fn declare<'a, C: Clone>(
        &self,
        page: &mut Page<'a, I, C>,
        entries: impl Entries<I, C> + 'a,
    ) {
        self.list.declare(page);
        page.add_many(self.list.name(), entries);
    }

    /// How high it is in a place this wide, up to `most`, where its words keep this far off the edges.
    pub fn fit<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (width, most, inset): (f32, f32, f32),
        entries: &impl Entries<I, C>,
    ) -> f32 {
        let (drawer, look) = Drawer::new(theme, (width, inset), entries);
        self.list.fit(ui, most, &look, entries, &drawer)
    }

    /// Shows it, its words this far off the edges of its place.
    pub fn show<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (rect, inset): (Rect, f32),
        entries: &impl Entries<I, C>,
    ) {
        let (drawer, look) = Drawer::new(theme, (rect.width(), inset), entries);
        self.list.show(ui, rect, &look, entries, &drawer);
    }
}

struct Drawer<'a, E, C> {
    entries: &'a E,
    theme: &'a Theme,
    /// How wide the list is, with its scroll bar.
    whole: f32,
    /// How far its words keep off the list's edges.
    inset: f32,
    command: PhantomData<C>,
}

impl<'a, E, C> Drawer<'a, E, C> {
    /// What draws a list in a place this wide, and how the list looks there.
    fn new<I>(theme: &'a Theme, (whole, inset): (f32, f32), entries: &'a E) -> (Self, Look)
    where
        E: Entries<I, C>,
    {
        let drawer = Self {
            entries,
            theme,
            whole,
            inset,
            command: PhantomData,
        };
        (drawer, look(theme, width_inside(whole)))
    }
}

impl<I: Clone + PartialEq + Hash, C, E: Entries<I, C>> Painter<I> for Drawer<'_, E, C> {
    type Laid = RowLaid;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<RowLaid>, f32) {
        let row = self.entries.entry(index);
        let row = row.unwrap_or_else(|why| Row::of(Tone::Note, why));
        let laid = row.lay_in(backend, self.theme, (self.whole, self.inset));
        let height = laid.height;
        (Rc::new(laid), height)
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, place: Rect, laid: &RowLaid) {
        let right = place.left + self.whole;
        let id = self.entries.id(index);
        let is_chosen = self.entries.is_chosen(index);
        laid.show(ui, self.theme, (&id, place, right), is_chosen);
    }

    fn is_whole(&self) -> bool {
        true
    }
}
