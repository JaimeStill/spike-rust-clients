//! Leaves of paper under each other, as wide as there is room: the pages of a document that is drawn elsewhere.
//!
//! # Which to take
//!
//! - A **[`List`](native_view::List)** is what scrolls beneath all of these, with rows that have to be laid out before their
//!   height is known.
//! - A **[`Body`](crate::Body)** is one row: everything in it is laid out in each frame, and has a name that the page says.
//!   It stays where it is by its distance from the top, so another width moves what a person sees.
//! - **`Leaves`** are rows whose shape is known beforehand and that have nothing in them to use: ten thousand cost as much as
//!   the few in view, each has its place before it is drawn, and another width leaves a person as far down the same leaf. What
//!   stands over them and under them is a [`Sheet`]'s and an [`Over`]'s, held in place by what holds a
//!   [`Transcript`](crate::Transcript)'s.
//!
//! Rows that lay out and paint their own words, which hold controls or that a person goes through one by one, are none of
//! these: such a list is still built on `List` by whoever has it.

use crate::pieces::Pieces;
use crate::{Over, Sheet, Theme, look, ring};
use native_interface::{Control, Stop};
use native_surface::{Backend, Job, Picture, Point, Rect};
use native_view::{
    Around, LayRow, Laying, List, Listener, Page, Row, Rows, Seen, Target, Ui, Went, divide,
    show_rows,
};
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

/// The space between two leaves, before it is scaled.
const APART: f32 = 12.0;
/// How long a leaf is blank before it says that it is awaited: most are there sooner, and words that come and go at once are
/// in the way.
const PATIENCE: f64 = 0.5;
/// How long a person has to stay at a leaf before a tool is told of it, so that it isn't told of each that goes by.
const REST: f64 = 0.5;

