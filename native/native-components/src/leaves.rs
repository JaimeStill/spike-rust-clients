//! Leaves of paper under each other, each as wide as there is room or as whoever has them says: the pages of a document that is drawn elsewhere.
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
    Around, LayRow, Laying, List, Listener, Look, Page, Row, Rows, Seen, Target, Ui, Went, divide,
    show_rows,
};
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;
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
    /// How high the view is where nothing takes of it. By this it is told which leaf is [read](Leaves::read), so that words
    /// about that leaf, which take some of the view, don't make it another.
    pub room: f32,
    /// Where something stands beneath the view and stays, over which the wheel turns the leaves all the same.
    pub foot: Option<Rect>,
    /// What shows on one, by its number from 0. It is asked for those in view alone.
    pub leaf: &'a dyn Fn(usize) -> Leaf,
    /// What stands with them.
    pub sheet: Sheet,
    /// What stands over them.
    pub over: Over<'a, I>,
}

/// The room for a leaf: how many of the display's own pixels the view is wide, and how many of those make one where the display
/// has no scale.
pub type LeafRoom = (u32, f32);

/// How many pixels wide and high a leaf shows in a room, by its number.
type Shape = Rc<dyn Fn(usize, LeafRoom) -> (u32, u32)>;

/// Leaves of paper that scroll, and where a person is among them. `D` is what tells one document from another.
pub struct Leaves<I, D> {
    list: List<usize, ()>,
    /// What names them as one: the region that takes the keyboard.
    whole: I,
    /// Whose they are, and how large each is.
    of: Option<(D, Shape)>,
    over: Pieces<I>,
    read: Option<usize>,
    /// The last that a person stayed at, and since when they are at the one they read.
    rests: (Option<usize>, f64),
    /// Those in view that are awaited, each with since when.
    awaited: Vec<(usize, f64)>,
    /// What room each had last.
    room: LeafRoom,
    /// How high the view was by which it is told which is read.
    high: f64,
}

impl<I: Clone + PartialEq + Hash, D: PartialEq> Leaves<I, D> {
    /// None yet. `name` tells them from other lists in the same window, and `whole` names them as one on the page.
    pub fn new(name: &'static str, whole: I) -> Self {
        Self {
            list: List::new(name, false),
            whole,
            of: None,
            over: Pieces::default(),
            read: None,
            rests: (None, 0.0),
            awaited: Vec::new(),
            room: (0, 1.0),
            high: 0.0,
        }
    }

    /// Says whose they are, how many, and how many pixels wide and high each shows in a room. That is asked of whoever draws
    /// them, so that a picture has its place to the pixel. Those of the same document again change nothing: a person who comes
    /// back finds them where they left them. Another's start at the top, however alike they are.
    pub fn set(
        &mut self,
        of: D,
        count: usize,
        shape: impl Fn(usize, LeafRoom) -> (u32, u32) + 'static,
    ) {
        if self.of.as_ref().is_some_and(|(own, _)| *own == of) {
            return;
        }
        // Until they are shown, by a width that is usual.
        let (wide, scale) = self.room;
        let room = (if wide == 0 { 700 } else { wide }, scale);
        let last = count.saturating_sub(1);
        let rows = (0..count).map(|index| {
            let under = if index == last { 0.0 } else { APART };
            (index, shape(index, room).1 as f32 / scale, (0.0, under))
        });
        self.list = List::new(self.list.name(), false);
        self.list.replace(0..0, rows.collect(), 0);
        self.of = Some((of, Rc::new(shape)));
        self.over = Pieces::default();
        (self.read, self.rests) = (None, (None, 0.0));
        self.awaited.clear();
    }

    /// What names them as one on the page.
    pub fn whole(&self) -> &I {
        &self.whole
    }

    /// Declares that the region that is open scrolls with them, for what stands over them and under them.
    pub fn declare_around<C: Clone>(&self, page: &mut Page<'_, I, C>) {
        self.list.declare(page);
    }

