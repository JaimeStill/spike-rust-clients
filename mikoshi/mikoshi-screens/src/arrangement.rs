//! Which part of the window stands where, in each layout that a person can choose: one table, and all there is of a layout. A
//! new one is a new row here. The window is divided by it, and moving from part to part goes by it. The parts, their order for
//! Tab and for a screen reader, how large each is, and what is in them are the same in every layout.

use mikoshi_state::focus::Part;
use mikoshi_state::settings::Layout;
use native_components::layout::Breadth;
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

/// Where each part stands in one layout at one breadth: rows from the top down, each of its parts from the left. What lies over
/// all of them, a dialog, the notices or a drawer, is in none.
#[derive(Debug, PartialEq, Eq)]
pub struct Arrangement {
    rows: &'static [&'static [Part]],
}

/// What a narrow window has where the layout has no ways to the areas.
static NARROW: Arrangement = Arrangement {
    rows: &[&[Part::Header], &[Part::View]],
};
static STANDARD: Arrangement = Arrangement {
    rows: &[&[Part::Header], &[Part::Pane, Part::View]],
};
static AREAS_NARROW: Arrangement = Arrangement {
    rows: &[&[Part::Header], &[Part::View], &[Part::Areas]],
};
static AREAS: Arrangement = Arrangement {
    rows: &[&[Part::Header], &[Part::Areas, Part::Pane, Part::View]],
};

impl Arrangement {
    /// That of a layout in a window this broad.
    pub fn of(layout: Layout, breadth: Breadth) -> &'static Self {
        match (layout, breadth == Breadth::Wide) {
            (Layout::Standard, true) => &STANDARD,
            (Layout::Standard, false) => &NARROW,
            (Layout::Places, true) => &AREAS,
            (Layout::Places, false) => &AREAS_NARROW,
        }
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
        let is_open = |part: &&Part| open(**part);
        let of_row = |row: &&'static [Part]| {
            let mut all = row.iter().filter(is_open);
            let main = all.clone().find(|it| **it == Part::View);
            main.or_else(|| all.next()).copied()
        };
        let own = self.rows[row];
        match way {
            Way::Left => own[..column].iter().rev().find(is_open).copied(),
            Way::Right => own[column + 1..].iter().find(is_open).copied(),
            Way::Up => self.rows[..row].iter().rev().find_map(&of_row),
            Way::Down => self.rows[row + 1..].iter().find_map(&of_row),
        }
    }

    /// Divides `room`, which is what the header leaves, among the parts that are there. `own` says how much a part takes, a width
    /// beside the view and a height under it, or `None` of one that isn't there. The view takes what the others leave.
    pub fn divide(&self, room: Rect, own: impl Fn(Part) -> Option<f32>) -> Vec<(Part, Rect)> {
        let (row, column) = self.at(Part::View).unwrap_or_default();
        let sized = |part: &Part| own(*part).map(|size| (*part, size));
        let mut rest = room;
        let mut places = Vec::new();
        for (part, high) in self.rows[row + 1..]
            .iter()
            .rev()
            .copied()
            .flatten()
            .filter_map(sized)
        {
            let top = rest.bottom - high;
            places.push((part, Rect { top, ..rest }));
            rest.bottom = top;
        }
        for (part, wide) in self.rows[row][..column].iter().filter_map(sized) {
            let right = rest.left + wide;
            places.push((part, Rect { right, ..rest }));
            rest.left = right;
        }
        places.push((Part::View, rest));
        places
    }

    fn at(&self, part: Part) -> Option<(usize, usize)> {
        let mut rows = self.rows.iter().enumerate();
        rows.find_map(|(row, parts)| Some((row, parts.iter().position(|it| *it == part)?)))
    }
}
