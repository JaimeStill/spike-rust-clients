//! Rows of any height in a view that scrolls, however many there are.
//!
//! Only what is in view is laid out and kept. A row out of view has the height it was measured at, and one
//! that isn't measured for the present width, scale, and fonts has an estimate, which a little of each frame
//! replaces. The view holds on to a row, so it doesn't move meanwhile.

mod coming;
mod end;
mod held;
mod rows;

pub use rows::{
    Around, FindPart, Focused, LayRow, Laying, Listener, Rows, Target, Wanted, show_rows,
};

use super::access::{Placed, Teller};
use super::budget::Left;
use crate::{Page, Ui};
use coming::{Coming, What};
use end::Tended;
use held::Held;
use native_interaction::{RING, Room, Stroke, Turn};
use native_interface::aria::NodeId;
use native_interface::{Many, node_id};
use native_surface::{Backend, Color, Point, Rect, Wheel};
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;

/// By how much less than its content a view may be that was made to fit it, in pixels.
const ROUNDING: f64 = 0.01;

/// How wide the scroll bar is, with the space around it.
pub(crate) const BAR: f32 = 12.0;
/// What an arrow key scrolls by.
pub(crate) const STEP: f64 = 60.0;
/// What one of a wheel's lines scrolls by, and how much of the way is left after a time, in seconds.
pub(crate) const LINE: f64 = 40.0;
pub(crate) const GLIDE: (f64, f64) = (0.1, 0.1);
/// Around what is brought into view. Over what is higher than the view it is the [`RING`].
const SPACE: f32 = 24.0;

/// What rows depend on, besides themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How wide they are.
    pub width: f32,
    /// What lengths and letters are multiplied by.
    pub scale: f32,
    /// Changes with what letters are drawn in, such as their family.
    pub letters: u64,
    /// Changes with what only painting depends on, such as the theme.
    pub paint: u64,
    /// The scroll bar, and it while it's under the pointer.
    pub bar: (Color, Color),
}

/// What a row is laid out as, as far as a list asks: which line stands where in it, so that a person's place holds in a row
/// that another takes the place of. What has no lines says none.
pub trait Lines: Default {
    /// The first line that ends beneath a height in it, or the last where none does, and where that starts.
    fn line_at(&self, _: f32) -> Option<(Spot, f32)> {
        None
    }

    /// Where the line starts that has this letter.
    fn top_of(&self, _: Spot) -> Option<f32> {
        None
    }
}

/// A letter in a row: which of its texts it is in, and its offset there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The text, in the order they stand.
    pub text: usize,
    /// The offset in it.
    pub offset: usize,
}

impl Lines for () {}

impl<T> Lines for Option<Rc<T>> {}

/// A row's place.
#[derive(Debug)]
pub struct Row<K, T> {
    /// What names it.
    pub key: K,
    /// Its top, from the top of everything.
    pub top: f64,
    /// How high it is, as far as it's known.
    pub height: f32,
    /// What it was laid out as, where it's in view.
    pub laid: T,
    /// The space above and below that belongs to it, before it's scaled.
    around: (f32, f32),
    /// How many rows above it is the first that a tool reads as one with it, and of that one, how many follow.
    pub(crate) back: u32,
    pub(crate) more: u32,
    /// The looks it was measured and laid out in, counted from 1.
    measured: u64,
    drawn: u64,
    /// Whether it came in the place of another, and wasn't measured since.
    is_new: bool,
    pub(crate) placed: Option<Placed>,
}

/// What a person saw of a list as a frame began, from the top of everything.
#[derive(Clone, Debug)]
pub struct Seen {
    /// From where to where.
    pub view: Range<f64>,
    /// Where they pressed it last, since they scrolled it.
    pub pressed: Option<f64>,
    /// Where its rows begin.
    pub rows: f64,
}

/// What became of what they saw, which stays where it is on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Went {
    /// How much further down it is now, from the top of everything.
    pub by: f64,
    /// Whether it is what they pressed.
    pub is_pressed: bool,
}

/// What the view holds on to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Anchor {
    /// The start, whatever comes to stand there.
    Start,
    /// The end, however much arrives.
    End,
    /// A row, and how far its top is above the view's.
    Row(usize, f32),
    /// How far the view's top is from the top of everything, until it is known what stands there.
    Part(f64),
    /// How far the view's top is from the end of the rows, whatever comes to them: what stands under them is pressed, or
    /// [waits for the person](Waiting). It is over with the [press](Pressing) and once none of that shows, and `follows` says
    /// whether the person follows the end, which this pauses.
    Under { from: f64, follows: bool },
}

/// Something under the rows that waits for the person to answer it. While any of it shows, what comes or goes leaves it where it
/// is on the screen, and the end isn't followed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waiting {
    /// What tells it from others.
    pub key: NodeId,
    /// Where it starts and ends, from the end of the rows.
    pub place: (f32, f32),
    /// How much of it has to show for a person to see it there, where it is as high as that.
    pub least: f32,
}

impl Waiting {
    /// Whether it shows in a view this high, whose top is this far from the end of the rows.
    fn shows(&self, from: f64, height: f32) -> bool {
        let (top, bottom) = self.place;
        let within = |it: f32| (f64::from(it) - from).clamp(0.0, height.into());
        let least = self.least.min(bottom - top).max(1.0);
        within(bottom) - within(top) >= f64::from(least)
    }
}

/// The rows, what is known of each, and which are in view. `K` names a row, and `T` is what it's laid out as.
pub struct List<K, T> {
    pub(crate) name: &'static str,
    pub(crate) rows: Vec<Row<K, T>>,
    anchor: Anchor,
    /// Whether it goes back to the end when it's scrolled there.
    follows: bool,
    look: Option<(Look, u64)>,
    measure: u64,
    pub(crate) draw: u64,
    /// Whether a top is out of date, and whether a height may be.
    pub(crate) moved: bool,
    pub(crate) unmeasured: bool,
    /// From the top of everything to the bottom, and to the top of the view.
    height: f64,
    offset: f64,
    /// How much room there is under everything, for what was pressed to stay where it is.
    room: f64,
    pub(crate) view: Rect,
    pub(crate) shown: Range<usize>,
    /// How far down the scroll bar's handle the pointer holds it.
    held: Option<f32>,
    /// Where a finger that scrolls was.
    finger: Option<Point>,
    /// How far the wheel has still to take it.
    glide: f64,
    /// By how much the person scrolled it in this frame, while they do.
    scrolled: Option<f64>,
    /// By how much it moved in this frame to show what they went to, as by Tab. All that is in it stood still in the page meanwhile,
    /// though it is elsewhere in the window.
    moved_for_focus: f64,
    /// Whether a key turned it in this frame.
    is_turned: bool,
    /// Where the person went down on it last, since they scrolled it.
    pressed: Option<Point>,
    /// Whether they are still down on it there.
    is_down: bool,
    /// Whether the view was at the start as they went down on it, which holds on to a row from then on until they let go.
    was_at_start: bool,
    /// How it follows its end, where it does so by itself.
    tended: Tended,
    /// Whether the rows are laid out for another look than in the frame before.
    is_reflowed: bool,
    /// What counts as the very top: further down than that where something came over what they were down on.
    top: f64,
    /// Whether what they pressed there stays in this frame, and so isn't brought into view.
    stays: bool,
    /// Whether what shows stays where it is in the window in the next frame, wherever the view stands then.
    outstays: bool,
    version: Option<u64>,
    coming: Coming<K>,
    /// Where what has the focus is, which is kept in view.
    kept: Held,
    /// How high what scrolls with the rows is, over them and under them.
    lead: (f32, f32),
    /// What of that waits for the person.
    waits: Vec<Waiting>,
    pub(crate) teller: Teller,
}

