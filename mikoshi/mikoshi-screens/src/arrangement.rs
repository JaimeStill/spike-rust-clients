//! Which part of the window stands where, in each layout that a person can choose: one table, and all there is of a layout. A
//! new one is a new row here. The parts, their order for Tab and for a screen reader, and what is in them are the state's, and
//! the same in every layout.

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
static ONE: Arrangement = Arrangement {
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
            (Layout::One, true) => &ONE,
            (Layout::One, false) => &NARROW,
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

    /// Divides `room`, which is beneath the header, by the rows. `own` says how wide a part is beside others, and how high in a row
    /// of its own, or that it isn't there. The view has no size of its own and takes what the others leave.
    pub fn divide(&self, room: Rect, own: impl Fn(Part) -> Option<f32>) -> Vec<(Part, Rect)> {
        let has_view = |row: &&&[Part]| row.contains(&Part::View);
        let mut rest = room;
        let mut places = Vec::new();
        let rows = || self.rows.iter().filter(|row| **row != [Part::Header]);
        for row in rows().rev().take_while(|row| !has_view(row)) {
            for part in *row {
                if let Some(high) = own(*part) {
                    let place = Rect {
                        top: rest.bottom - high,
                        ..rest
                    };
                    rest.bottom = place.top;
                    places.push((*part, place));
                }
            }
        }
        for row in rows().filter(has_view) {
            for part in row.iter().take_while(|it| **it != Part::View) {
                if let Some(wide) = own(*part) {
                    let place = Rect {
                        right: rest.left + wide,
                        ..rest
                    };
                    rest.left = place.right;
                    places.push((*part, place));
                }
            }
            for part in row.iter().rev().take_while(|it| **it != Part::View) {
                if let Some(wide) = own(*part) {
                    let place = Rect {
                        left: rest.right - wide,
                        ..rest
                    };
                    rest.right = place.left;
                    places.push((*part, place));
                }
            }
        }
        places.push((Part::View, rest));
        places
    }

    fn at(&self, part: Part) -> Option<(usize, usize)> {
        let mut rows = self.rows.iter().enumerate();
        rows.find_map(|(row, parts)| Some((row, parts.iter().position(|it| *it == part)?)))
    }
}