/// What shows on a leaf.
#[derive(Clone, Debug)]
pub enum Leaf {
    /// Nothing yet. These words say so where that takes long.
    Awaited(&'static str),
    /// A picture of it, stretched to all of it.
    Picture(Picture),
    /// Words in the place of what can't be shown.
    Words(&'static str),
}

/// What the leaves are shown with in a frame.
pub struct Sheaf<'a, I> {
    /// What names them as one: the region that takes the keyboard, by [`Leaves::declare`].
    pub whole: &'a I,
    /// How high the view is where nothing takes of it. By this it is told which leaf is [read](Leaves::read), so that words
    /// about that leaf, which take some of the view, don't make it another.
    pub room: f32,
    /// What shows on one, by its number from 0. It is asked for those in view alone.
    pub leaf: &'a dyn Fn(usize) -> Leaf,
    /// What stands with them.
    pub sheet: Sheet,
    /// What stands over them.
    pub over: Over<'a, I>,
}

/// Leaves of paper that scroll, and where a person is among them.
pub struct Leaves<I> {
    list: List<usize, ()>,
    /// How high each is for its width.
    shapes: Arc<[f32]>,
    over: Pieces<I>,
    read: Option<usize>,
    /// The last that a person stayed at, and since when they are at the one they read.
    rests: (Option<usize>, f64),
    /// Those in view that are awaited, each with since when.
    awaited: Vec<(usize, f64)>,
    /// How many of the display's pixels each is wide.
    wide: u32,
}

impl<I: Clone + PartialEq + Hash> Leaves<I> {
    /// None yet. `name` tells them from other lists in the same window.
    pub fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
            shapes: Arc::new([]),
            over: Pieces::default(),
            read: None,
            rests: (None, 0.0),
            awaited: Vec::new(),
            wide: 0,
        }
    }

    /// Says how many there are and how high each is for its width. The same ones again change nothing: a person who comes back
    /// finds them where they left them.
    pub fn set(&mut self, shapes: &Arc<[f32]>) {
        if Arc::ptr_eq(&self.shapes, shapes) {
            return;
        }
        if self.shapes != *shapes {
            let width = self.list.width().unwrap_or(700.0);
            let last = shapes.len().saturating_sub(1);
            let rows = shapes.iter().enumerate().map(|(index, shape)| {
                let under = if index == last { 0.0 } else { APART };
                (index, width * shape, (0.0, under))
            });
            self.list.replace(0..self.shapes.len(), rows.collect(), 0);
        }
        self.shapes = Arc::clone(shapes);
    }

    /// Declares that the region that is open scrolls with them, for what stands over them and under them.
    pub fn declare_around<C: Clone>(&self, page: &mut Page<'_, I, C>) {
        self.list.declare(page);
    }

    /// Declares them as one region, a stop of its own from which the toolkit's keys scroll. A tool is told what `control`
    /// says, and nothing of each leaf.
    pub fn declare<C: Clone>(&self, page: &mut Page<'_, I, C>, id: I, control: Control<C>) {
        let stop = Stop::Tab;
        page.open(id, Control { stop, ..control }, Vec::new());
        self.list.declare(page);
        page.close();
    }

    /// Those in view as they were last shown.
    pub fn shown(&self) -> Range<usize> {
        self.list.shown()
    }

    /// The one that a person reads, which is the one at the middle of the view. Within a view's height of either end that line
    /// goes to the view's own edge, so that each is read at some place however low it is, the first and the last too. `None`
    /// while none is in view.
    pub fn read(&self) -> Option<usize> {
        self.read
    }

    /// The same once they have stayed at it, for a tool.
    pub fn rests_at(&self) -> Option<usize> {
        self.rests.0
    }

    /// How many of the display's own pixels each is wide.
    pub fn wide(&self) -> u32 {
        self.wide
    }

    /// Where they started and ended on the screen as they were last shown.
    pub fn span(&self) -> (f32, f32) {
        self.list.span()
    }

    /// Shows them with what scrolls with them, and returns where they start and end, from which that is painted.
    ///
    /// # Panics
    ///
    /// In a debug build, where the page has something over them that is no [piece](Over::pieces), nor in one.
    pub fn show(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        outer: Rect,
        sheaf: &Sheaf<'_, I>,
    ) -> (f32, f32)
    where
        I: Debug,
    {
        let (rect, _) = divide(outer);
        let scale = ui.scale();
        let left = snapped(rect.left + sheaf.sheet.inset, scale);
        let wide = ((rect.right - sheaf.sheet.inset - left) * scale).floor();
        self.wide = wide.max(1.0) as u32;
        let width = self.wide as f32 / scale;
        let mut showing = Showing {
            leaves: self,
            theme,
            place: (rect, left, width, scale),
            sheaf,
        };
        show_rows(&mut showing, ui, outer, &look(theme, width));
        let own = showing.own();
        let page = ui.inside(sheaf.over.region).map(|(id, _)| id);
        let page = page.take_while(|id| *id != sheaf.whole);
        self.over.hold_to(self.list.name(), ui, page);
        if ui.is_marked(sheaf.whole) {
            // Its sides stand beside the paper, on which the ring of a dark theme would hardly show.
            ring(ui, theme, own.inset(0.0, 4.0));
        }
        self.note(ui, (rect.top, sheaf.room));
        self.list.span()
    }

    /// Notes which is read, and whether the person stays there.
    fn note(&mut self, ui: &mut Ui<'_, I>, (top, room): (f32, f32)) {
        let now = ui.time();
        let read = self.at(top, room.into());
        if self.read != read {
            (self.read, self.rests.1) = (read, now);
        }
        let left = self.rests.1 + REST - now;
        if self.rests.0 == read {
        } else if left <= 0.0 || self.rests.0.is_none() {
            self.rests.0 = read;
            ui.backend.wake();
        } else {
            ui.backend.wake_after(Duration::from_secs_f64(left));
        }
    }

    /// The one at the line that is read, which goes down the view as the person goes down the leaves.
    fn at(&self, top: f32, room: f64) -> Option<usize> {
        let rows = self.list.rows();
        let start = rows.first()?.top;
        let end = rows.last().map(|it| it.top + f64::from(it.height))?;
        let from = self.list.distance(top);
        if from + room <= start || from >= end {
            return None;
        }
        // How far it is to go up to the first's top and down to the last's end.
        let up = (from - start).max(0.0);
        let down = (end - from - room).max(0.0);
        let near = |far: f64| (room - far).max(0.0) / 2.0;
        let line = if up + down < 2.0 * room {
            // Too few for the middle to be reached on the way.
            room * up / (up + down).max(1.0)
        } else {
            room / 2.0 - near(up) + near(down)
        };
        let line = (from + line).max(start);
        let ends = |it: &Row<usize, ()>| it.top + f64::from(it.height) <= line;
        Some(rows.partition_point(ends).min(rows.len() - 1))
    }
}