impl<K: Clone + PartialEq + Hash, T: Lines> List<K, T> {
    /// An empty one. `name` tells it from others in the window. One that follows stays at its end as more
    /// arrives, until the person scrolls up.
    pub fn new(name: &'static str, follows: bool) -> Self {
        Self {
            name,
            rows: Vec::new(),
            anchor: if follows { Anchor::End } else { Anchor::Start },
            follows,
            look: None,
            measure: 0,
            draw: 0,
            moved: true,
            unmeasured: false,
            height: 0.0,
            offset: 0.0,
            room: 0.0,
            view: Rect::default(),
            shown: 0..0,
            held: None,
            finger: None,
            glide: 0.0,
            scrolled: None,
            moved_for_focus: 0.0,
            is_turned: false,
            pressed: None,
            is_down: false,
            was_at_start: false,
            tended: Tended::new(follows),
            is_reflowed: false,
            top: 0.0,
            stays: false,
            outstays: false,
            version: None,
            coming: Coming::default(),
            kept: Held::default(),
            lead: (0.0, 0.0),
            waits: Vec::new(),
            teller: Teller::default(),
        }
    }

    /// The same, which shows its first row as it opens, whether or not it follows: from the end on, once a person has gone
    /// there.
    pub fn from_the_top(mut self) -> Self {
        self.anchor = Anchor::Part(0.0);
        self.tended.is_chosen = false;
        self
    }

    /// What tells it from others in the window.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Declares that it shows the region that is open, by its own name: see [`Page::scrolls`](crate::Page::scrolls).
    pub fn declare<I: Clone + PartialEq + Hash, C: Clone>(&self, page: &mut Page<'_, I, C>) {
        page.scrolls(self.name);
    }

    /// Every row.
    pub fn rows(&self) -> &[Row<K, T>] {
        &self.rows
    }

    /// The rows in view.
    pub fn shown(&self) -> Range<usize> {
        self.shown.clone()
    }

    /// The width rows were last laid out for.
    pub fn width(&self) -> Option<f32> {
        self.look.map(|(look, _)| look.width)
    }

    /// Where a row is in the window.
    pub fn top(&self, row: usize) -> f32 {
        self.on_screen(self.rows[row].top)
    }

    /// Where a distance from the top of everything is in the window.
    pub fn on_screen(&self, y: f64) -> f32 {
        self.view.top + (y - self.offset) as f32
    }

    /// The distance from the top of everything of a place in the window.
    pub fn distance(&self, y: f32) -> f64 {
        f64::from(y - self.view.top) + self.offset
    }

    /// Puts rows in place of others: what names each, its estimated height, and the space around it. What
    /// the rows there were laid out as goes over to the new ones, in order, for them to start from. The last `kept` of
    /// those there and of the new ones are the same rows, whatever names them now: the view that holds on to one of them
    /// goes on doing so, and stays.
    pub fn replace(&mut self, range: Range<usize>, with: Vec<(K, f32, (f32, f32))>, kept: usize) {
        let (from, old, new) = (range.start, range.len(), with.len());
        let kept = kept.min(old).min(new);
        let earlier = self.rows[range.clone()].iter_mut();
        let mut earlier: Vec<_> = earlier
            .map(|row| (std::mem::take(&mut row.laid), row.height))
            .collect();
        let mut same = earlier.split_off(old - kept).into_iter();
        let mut earlier = earlier.into_iter();
        let rows = with.into_iter().enumerate();
        let rows = rows.map(|(index, (key, estimate, around))| {
            let found = if index < new - kept {
                earlier.next()
            } else {
                same.next()
            };
            let (laid, height) = found.unwrap_or((T::default(), estimate));
            Row {
                key,
                top: 0.0,
                height,
                laid,
                around,
                back: 0,
                more: 0,
                measured: 0,
                drawn: 0,
                is_new: true,
                placed: None,
            }
        });
        let rows: Vec<_> = rows.collect();
        self.rows.splice(range, rows);
        let changed = self.teller.changed.unwrap_or(usize::MAX);
        self.teller.changed = Some(changed.min(from));
        if let Anchor::Row(row, shift) = &mut self.anchor
            && *row >= from
        {
            if *row >= from + old - kept {
                *row = *row + new - old;
            } else if *row >= from + new - kept {
                (*row, *shift) = ((from + new - kept).saturating_sub(1), 0.0);
            }
        }
        self.moved = true;
        self.unmeasured = true;
    }

    /// Has a tool read these rows as one, as the pieces of a paragraph: the others are told inside the first of them, after
    /// what is in that, so the node of each is a plain one.
    ///
    /// Each row holds where its run starts, and the first how many follow. [`Self::replace`] makes rows that are in no run,
    /// and leaves the others as they are: whoever replaces rows joins every run again that they were in, or are, before the
    /// list is described, or a run would reach past its end.
    pub fn join(&mut self, rows: Range<usize>) {
        let count = |rows: usize| u32::try_from(rows).unwrap_or(u32::MAX);
        let more = count(rows.len().saturating_sub(1));
        for (back, row) in self.rows[rows].iter_mut().enumerate() {
            row.back = count(back);
            row.more = if back == 0 { more } else { 0 };
        }
    }

    /// Names the rows from this one on anew, each as the same row that it was.
    pub fn rename(&mut self, from: usize, name: impl Fn(&K) -> K) {
        for row in &mut self.rows[from..] {
            row.key = name(&row.key);
        }
        let changed = self.teller.changed.unwrap_or(usize::MAX);
        self.teller.changed = Some(changed.min(from));
    }

    /// Changes the space around a row.
    pub fn set_around(&mut self, row: usize, around: (f32, f32)) {
        self.rows[row].around = around;
        self.moved = true;
    }

