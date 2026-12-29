//! Which part of the window stands where, in each layout that a person can choose: one table, and all there is of a layout. A
//! new one is a new list here. The window is divided by it, and moving from part to part goes by it. The parts, their order for
//! Tab and for a screen reader, how large each is, and what is in them are the same in every layout.

use mikoshi_state::focus::Part;
use mikoshi_state::settings::Layout;
use native_surface::Rect;

/// A way that a person looks or moves on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Up.
    Up,
    /// Down.
    Down,
}

/// What a part takes of the window, which is what is left of the other way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// A width, beside the view.
    Width,
    /// A height, over it or under it.
    Height,
}

/// A part in its row, with the least width that it can be used at, in em.
pub type Placed = (Part, f32);

/// Where each part stands in one layout, in a window that has room for that: rows from the top down, each of its parts from the left.
/// What lies over all of them, a dialog, the notices or a drawer, is in none.
#[derive(Debug, PartialEq)]
pub struct Arrangement {
    rows: &'static [&'static [Placed]],
}

/// A row that one part has to itself fits in every window.
const HEADER: &[Placed] = &[(Part::Header, 0.0)];
const VIEW: &[Placed] = &[(Part::View, 0.0)];
const AREAS: &[Placed] = &[(Part::Areas, 0.0)];

/// Those of each layout, the widest first. The last one fits in every window.
static STANDARD: [Arrangement; 2] = [
    Arrangement::new(&[HEADER, &[(Part::Pane, 20.0), (Part::View, 28.0)]]),
    Arrangement::new(&[HEADER, VIEW]),
];
static PLACES: [Arrangement; 2] = [
    Arrangement::new(&[
        HEADER,
        &[(Part::Areas, 4.5), (Part::Pane, 20.0), (Part::View, 23.5)],
    ]),
    Arrangement::new(&[HEADER, VIEW, AREAS]),
];

impl Arrangement {
    /// One of these rows, from the top down.
    pub const fn new(rows: &'static [&'static [Placed]]) -> Self {
        Self { rows }
    }

    /// Every one that a layout has, the widest first.
    pub fn all(layout: Layout) -> &'static [Self] {
        match layout {
            Layout::Standard => &STANDARD,
            Layout::Places => &PLACES,
        }
    }

    /// That of a layout in a window this many em wide: the first of them in which each part has its least width.
    pub fn of(layout: Layout, wide: f32) -> &'static Self {
        let [all @ .., last] = Self::all(layout) else {
            unreachable!("each layout has one that fits in every window")
        };
        all.iter().find(|it| it.least() <= wide).unwrap_or(last)
    }

    /// How wide a window is at the least that has room for it, in em.
    pub fn least(&self) -> f32 {
        let rows = self.rows.iter();
        let wide = rows.map(|row| row.iter().map(|it| it.1).sum());
        wide.fold(0.0, f32::max)
    }

    /// Whether `part` has a place in it.
    pub fn has(&self, part: Part) -> bool {
        self.at(part).is_some()
    }

    /// Whether one of them stands to the left or the right of the other.
    pub fn are_beside(&self, one: Part, other: Part) -> bool {
        let row = |part| self.at(part).map(|it| it.0);
        row(one).is_some() && row(one) == row(other)
    }

    /// The part that lies next to `from` this way, of those that are `open`: in its own row to the left and the right, and over
    /// or under that in the nearest row with one. There it is the main view, where the row has that. `None` at the edge.
    pub fn next(&self, from: Part, way: Way, open: impl Fn(Part) -> bool) -> Option<Part> {
        let (row, column) = self.at(from)?;
        let is_open = |part: &Part| open(*part);
        let of_row = |row: &&'static [Placed]| {
            let mut all = row.iter().map(|it| it.0).filter(is_open);
            let main = all.clone().find(|it| *it == Part::View);
            main.or_else(|| all.next())
        };
        let own = self.rows[row];
        match way {
            Way::Left => own[..column].iter().rev().map(|it| it.0).find(is_open),
            Way::Right => own[column + 1..].iter().map(|it| it.0).find(is_open),
            Way::Up => self.rows[..row].iter().rev().find_map(&of_row),
            Way::Down => self.rows[row + 1..].iter().find_map(&of_row),
        }
    }

    /// Divides `room`, which is what the header leaves, among the parts that are there. `own` says how much a part takes of what it is
    /// asked for, or `None` of one that isn't there. The view takes what the others leave.
    pub fn divide(
        &self,
        room: Rect,
        own: impl Fn(Part, Takes) -> Option<f32>,
    ) -> Vec<(Part, Rect)> {
        let (row, column) = self.at(Part::View).unwrap_or_default();
        let own = &own;
        let sized = |takes| move |it: &Placed| own(it.0, takes).map(|size| (it.0, size));
        let mut rest = room;
        let mut places = Vec::new();
        let over = self.rows[..row].iter().copied().flatten();
        let over = over.filter(|it| it.0 != Part::Header);
        for (part, high) in over.filter_map(sized(Takes::Height)) {
            let bottom = rest.top + high;
            places.push((part, Rect { bottom, ..rest }));
            rest.top = bottom;
        }
        let under = self.rows[row + 1..].iter().rev().copied().flatten();
        for (part, high) in under.filter_map(sized(Takes::Height)) {
            let top = rest.bottom - high;
            places.push((part, Rect { top, ..rest }));
            rest.bottom = top;
        }
        let beside = self.rows[row];
        let left = beside[..column].iter();
        for (part, wide) in left.filter_map(sized(Takes::Width)) {
            let right = rest.left + wide;
            places.push((part, Rect { right, ..rest }));
            rest.left = right;
        }
        let right = beside[column + 1..].iter().rev();
        for (part, wide) in right.filter_map(sized(Takes::Width)) {
            let left = rest.right - wide;
            places.push((part, Rect { left, ..rest }));
            rest.right = left;
        }
        places.push((Part::View, rest));
        places
    }

    fn at(&self, part: Part) -> Option<(usize, usize)> {
        let mut rows = self.rows.iter().enumerate();
        rows.find_map(|(row, parts)| Some((row, parts.iter().position(|it| it.0 == part)?)))
    }
}