/// The nearest place on the display's own pixels, where a picture of as many pixels as its place shows none of them blurred.
fn snapped(at: f32, scale: f32) -> f32 {
    (at * scale).round() / scale
}

/// Leaves in one place, as their list asks for them.
struct Showing<'a, 's, I> {
    leaves: &'a mut Leaves<I>,
    theme: &'a Theme,
    /// The view without the scroll bar, where each leaf starts in it, how wide it is, and the display's scale.
    place: (Rect, f32, f32, f32),
    sheaf: &'a Sheaf<'s, I>,
}

impl<I: Clone + PartialEq + Hash> Showing<'_, '_, I> {
    /// As much of the view as is the leaves' own.
    fn own(&self) -> Rect {
        let (rect, left, width, _) = self.place;
        let (top, bottom) = self.leaves.list.span();
        let top = top.clamp(rect.top, rect.bottom);
        Rect::new(left, top, left + width, bottom.clamp(top, rect.bottom))
    }
}

impl<I: Clone + PartialEq + Hash> Rows<I> for Showing<'_, '_, I> {
    type Key = usize;
    type Laid = ();

    fn parts(&mut self) -> Laying<'_, usize, (), impl LayRow<usize, ()>> {
        let (_, _, width, scale) = self.place;
        let shapes = Arc::clone(&self.leaves.shapes);
        let lay = move |_: &mut dyn Backend, index: &usize, (): &mut ()| {
            let shape = shapes.get(*index).copied().unwrap_or_default();
            snapped(width * shape, scale).max(1.0)
        };
        (&mut self.leaves.list, lay)
    }

    fn went(&mut self, ui: &Ui<'_, I>, seen: &Seen) -> Option<Went> {
        let reads = seen.rows < seen.view.end;
        let pieces = self.sheaf.over.pieces;
        self.leaves.over.follow(ui, (seen, reads), pieces)
    }

    fn lead(&self) -> (f32, f32) {
        (self.sheaf.over.height, self.sheaf.sheet.under)
    }

    fn around(&self) -> Around {
        self.sheaf.sheet.around
    }

    fn came(&self) -> Option<Target<()>> {
        let (top, bottom) = self.sheaf.sheet.came?;
        Some(Target::Part(top.into(), bottom.into()))
    }

    fn paint(&mut self, ui: &mut Ui<'_, I>, _: Rect) {
        ui.place(self.sheaf.whole, self.own());
        let (theme, (_, left, width, scale)) = (self.theme, self.place);
        let (ground, ink) = theme.paper;
        let now = ui.time();
        let was = std::mem::take(&mut self.leaves.awaited);
        for index in self.leaves.list.shown() {
            let height = self.leaves.list.rows()[index].height;
            let corner = Point::new(left, snapped(self.leaves.list.top(index), scale));
            let place = Rect::sized(corner, width, height);
            ui.backend.fill(place, 0.0, ground);
            let words = match (self.sheaf.leaf)(index) {
                Leaf::Picture(picture) => {
                    ui.backend.picture(place, &picture);
                    None
                }
                Leaf::Words(words) => Some(words),
                Leaf::Awaited(words) => {
                    let since = was.iter().find(|(own, _)| *own == index);
                    let since = since.map_or(now, |it| it.1);
                    self.leaves.awaited.push((index, since));
                    let left = since + PATIENCE - now;
                    if left > 0.0 {
                        ui.backend.wake_after(Duration::from_secs_f64(left));
                    }
                    (left <= 0.0).then_some(words)
                }
            };
            if let Some(words) = words {
                let pad = theme.space.s;
                let mut job = Job::new(words, theme.reading(ink));
                job.width = (width - 2.0 * pad).max(1.0);
                let words = ui.backend.lay(job);
                if words.height + 2.0 * pad <= height {
                    ui.backend.text(corner.moved(pad, pad), &words, None);
                }
            }
            ui.backend.edge(place, 0.0, theme.width.thin, theme.rule);
        }
    }

    /// The page tells of them as one.
    fn describe(&mut self, _: Listener<'_, '_, I>) {}
}