    /// Takes over the rows there are now, and keeps what it knows of those that stay. Rows that come or go in
    /// several places at once cost those between them too.
    pub(crate) fn sync(
        &mut self,
        count: usize,
        key: impl Fn(usize) -> K,
        estimate: f32,
        around: impl Fn(usize) -> (f32, f32),
    ) {
        if let Some(first) = self.rows.first().filter(|_| count > 0)
            && first.key != key(0)
        {
            // Some went from the start, or came there, and as many may have at the end: what the view holds on to is among
            // those between.
            let new = key(0);
            if let Some(gone) = self.rows.iter().position(|row| row.key == new) {
                self.replace(0..gone, Vec::new(), 0);
            } else if let Some(come) = (1..count).find(|index| key(*index) == first.key) {
                let new = (0..come).map(|index| (key(index), estimate, around(index)));
                self.replace(0..0, new.collect(), 0);
            }
        }
        let old = self.rows.len();
        let both = old.min(count);
        let same = |index: &usize| self.rows[*index].key == key(*index);
        let first = (0..both).take_while(same).count();
        let same = |back: &usize| self.rows[old - back].key == key(count - back);
        let last = (1..=both - first).take_while(same).count();
        if (first, last) != (old, 0) || old != count {
            let new = (first..count - last).map(|index| (key(index), estimate, around(index)));
            let new = new.collect();
            self.replace(first..old - last, new, 0);
        }
        for (index, own) in self.rows.iter_mut().enumerate() {
            // Its neighbors may be others now.
            let around = around(index);
            self.moved |= std::mem::replace(&mut own.around, around) != around;
        }
        for row in &mut self.rows {
            // What it says may be another thing now.
            row.measured = 0;
            row.drawn = 0;
            if let Some(placed) = &mut row.placed {
                placed.is_stale = true;
            }
        }
        self.teller.look_again(0);
        self.unmeasured = true;
    }