    /// Declares them as one region, a stop of its own from which the toolkit's keys scroll. A tool is told what `control`
    /// says, and nothing of each leaf.
    pub fn declare<C: Clone>(&self, page: &mut Page<'_, I, C>, control: Control<C>) {
        let stop = Stop::Tab;
        page.open(self.whole.clone(), Control { stop, ..control }, Vec::new());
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

    /// Goes to one of them, by its number from 0: its top is at the view's top then. Where another would be [read](Self::read) there,
    /// since this one is low or stands near the end, it is as near to that as this one is read at. Where
    /// all of them are in view it goes nowhere.
    pub fn go_to(&mut self, index: usize) {
        let Some(row) = self.list.rows().get(index) else {
            return;
        };
        let is_past = |from| self.at(from).is_some_and(|it| it > index);
        let (mut near, mut past) = (0.0, row.top);
        if is_past(past) {
            // The line that is read goes down all the way as the view does, so there is one place where it leaves this one.
            while past - near > 0.5 {
                let middle = f64::midpoint(near, past);
                *(if is_past(middle) {
                    &mut past
                } else {
                    &mut near
                }) = middle;
            }
            // Clear of that place, which a rounding might cross.
            near = (near - 0.5).max(0.0);
        } else {
            near = past;
        }
        self.list.jump_to(near);
    }

    /// Whether the person scrolled them in the frame that was shown last.
    pub fn is_scrolled(&self) -> bool {
        self.list.scrolled().is_some_and(|by| by != 0.0)
    }

    /// The same once they have stayed at it, for a tool.
    pub fn rests_at(&self) -> Option<usize> {
        self.rests.0
    }

    /// What room each had as they were last shown.
    pub fn room(&self) -> LeafRoom {
        self.room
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
        self.room = (wide.max(1.0) as u32, scale);
        let width = self.room.0 as f32 / scale;
        let mut showing = Showing {
            leaves: self,
            theme,
            place: (rect, left, width, scale),
            sheaf,
        };
        let usual = look(theme, width);
        let look = Look {
            // They are whole pixels high, so another display's scale has them measured anew, as other letters have a text.
            letters: usual.letters.wrapping_add(scale.to_bits().into()),
            ..usual
        };
        show_rows(&mut showing, ui, outer, &look);
        let own = showing.own();
        let page = ui.inside(sheaf.over.region).map(|(id, _)| id);
        let page = page.take_while(|id| **id != self.whole);
        self.over.hold_to(self.list.name(), ui, page);
        if ui.is_marked(&self.whole) {
            // Its sides stand beside the paper, on which the ring of a dark theme would hardly show.
            ring(ui, theme, own.inset(0.0, 4.0));
        }
        if let Some(foot) = sheaf.foot {
            self.list.turn_over(ui, foot);
        }
        self.high = sheaf.room.into();
        self.note(ui, rect.top);
        self.list.span()
    }

    /// Notes which is read, and whether the person stays there.
    fn note(&mut self, ui: &mut Ui<'_, I>, top: f32) {
        let now = ui.time();
        let read = self.at(self.list.distance(top));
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

    /// The one at the line that is read in a view this far from the top of everything. The line goes down the view as the person
    /// goes down the leaves.
    fn at(&self, from: f64) -> Option<usize> {
        let room = self.high;
        let rows = self.list.rows();
        let start = rows.first()?.top;
        let end = rows.last().map(|it| it.top + f64::from(it.height))?;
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
struct Showing<'a, 's, I, D> {
    leaves: &'a mut Leaves<I, D>,
    theme: &'a Theme,
    /// The view without the scroll bar, where each leaf starts in it, how wide it is, and the display's scale.
    place: (Rect, f32, f32, f32),
    sheaf: &'a Sheaf<'s, I>,
}

impl<I: Clone + PartialEq + Hash, D> Showing<'_, '_, I, D> {
    /// As much of the view as is the leaves' own.
    fn own(&self) -> Rect {
        let (rect, left, width, _) = self.place;
        let (top, bottom) = self.leaves.list.span();
        let top = top.clamp(rect.top, rect.bottom);
        Rect::new(left, top, left + width, bottom.clamp(top, rect.bottom))
    }
}

impl<I: Clone + PartialEq + Hash, D> Rows<I> for Showing<'_, '_, I, D> {
    type Key = usize;
    type Laid = ();

    fn parts(&mut self) -> Laying<'_, usize, (), impl LayRow<usize, ()>> {
        let room = self.leaves.room;
        let shape = self.leaves.of.as_ref().map(|(_, shape)| Rc::clone(shape));
        let lay = move |_: &mut dyn Backend, index: &usize, (): &mut ()| {
            let high = shape.as_ref().map_or(1, |shape| shape(*index, room).1);
            high as f32 / room.1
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
        ui.place(&self.leaves.whole, self.own());
        let (theme, (view, left, width, scale)) = (self.theme, self.place);
        let room = self.leaves.room;
        let shape = self.leaves.of.as_ref().map(|(_, shape)| Rc::clone(shape));
        let (ground, ink) = theme.paper;
        let now = ui.time();
        let was = std::mem::take(&mut self.leaves.awaited);
        for index in self.leaves.list.shown() {
            let height = self.leaves.list.rows()[index].height;
            let wide = shape.as_ref().map_or(room.0, |shape| shape(index, room).0);
            let wide = wide as f32 / scale;
            // One that is narrower than the view stands in its middle.
            let left = snapped(left + (width - wide) / 2.0, scale);
            let corner = Point::new(left, snapped(self.leaves.list.top(index), scale));
            let place = Rect::sized(corner, wide, height);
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
                job.width = (wide - 2.0 * pad).max(1.0);
                let words = ui.backend.lay(job);
                // At the top of what shows of it, so that a person at its middle reads them too.
                let last = place.bottom - pad - words.height;
                if corner.y + pad <= last {
                    let top = (corner.y.max(view.top) + pad).min(last);
                    ui.backend
                        .text(Point::new(corner.x + pad, top), &words, None);
                }
            }
            ui.backend.edge(place, 0.0, theme.width.thin, theme.rule);
        }
    }

    /// The page tells of them as one.
    fn describe(&mut self, _: Listener<'_, '_, I>) {}
}
