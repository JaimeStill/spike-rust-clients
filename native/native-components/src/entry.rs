//! A list of things, each a [row](crate::Row) that opens it.

use crate::{Row, RowLaid, Theme, Tone, look};
use native_interface::Many;
use native_surface::{Backend, Rect};
use native_view::{Focused, List, Look, Page, Painter, Ui, width_inside};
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

/// What scrolls with the rows of a list, over them and under them. Whoever shows the list paints it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ends {
    /// How high that over them is.
    pub over: f32,
    /// And that under them.
    pub under: f32,
    /// What of it has the focus, in each frame in which something has.
    pub focus: Option<Focused>,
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
        self.declare_around(page);
        self.declare_rows(page, entries);
    }

    /// Declares that the region that is open scrolls with them, for what stands over them and under them. It comes before all of that,
    /// and [`declare_rows`](Self::declare_rows) where they stand.
    pub fn declare_around<C: Clone>(&self, page: &mut Page<'_, I, C>) {
        self.list.declare(page);
    }

    /// Declares its controls alone.
    pub fn declare_rows<'a, C: Clone>(
        &self,
        page: &mut Page<'a, I, C>,
        entries: impl Entries<I, C> + 'a,
    ) {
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
        let (drawer, look) = Drawer::new(theme, (width, inset), entries, Ends::default());
        self.list.fit(ui, most, &look, entries, &drawer)
    }

    /// Where its rows start and end in the window, as it was shown last.
    pub fn span(&self) -> (f32, f32) {
        self.list.span()
    }

    /// Shows it, its words this far off the edges of its place.
    pub fn show<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        place: (Rect, f32),
        entries: &impl Entries<I, C>,
    ) {
        self.show_with(ui, theme, place, entries, Ends::default());
    }

    /// The same with what scrolls with its rows at the `ends` of them. It returns where
    /// they start and end in the window.
    pub fn show_with<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (rect, inset): (Rect, f32),
        entries: &impl Entries<I, C>,
        ends: Ends,
    ) -> (f32, f32) {
        let (drawer, look) = Drawer::new(theme, (rect.width(), inset), entries, ends);
        self.list.show(ui, rect, &look, entries, &drawer);
        self.list.span()
    }
}

struct Drawer<'a, E, C> {
    entries: &'a E,
    theme: &'a Theme,
    /// How wide the list is, with its scroll bar.
    whole: f32,
    /// How far its words keep off the list's edges.
    inset: f32,
    ends: Ends,
    command: PhantomData<C>,
}

impl<'a, E, C> Drawer<'a, E, C> {
    /// What draws a list in a place this wide, and how the list looks there.
    fn new<I>(
        theme: &'a Theme,
        (whole, inset): (f32, f32),
        entries: &'a E,
        ends: Ends,
    ) -> (Self, Look)
    where
        E: Entries<I, C>,
    {
        let drawer = Self {
            entries,
            theme,
            whole,
            inset,
            ends,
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

    fn lead(&self) -> (f32, f32) {
        (self.ends.over, self.ends.under)
    }

    fn focus_beside(&self) -> Option<Focused> {
        self.ends.focus
    }
}