    /// Fits everything to a view, and lays out what is in it with `lay`, which returns a row's height.
    fn settle(
        &mut self,
        (mut budget, backend): (Left<'_>, &mut dyn Backend),
        view: Rect,
        look: &Look,
        lay: &mut dyn FnMut(&mut dyn Backend, &K, &mut T) -> f32,
    ) {
        self.refresh(backend, look);
        self.view = view;
        let before = self.shown.clone();
        // What the view holds on to may have come in the place of another. It's laid out first, for that says where the view
        // is, and it may not be in view by the height of the one before it.
        let held = match self.anchor {
            Anchor::Row(row, _) if self.rows.get(row).is_some_and(|it| it.is_new) => Some(row),
            _ => None,
        };
        budget.spend(|| {
            if let Some(row) = held {
                self.lay(backend, row, lay);
            }
            loop {
                self.place();
                self.offset = self.anchored();
                self.shown = self.within(self.offset, f64::from(view.height()));
                // From what the view holds on to, so that no more is laid out than it has room for.
                let undrawn = |row: &usize| self.rows[*row].drawn != self.draw;
                let mut rows = self.shown.clone();
                let next = if self.anchor == Anchor::End {
                    rows.rfind(undrawn)
                } else {
                    rows.find(undrawn)
                };
                let Some(row) = next else {
                    return;
                };
                self.lay(backend, row, lay);
            }
        });
        // No more than it takes, and never more than before: what comes takes it up, and so does scrolling back.
        let under = self.offset + f64::from(view.height()) - self.height;
        self.room = self.room.min(under).max(0.0);
        if let Anchor::Part(_) = self.anchor {
            let offset = self.aimed();
            if offset <= 0.0 && !self.follows {
                self.anchor = Anchor::Start;
            } else {
                self.hold_at(offset);
            }
        }
        for row in before.chain(held) {
            if !self.shown.contains(&row)
                && let Some(row) = self.rows.get_mut(row)
            {
                row.laid = T::default();
                row.drawn = 0;
            }
        }
    }

    /// Notices what changed in how everything looks.
    fn refresh(&mut self, backend: &dyn Backend, look: &Look) {
        let now = (*look, backend.fonts());
        self.is_reflowed = false;
        if self.look == Some(now) {
            return;
        }
        let is_measured = self.look.is_some_and(|(before, fonts)| {
            (before.width, before.scale, before.letters, fonts)
                == (look.width, look.scale, look.letters, now.1)
        });
        if self.look.is_none_or(|(_, fonts)| fonts != now.1) {
            // Their letters may be gone.
            for row in &mut self.rows {
                row.laid = T::default();
            }
        }
        self.look = Some(now);
        self.draw += 1;
        self.teller.look_again(0);
        if !is_measured {
            self.measure += 1;
            self.is_reflowed = true;
            self.unmeasured = true;
            // The space around rows follows the scale.
            self.moved = true;
        }
    }

    /// Works out every top.
    fn place(&mut self) {
        if !std::mem::take(&mut self.moved) {
            return;
        }
        let mut changed = None;
        let scale = self.look.map_or(1.0, |(look, _)| look.scale);
        let mut y = f64::from(self.lead.0);
        for (index, row) in self.rows.iter_mut().enumerate() {
            y += f64::from((row.around.0 * scale).round());
            if changed.is_none() && row.top.to_bits() != y.to_bits() {
                changed = Some(index);
            }
            row.top = y;
            y += f64::from(row.height + (row.around.1 * scale).round());
        }
        self.height = y + f64::from(self.lead.1);
        // Where the first that moved starts, the one before it ends.
        let last = changed.unwrap_or(self.rows.len()).saturating_sub(1);
        self.teller.look_again(self.head_of(last));
    }

    /// The first of the rows that this one is joined to, whose node goes on to the end of the last of them.
    fn head_of(&self, row: usize) -> usize {
        let back = self.rows.get(row).map_or(0, |row| row.back as usize);
        row.saturating_sub(back)
    }

    /// How far there is to scroll. What fits but for how a place is rounded has nowhere to go.
    fn length(&self) -> f64 {
        let over = self.height + self.room - f64::from(self.view.height());
        if over < ROUNDING { 0.0 } else { over }
    }

    /// Whether there is more than the view has room for, and so a scroll bar.
    pub(crate) fn has_bar(&self) -> bool {
        self.length() > 0.0
    }

    fn anchored(&self) -> f64 {
        self.aimed().round()
    }

    /// The same, before it is brought to a whole pixel.
    fn aimed(&self) -> f64 {
        let offset = match self.anchor {
            Anchor::Start => 0.0,
            Anchor::End => self.length(),
            Anchor::Row(row, shift) => {
                let row = self.rows.get(row);
                row.map_or(0.0, |row| row.top + f64::from(shift))
            }
            Anchor::Part(offset) => offset,
            Anchor::Under { from, .. } => self.end_of_rows() + from,
        };
        offset.clamp(0.0, self.length())
    }

    fn within(&self, offset: f64, height: f64) -> Range<usize> {
        let bottom = |row: &Row<K, T>| row.top + f64::from(row.height);
        let start = self.rows.partition_point(|row| bottom(row) < offset);
        // Beneath them all, the view holds on to the last.
        let start = start.min(self.rows.len().saturating_sub(1));
        let end = self.rows.partition_point(|row| row.top <= offset + height);
        start..end.max(start)
    }

    fn lay(
        &mut self,
        backend: &mut dyn Backend,
        row: usize,
        lay: &mut dyn FnMut(&mut dyn Backend, &K, &mut T) -> f32,
    ) {
        let own = &mut self.rows[row];
        if own.drawn != self.draw {
            // Where the row that was here before had the line that stands at the top of the view.
            let line = match self.anchor {
                Anchor::Row(held, shift) if held == row && own.is_new => own
                    .laid
                    .line_at(shift)
                    .map(|(spot, top)| (spot, shift - top)),
                _ => None,
            };
            let height = lay(backend, &own.key, &mut own.laid);
            own.drawn = self.draw;
            let line = line.and_then(|(spot, down)| Some(own.laid.top_of(spot)? + down));
            self.measured(row, height);
            if let (Anchor::Row(_, shift), Some(line)) = (&mut self.anchor, line) {
                *shift = line;
            }
        }
    }

    /// Notes a row's height.
    fn measured(&mut self, row: usize, height: f32) {
        let own = &mut self.rows[row];
        let is_known = std::mem::replace(&mut own.measured, self.measure) != 0;
        let old = std::mem::replace(&mut own.height, height);
        let is_new = std::mem::take(&mut own.is_new);
        if old.to_bits() == height.to_bits() {
            return;
        }
        if let Some(placed) = &mut own.placed {
            placed.has_parts = false;
        }
        // Whether it says something else than it did.
        let has_turned = !is_new && !is_known && !self.is_reflowed;
        // The line at the top of the view stays there, about as far down its row as it was: the row has the same lines,
        // broken otherwise. In one that came in its place, that is told by the line, and else it's as far down as it was.
        if !is_new
            && !has_turned
            && let Anchor::Row(held, shift) = &mut self.anchor
            && *held == row
            && *shift > 0.0
            && *shift < old
        {
            *shift *= height / old;
        }
        self.moved = true;
    }

    /// Spends a little time on measuring what is out of view. Returns whether some is left to measure, or
    /// something has moved since it was painted, so that another frame has to come.
    fn measure(
        &mut self,
        (mut budget, backend): (Left<'_>, &mut dyn Backend),
        lay: &mut dyn FnMut(&mut dyn Backend, &K, &mut T) -> f32,
    ) -> bool {
        if !self.unmeasured {
            return false;
        }
        // From the view outwards, since the next to be seen is near.
        let (mut above, mut below) = (self.shown.start, self.shown.start);
        let mut is_below = false;
        let had_moved = std::mem::take(&mut self.moved);
        self.unmeasured = budget.work(|| {
            let behind = |row: &usize| self.rows[*row].measured != self.measure;
            // Each way in turn, and only the way that has some left: a step is a row measured.
            is_below = above == 0 || below < self.rows.len() && !is_below;
            let next = if is_below {
                let next = (below..self.rows.len()).find(behind);
                below = next.map_or(self.rows.len(), |row| row + 1);
                next
            } else {
                let next = (0..above).rfind(behind);
                above = next.unwrap_or(0);
                next
            };
            if let Some(row) = next {
                let height = lay(backend, &self.rows[row].key, &mut T::default());
                self.measured(row, height);
            }
            above > 0 || below < self.rows.len()
        });
        let has_moved = std::mem::replace(&mut self.moved, had_moved);
        self.moved |= has_moved;
        self.unmeasured || has_moved
    }

    /// Moves the view to an offset from the top of everything.
    pub fn scroll_to(&mut self, offset: f64) {
        // The very top is where it was before anything came over it.
        self.top = 0.0;
        if self.tends() {
            self.go(offset);
        } else if self.follows && offset >= self.length() - 1.0 {
            self.anchor = Anchor::End;
        } else if !self.follows && offset <= 0.0 {
            self.anchor = Anchor::Start;
        } else {
            self.hold_at(offset.clamp(0.0, self.length()));
        }
    }

    /// The row at this height in the window, or else the nearest: the one that [`resize`](Self::resize) holds there. It counts
    /// from where the view is going, and not from where it was shown last.
    pub fn held_at(&mut self, at: f32) -> Option<usize> {
        self.place();
        let y = self.aimed() + f64::from(at - self.view.top);
        let ends = |row: &Row<K, T>| row.top + f64::from(row.height) <= y;
        let last = self.rows.len().checked_sub(1)?;
        Some(self.rows.partition_point(ends).min(last))
    }

    /// Gives every row the height it has now, by whoever knows them all beforehand, as where what is in them shows larger. What
    /// is at this height in the window stays there, as far as the ends of everything let it: as far down its row, as a share of
    /// that.
    ///
    /// It holds nothing itself. It [moves the view](Self::scroll_to), once, and what holds the view from there on is what always
    /// does, the row at its top. So what comes or goes over the rows in the same frame is counted after it, and what stayed here
    /// stays by both.
    pub fn resize(&mut self, high: impl Fn(&K) -> f32, at: f32) {
        let Some(index) = self.held_at(at) else {
            return;
        };
        let down = f64::from(at - self.view.top);
        let y = self.aimed() + down;
        let own = &self.rows[index];
        // Between two rows, or over them all, it is as far from the next as it was.
        let part = (y - own.top).clamp(0.0, own.height.into());
        let rest = y - own.top - part;
        let share = part / f64::from(own.height.max(1.0));
        for row in &mut self.rows {
            row.height = high(&row.key);
            (row.measured, row.drawn) = (self.measure, 0);
            if let Some(placed) = &mut row.placed {
                placed.has_parts = false;
            }
        }
        self.moved = true;
        self.place();
        let own = &self.rows[index];
        self.scroll_to(own.top + share * f64::from(own.height) + rest - down);
    }

    /// [Moves the view](Self::scroll_to) at a person's word, as they name a place. What the wheel still had to glide over ends.
    pub fn jump_to(&mut self, offset: f64) {
        self.glide = 0.0;
        self.scroll_to(offset);
    }

    /// Whether it follows its end by the rule of a list of controls ([`Tended`]).
    fn tends(&self) -> bool {
        self.tended.is_on && self.follows
    }

    /// Moves the view, from where it's going to be after what has moved it already.
    pub fn scroll_by(&mut self, distance: f64) {
        self.scroll_to(self.anchored() + distance);
    }

    /// Moves the view by a line, or by nearly a view. Less than 0 is up.
    pub fn scroll_lines(&mut self, count: f64) {
        self.scroll_by(STEP * count);
    }

    /// See [`Self::scroll_lines`].
    pub fn scroll_pages(&mut self, count: f64) {
        let page = f64::from(self.view.height()) - STEP;
        self.scroll_by(page.max(STEP) * count);
    }

    /// Goes to the end, and stays there as more arrives.
    pub fn follow(&mut self) {
        self.anchor = Anchor::End;
        self.room = 0.0;
    }

    /// Has what shows stay where it is in the window as it is shown next, where the view stands higher or lower then: as where
    /// what stood over the view scrolls with the rows from then on. Else it goes with the view, but for what [waits](Waiting) and shows
    /// from its beginning: that stays as far as the view doesn't cover it. The end is followed on.
    pub fn outstay(&mut self) {
        self.outstays = true;
    }

    /// Stays where the view is, also when more arrives.
    pub fn hold(&mut self) {
        if self.anchor == Anchor::End {
            self.hold_at(self.offset);
        }
    }

    /// Holds on to the first row in a view that starts at an offset, or to the last where the view is beneath them all.
    fn hold_at(&mut self, offset: f64) {
        let above = |row: &Row<K, T>| row.top + f64::from(row.height) <= offset;
        let row = self.rows.partition_point(above);
        self.hold_row(row.min(self.rows.len().saturating_sub(1)), offset);
    }

    /// Holds on to a row, wherever it stands to a view that starts at an offset.
    fn hold_row(&mut self, row: usize, offset: f64) {
        if let Some(own) = self.rows.get(row) {
            self.anchor = Anchor::Row(row, (offset - own.top) as f32);
        }
    }

    /// Begins a frame: reads what the person does to the list, and says what they saw of it. It comes before the list is given
    /// what there is now, and so does [`Self::go_with`].
    fn begin<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        rect: Rect,
    ) -> (Option<Vec<Stroke>>, Seen) {
        if std::mem::take(&mut self.outstays) {
            let by = divide(rect).0.top - self.view.top;
            match &mut self.anchor {
                Anchor::Row(row, shift) => {
                    // Over the first row there is nothing to show.
                    let top = self.rows.get(*row).map_or(0.0, |it| it.top as f32);
                    *shift = (*shift + by).max(-top);
                }
                Anchor::Under { from, .. } => *from += f64::from(by),
                // At the very top it is what stands there that shows, and it goes with the view.
                Anchor::Part(offset) if *offset >= self.top + 0.5 => {
                    *offset = (*offset + f64::from(by)).max(0.0);
                }
                Anchor::Part(_) | Anchor::Start | Anchor::End => {}
            }
        } else if let Anchor::Under { from, .. } = &mut self.anchor {
            // What waits is answered where it stands, so the first that shows stays there where the view moves away from under it, and
            // goes down only as far as the view would cover its beginning. Who reads on from its middle goes with the view.
            let by = f64::from(divide(rect).0.top - self.view.top);
            let high = self.view.height();
            let first = self.waits.iter().find(|it| it.shows(*from, high));
            let begins = first.map(|it| f64::from(it.place.0));
            // It may be cut by a rounding.
            if let Some(begins) = begins.filter(|it| *it >= *from - 1.0) {
                *from = (*from + by).min(begins);
            }
        }
        let strokes = self.hear_press(ui, rect, false);
        let from = self.aimed();
        let down = |at: Point| f64::from(at.y - self.view.top) + from;
        let seen = Seen {
            view: from..from + f64::from(self.view.height()),
            pressed: self.pressed.map(down),
            rows: self.lead.0.into(),
        };
        (strokes, seen)
    }

    /// Notes whether the pointer is down on what shows. While it is, a view that is at one of its ends holds on to the row that is
    /// pressed, so that rows that come or go leave it where it is, and the click is that row's. As they let go it is at the
    /// start again, unless something has come meanwhile.
    ///
    /// `is_tended` says that this list follows [its end](Tended) by itself. Whoever shows the rows of another owns its end, as a
    /// conversation, where a selection holds it too.
    ///
    /// It comes before the rows there are now are taken over, since the row to hold on to is the one that the person saw. Asked
    /// again in the same frame, by [`Self::begin`], it does nothing more.
    fn hear_press<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &Ui<'_, I>,
        rect: Rect,
        is_tended: bool,
    ) -> Option<Vec<Stroke>> {
        // Rows may have come since, which have no place yet.
        self.place();
        let strokes = ui.strokes(self.name, rect);
        let (view, _) = divide(rect);
        if strokes.is_none() {
            self.let_go();
        }
        for stroke in strokes.iter().flatten() {
            match *stroke {
                Stroke::Down { at, .. } => {
                    self.pressed = Some(at).filter(|at| view.contains(*at));
                    self.is_down = self.pressed.is_some();
                    if self.is_down && is_tended {
                        self.begin_press(at);
                    }
                    let (y, end) = (self.distance(at.y), self.end_of_rows());
                    if self.is_down && self.lead.1 > 0.0 && y >= end {
                        let follows = match self.anchor {
                            Anchor::Under { follows, .. } => follows,
                            own => own == Anchor::End,
                        };
                        let from = self.aimed() - end;
                        self.anchor = Anchor::Under { from, follows };
                    }
                    if self.is_down && self.anchor == Anchor::Start {
                        self.was_at_start = true;
                        self.hold_under(at);
                    }
                }
                Stroke::Up => self.let_go(),
                _ => {}
            }
        }
        strokes
    }

    fn let_go(&mut self) {
        self.is_down = false;
        if std::mem::take(&mut self.was_at_start) && self.aimed() < 0.5 {
            self.anchor = Anchor::Start;
        }
    }

    /// Stays with what [went](Went) as far as this, so that it is where it was on the screen. The end is followed on, and at the
    /// very top nothing is held, so that what comes there is seen. But while the pointer is down on something that stays there
    /// too, or it would lose the click. What came over it then shows with the next that comes, and nothing jumps as the press
    /// ends.
    ///
    /// What was pressed stays also where too little is left under it, for which there is room then until the person scrolls
    /// back or more comes; and it isn't brought further into view.
    fn go_with(&mut self, went: Went) {
        if matches!(self.anchor, Anchor::End | Anchor::Under { .. }) {
            return;
        }
        let (by, offset) = (went.by, self.aimed());
        let is_top = offset < self.top + 0.5;
        let is_held = by == 0.0 || !is_top || went.is_pressed && self.is_down;
        let offset = if is_held { offset + by } else { 0.0 };
        if is_top {
            self.top = offset;
        }
        self.anchor = Anchor::Part(offset);
        self.stays = went.is_pressed && is_held;
        if self.stays {
            // As much as it takes, once it is known where everything is.
            self.room = f64::INFINITY;
        }
    }

    /// Gives what isn't a row, and scrolls with them all, room over and under them, and takes in what of it waits for the
    /// person. The first of that which showed and is still there stays where it was; and laid out for another `look`, which
    /// makes it higher or lower, as far down it as the view was. Where nothing holds what stands under the
    /// rows any more, the view goes back to the end if that is followed, and else stays.
    fn set_lead<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        lead: (f32, f32),
        waits: Vec<Waiting>,
        look: &Look,
    ) {
        let is_reflowed = self.look.is_some_and(|(it, _)| {
            (it.width, it.scale, it.letters) != (look.width, look.scale, look.letters)
        });
        self.moved |= std::mem::replace(&mut self.lead, lead) != lead;
        let before = std::mem::replace(&mut self.waits, waits);
        let Anchor::Under { from, follows } = &mut self.anchor else {
            return;
        };
        let (follows, high) = (*follows, self.view.height());
        let mut shown = before.iter().filter(|it| it.shows(*from, high));
        let stays = shown.find_map(|was| {
            let now = self.waits.iter().find(|it| it.key == was.key)?;
            let [had, has] = [was, now].map(|it| f64::from(it.place.1 - it.place.0).max(1.0));
            let within = (*from - f64::from(was.place.0)).max(0.0);
            let grown = if is_reflowed {
                within * (has / had - 1.0)
            } else {
                0.0
            };
            Some(f64::from(now.place.0 - was.place.0) + grown)
        });
        *from += stays.unwrap_or_default();
        let from = *from;
        // As much as it takes, where less stands under it now. Laid out anew it has another place anyway.
        self.room = if is_reflowed { 0.0 } else { f64::INFINITY };
        let pressing = ui.pressing();
        if pressing.is_on() {
            if let Some(left) = pressing.left() {
                ui.backend.wake_after(left);
            }
        } else if !self.waits.iter().any(|it| it.shows(from, high)) {
            if follows {
                self.follow();
            } else {
                self.place();
                self.hold_at(self.aimed());
            }
        }
    }

    /// Holds on to what [waits](Waiting) for the person, as soon as any of it shows, however the view came there.
    fn hold_what_waits(&mut self, follows: bool) {
        let from = self.offset - self.end_of_rows();
        let high = self.view.height();
        if self.waits.iter().any(|it| it.shows(from, high)) {
            self.anchor = Anchor::Under { from, follows };
        }
    }

    /// Whether any of what waits for the person shows.
    pub fn shows_waiting(&self) -> bool {
        let from = self.offset - self.end_of_rows();
        self.waits
            .iter()
            .any(|it| it.shows(from, self.view.height()))
    }

    /// Whether the person follows the end, also where that is paused.
    fn is_followed(&self) -> bool {
        matches!(
            self.anchor,
            Anchor::End | Anchor::Under { follows: true, .. }
        )
    }

    /// Where the rows start and end on the screen, with the space around them.
    pub fn span(&self) -> (f32, f32) {
        let end = self.end_of_rows();
        (self.on_screen(f64::from(self.lead.0)), self.on_screen(end))
    }

    /// How high the rows are, with the space around them.
    fn rows_high(&self) -> f64 {
        self.end_of_rows() - f64::from(self.lead.0)
    }

    /// By how much the rows, which `had` this height, moved what stands this far from the top of everything: nothing, where it
    /// isn't under them.
    fn has_grown(&self, top: f64, had: Option<f64>) -> f64 {
        let had = had.filter(|had| top >= f64::from(self.lead.0) + had - 0.5);
        had.map_or(0.0, |had| self.rows_high() - had)
    }

    /// Where the rows end and what stands under them begins, from the top of everything.
    fn end_of_rows(&self) -> f64 {
        self.height - f64::from(self.lead.1)
    }

    /// Brings a part of everything into view, by how far its top and bottom are from the top, with some space around it:
    /// one over the rows or under them.
    fn reveal_part(&mut self, part: (f64, f64)) {
        if let Some(offset) = self.offset_for(part, self.anchored()) {
            self.scroll_to(offset);
        }
    }

    /// Where a view at `offset` goes to have this part of everything in it, with some space around it: no further than it
    /// has to. Of a part with no room for all of it, the start is in view. `None` where it is in view already.
    fn offset_for(&self, (top, bottom): (f64, f64), offset: f64) -> Option<f64> {
        let space = f64::from(self.space_around((bottom - top) as f32));
        let first = top - space;
        let last = (bottom + space - f64::from(self.view.height())).min(first);
        if offset > first {
            Some(first)
        } else {
            (offset < last).then_some(last)
        }
    }

    /// Brings the rows into view, unless this much of them is there already, or as much as there is or as there is room for:
    /// their start, or where the view is past that, their end, which is nearer.
    fn reveal_rows(&mut self, least: f32) {
        let (top, bottom) = (f64::from(self.lead.0), self.height - f64::from(self.lead.1));
        let view = f64::from(self.view.height());
        let offset = self.anchored();
        let least = f64::from(least).min(bottom - top).min(view);
        if bottom.min(offset + view) - top.max(offset) >= least {
            return;
        }
        self.reveal_part(if offset > top {
            (bottom - least, bottom)
        } else {
            (top, top + least)
        });
    }

    /// Brings a row into view once it is there, and once the person doesn't scroll. Whatever is brought after it takes its
    /// place, and so does what they go to as it comes or while it waits for them. One with the focus stays where it is.
    pub fn bring(&mut self, row: K) {
        self.coming.bring(What::Row(row));
    }

    /// The same of a part of everything, which goes before what they go to as it comes, and which whoever shows the list places in each frame, by [`Rows::came`].
    pub fn bring_part(&mut self) {
        self.coming.bring(What::Part);
    }

    /// Where what is still to be brought is now, where that is a row; `part` is where it is else.
    fn place_of_coming(&self, part: Option<Target<T>>) -> Option<Target<T>> {
        match self.coming.what()? {
            What::Row(key) => {
                let row = self.rows.iter().position(|row| row.key == *key);
                row.map(Target::Row)
            }
            What::Part => part,
        }
    }

    /// How high a view of rows this wide has to be, up to `most`: all of them where they fit in that. No more are laid out for
    /// it than show.
    pub(crate) fn fit_rows<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        most: f32,
        look: &Look,
        lay: &mut dyn FnMut(&mut dyn Backend, &K, &mut T) -> f32,
    ) -> f32 {
        let view = Rect::new(0.0, 0.0, look.width, most.max(0.0));
        self.settle(ui.budget(), view, look, lay);
        (self.height as f32).min(view.height())
    }

    /// Whether the end is in view.
    pub fn is_at_end(&self) -> bool {
        self.offset >= self.length() - 1.0
    }

    /// The space around what is brought into view.
    fn space(&self) -> f32 {
        SPACE.min(self.view.height() / 4.0)
    }

    /// The same around a part this high, but no more than leaves the whole part in view. Of one with no room for all of it the
    /// start shows, with a [ring](RING) over it.
    fn space_around(&self, high: f32) -> f32 {
        let room = (self.view.height() - high) / 2.0;
        // What whoever shows the list made just as high as the view is that, whatever its places were rounded to.
        self.space()
            .min(if room < -0.05 { RING } else { room.max(0.0) })
    }

    /// Brings a part of a row into view, from its own top, with some space around it. `None` is all of it, or
    /// as much from its start as there is room for.
    fn reveal(
        &mut self,
        (mut budget, backend): (Left<'_>, &mut dyn Backend),
        row: usize,
        lay: &mut dyn FnMut(&mut dyn Backend, &K, &mut T) -> f32,
        part: impl FnOnce(&T) -> Option<(f32, f32)>,
    ) {
        budget.spend(|| self.lay(backend, row, lay));
        self.place();
        let own = &self.rows[row];
        let (top, bottom) = part(&own.laid).unwrap_or((0.0, own.height));
        let place = (own.top + f64::from(top), own.top + f64::from(bottom));
        let offset = self.offset_for(place, self.offset);
        if self.tends() {
            self.go_to(row, offset.unwrap_or(self.offset));
        } else if let Some(offset) = offset {
            self.hold_row(row, offset);
        } else {
            // It stays there, also where more arrives at the end.
            self.hold();
            return;
        }
        // It is dropped again if it isn't in view after all.
        self.shown = self.shown.start.min(row)..self.shown.end.max(row + 1);
    }

    /// Follows the wheel, a finger on the view, a drag of the scroll bar, and the keys that scroll the region it shows
    /// ([`Page::scrolls`](crate::Page::scrolls)). The keyboard moves the view with the focus too, or by commands. Says whether
    /// it could: nothing scrolls what is covered.
    fn scroll<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        rect: Rect,
        strokes: Option<Vec<Stroke>>,
    ) -> bool {
        let (view, track) = divide(rect);
        self.is_turned = false;
        if view.height() < 1.0 || view.width() < 1.0 {
            ui.cramp(self.name);
        }
        let Some(strokes) = strokes else {
            (self.held, self.finger, self.glide) = (None, None, 0.0);
            return false;
        };
        for stroke in strokes {
            match stroke {
                Stroke::Wheel(wheel) => self.turn(ui, wheel),
                Stroke::Turn(turn) => {
                    self.glide = 0.0;
                    self.is_turned = true;
                    match turn {
                        Turn::Lines(count) => self.scroll_lines(count),
                        Turn::Pages(count) => self.scroll_pages(count),
                        Turn::Start => self.scroll_to(0.0),
                        Turn::End => self.scroll_to(f64::MAX),
                        // `Across` does what is done to the side.
                        Turn::Across(_) => {}
                    }
                }
                Stroke::Down { at, scrolls } => {
                    if track.contains(at) && self.length() > 0.0 {
                        let (handle, _) = self.handle(track);
                        // A press beside the handle brings it there.
                        let into = at.y - handle.top;
                        let is_on = (0.0..=handle.height()).contains(&into);
                        self.held = Some(if is_on { into } else { handle.height() / 2.0 });
                        self.drag_bar(track, at);
                    } else if scrolls && view.contains(at) {
                        self.finger = Some(at);
                    }
                }
                Stroke::Moved { at, may } => {
                    self.drag_bar(track, at);
                    if let Some(finger) = &mut self.finger {
                        let from = std::mem::replace(finger, at);
                        if if at.y < from.y { may.0 } else { may.1 } {
                            self.scroll_by(f64::from(from.y - at.y));
                        }
                    }
                }
                Stroke::Up => (self.held, self.finger) = (None, None),
                // Whoever knows how large what is in it is does this, and `Across` the other.
                Stroke::Zoom { .. } | Stroke::Across(_) => {}
            }
        }
        true
    }

    /// Notes by how much the person has scrolled it in this frame, from an offset. They scroll it while the wheel glides on, and
    /// while they hold the bar or a finger there, though it goes nowhere.
    fn note_scrolled(&mut self, before: f64) {
        let by = self.anchored() - before;
        self.scrolled = (by != 0.0 || self.is_held()).then_some(by);
        if by != 0.0 {
            // From here on they read.
            self.pressed = None;
        }
    }

    /// Whether the wheel glides on, or a person holds the bar, or a finger there. The next frame comes by itself then, or as
    /// they let go.
    fn is_held(&self) -> bool {
        self.glide != 0.0 || self.held.is_some() || self.finger.is_some()
    }

    /// By how much the person scrolled it in the frame that was shown last, down where that is more than 0: `None` where they
    /// didn't scroll it.
    pub fn scrolled(&self) -> Option<f64> {
        self.scrolled
    }

    /// Says how far it can be scrolled from where it came to be, for the next frame to know which list the wheel is for.
    fn show_room<I: Clone + PartialEq + Hash>(&self, ui: &mut Ui<'_, I>, rect: Rect) {
        let offset = self.offset;
        ui.show_room(Room {
            list: self.name,
            rect,
            above: offset,
            below: self.length() - offset,
            by_hand: self.scrolled.unwrap_or_default() + self.moved_for_focus,
            jumped: self.is_turned || self.moved_for_focus != 0.0,
        });
    }

    /// Has the wheel turn it here too, over what stands beside it and scrolls nothing itself. What scrolls there comes first.
    pub fn turn_over<I: Clone + PartialEq + Hash>(&self, ui: &mut Ui<'_, I>, rect: Rect) {
        ui.lend_wheel(self.name, rect);
    }

    /// Follows the wheel: fingers at once, and notches over a few frames.
    fn turn<I: Clone + PartialEq + Hash>(&mut self, ui: &mut Ui<'_, I>, wheel: Wheel) {
        let mut by = -f64::from(wheel.points);
        self.glide -= f64::from(wheel.lines) * LINE;
        let left = GLIDE.0.powf(f64::from(ui.step()) / GLIDE.1);
        let part = if self.glide.abs() < 1.0 {
            self.glide
        } else {
            self.glide * (1.0 - left)
        };
        self.glide -= part;
        by += part;
        if by != 0.0 {
            self.scroll_by(by);
        }
        if self.glide != 0.0 {
            ui.backend.wake();
        }
    }

    fn drag_bar(&mut self, track: Rect, at: Point) {
        if let Some(held) = self.held {
            let (_, travel) = self.handle(track);
            let along = (at.y - held - bar_in(track).top) / travel.max(1.0);
            self.scroll_to(self.length() * f64::from(along.clamp(0.0, 1.0)));
            self.offset = self.anchored();
        }
    }

    /// Where the scroll bar's handle is, and how far it can go.
    fn handle(&self, track: Rect) -> (Rect, f32) {
        let (track, length) = (bar_in(track), self.length());
        let room = track.height();
        let share = f64::from(room) / (length + f64::from(room));
        let size = (room * share as f32).clamp(28.0_f32.min(room), room);
        let travel = room - size;
        let top = track.top + travel * (self.offset / length.max(1.0)) as f32;
        let handle = Rect::sized(Point::new(track.left, top), track.width(), size);
        (handle, travel)
    }

    /// Paints the scroll bar, where there is something to scroll, and says how far that goes, for the rules of the window to know
    /// whether the focus can reach its end.
    fn paint_bar<I: Clone + PartialEq + Hash>(&self, ui: &mut Ui<'_, I>, track: Rect) {
        let Some((look, _)) = self.look.filter(|_| self.has_bar()) else {
            return;
        };
        // A stop is revealed with some space around it, which may show the end as well.
        let least = self.on_screen(self.height) - self.space() - 1.0;
        ui.show_end(self.name, least);
        let is_hot = self.held.is_some() || ui.hovers(self.name, track);
        let color = if is_hot { look.bar.1 } else { look.bar.0 };
        ui.backend.fill(self.handle(track).0, 4.0, color);
    }
}

/// What the rows of a list of controls are laid out and painted by.
pub trait Painter<I> {
    /// What a row is laid out as.
    type Laid;
    /// Lays a row out, and returns it with its height.
    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Self::Laid>, f32);
    /// Paints it.
    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, rect: Rect, laid: &Self::Laid);
    /// The space above and below a row that isn't its own, before it's scaled by [`Look::scale`].
    fn around(&self, _: usize) -> (f32, f32) {
        (0.0, 0.0)
    }
    /// How many rows stand open, with more in them than they show by themselves. A list that follows its end waits while a
    /// person reads one that they opened.
    fn opened(&self) -> usize {
        0
    }
    /// How far the rows are set in at each side.
    fn inset(&self) -> f32 {
        0.0
    }
    /// Whether a row goes to the edge of the list where no scroll bar shows, over the room that is kept for one. It is laid out
    /// beside that all the same, so that nothing in it moves as the bar comes.
    fn is_whole(&self) -> bool {
        false
    }
}

impl<K: Clone + PartialEq + Hash, T> List<K, Option<Rc<T>>> {
    /// Takes over the controls there are, where they may be others.
    fn follow_many<C>(
        &mut self,
        look: &Look,
        many: &dyn Many<K, C>,
        painter: &dyn Painter<K, Laid = T>,
    ) {
        if self.version != Some(many.version()) {
            self.version = Some(many.version());
            let around = |index| painter.around(index);
            self.sync(
                many.count(),
                |index| many.id(index),
                look.scale * 30.0,
                around,
            );
        }
    }

    /// How high a view of these controls has to be, up to `most`: all of them where they fit in that. No more are laid
    /// out for it than show.
    pub fn fit<C>(
        &mut self,
        ui: &mut Ui<'_, K>,
        most: f32,
        look: &Look,
        many: &dyn Many<K, C>,
        painter: &dyn Painter<K, Laid = T>,
    ) -> f32 {
        self.follow_many(look, many, painter);
        self.fit_rows(ui, most, look, &mut lay_by(many, painter))
    }

    /// Shows a list whose every row is a control: scrolls, follows the focus, takes clicks, and tells
    /// accessibility tools, out of view or not. `painter` gives the rows their look.
    pub fn show<C>(
        &mut self,
        ui: &mut Ui<'_, K>,
        rect: Rect,
        look: &Look,
        many: &dyn Many<K, C>,
        painter: &dyn Painter<K, Laid = T>,
    ) {
        (self.tended.is_on, self.tended.now) = (true, ui.time());
        self.tended.pressing = ui.pressing();
        let strokes = self.hear_press(ui, rect, true);
        // What they do in this frame, they do to what they saw.
        let does_nothing = |it: &Stroke| match it {
            Stroke::Wheel(wheel) => *wheel == Wheel::default(),
            Stroke::Moved { .. } | Stroke::Up | Stroke::Zoom { .. } | Stroke::Across(_) => true,
            Stroke::Down { .. } | Stroke::Turn(_) => false,
        };
        let acts = strokes.is_some_and(|it| !it.iter().all(does_nothing));
        self.tend(painter.opened(), acts);
        self.follow_many(look, many, painter);
        let mut controls = Controls {
            list: self,
            many,
            painter,
            width: look.width,
        };
        show_rows(&mut controls, ui, rect, look);
        if let Some(time) = self.goes_on_in() {
            ui.backend.wake_after(time);
        }
    }
}

/// The rows of a list whose every row is a control.
struct Controls<'a, K, C, T> {
    list: &'a mut List<K, Option<Rc<T>>>,
    many: &'a dyn Many<K, C>,
    painter: &'a dyn Painter<K, Laid = T>,
    width: f32,
}

impl<K: Clone + PartialEq + Hash, C, T> Rows<K> for Controls<'_, K, C, T> {
    type Key = K;
    type Laid = Option<Rc<T>>;

    fn parts(&mut self) -> Laying<'_, K, Option<Rc<T>>, impl LayRow<K, Option<Rc<T>>>> {
        (self.list, lay_by(self.many, self.painter))
    }

    fn wanted(&mut self, ui: &mut Ui<'_, K>) -> Option<Wanted<Target<Option<Rc<T>>>>> {
        let node = ui.wanted(self.list.name)?;
        let mut rows = self.list.rows.iter();
        let row = rows.position(|row| node_id(&row.key) == node)?;
        Some(Wanted::Asked(Target::Row(row)))
    }

    fn find(&mut self, id: &K) -> Option<Target<Option<Rc<T>>>> {
        self.many.index(id).map(Target::Row)
    }

    fn focused(&self, ui: &Ui<'_, K>) -> Option<K> {
        ui.focus().cloned()
    }

    /// What lies behind a row may go on under the scroll bar, to the edge of the list. Its place ends before that.
    fn area(&self, _: Rect, whole: Rect, _: bool) -> Rect {
        whole
    }

    fn paint(&mut self, ui: &mut Ui<'_, K>, area: Rect) {
        let inset = self.painter.inset();
        let is_whole = self.painter.is_whole() && !self.list.has_bar();
        let width = if is_whole { area.width() } else { self.width };
        let place = |index: usize| {
            let at = Point::new(area.left + inset, self.list.top(index));
            Rect::sized(at, width - 2.0 * inset, self.list.rows[index].height)
        };
        // The one with the keyboard is painted over the others, since its ring reaches out of its place.
        let mut marked = None;
        for index in self.list.shown() {
            let row = &self.list.rows[index];
            ui.place(&row.key, place(index));
            let Some(laid) = &row.laid else {
                continue;
            };
            if ui.is_marked(&row.key) {
                marked = Some((index, laid));
            } else {
                self.painter.paint(ui, index, place(index), laid);
            }
        }
        if let Some((index, laid)) = marked {
            self.painter.paint(ui, index, place(index), laid);
        }
    }

    fn describe(&mut self, tool: Listener<'_, '_, K>) {
        let inset = self.painter.inset();
        self.list.describe_controls(tool, self.many, inset);
    }
}

/// Lays out the control that a row's key names.
fn lay_by<'a, K, C, T>(
    many: &'a dyn Many<K, C>,
    painter: &'a dyn Painter<K, Laid = T>,
) -> impl LayRow<K, Option<Rc<T>>> + 'a {
    move |backend: &mut dyn Backend, key: &K, laid: &mut Option<Rc<T>>| {
        let Some(index) = many.index(key) else {
            return 0.0;
        };
        let (own, height) = painter.lay(backend, index);
        *laid = Some(own);
        height
    }
}

/// Divides the place of any list into the view and the strip of the scroll bar beside it, which is kept free where none shows.
pub fn divide(rect: Rect) -> (Rect, Rect) {
    let split = (rect.right - BAR).max(rect.left + 1.0);
    let view = Rect {
        right: split,
        ..rect
    };
    let strip = Rect {
        left: split,
        ..rect
    };
    (view, strip)
}

/// How wide the view is in a place this wide, beside the scroll bar: how wide what scrolls there is laid out.
pub fn width_inside(width: f32) -> f32 {
    divide(Rect::new(0.0, 0.0, width, 0.0)).0.width()
}

fn bar_in(track: Rect) -> Rect {
    track.inset(2.0, 4.0)
}
