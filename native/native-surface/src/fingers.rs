//! What more than one finger on the glass means, for every backend that is told of each.

use crate::Point;

/// The fingers that are down, and whether two of them have been since the first came.
///
/// It owns that a second finger makes the touch one of two, until all are up: the press that the first began is over then,
/// and [no click](crate::Event::Lost). What the first does alone is a pointer's, as systems say it.
#[derive(Clone, Debug, Default)]
pub struct Fingers {
    down: Vec<(u64, Point)>,
    /// Whether another came.
    are_two: bool,
}

/// What two fingers did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    /// How many times as far apart they are.
    pub by: f32,
    /// The middle between them, now.
    pub at: Point,
    /// How far that went, to the right and down.
    pub moved: (f32, f32),
}

/// Fingers that are nearer than this count as this far apart. A hand trembles by as much as that is of it.
const NEAR: f32 = 24.0;

impl Fingers {
    /// Whether what the fingers do is that of two, and no pointer's.
    pub fn are_two(&self) -> bool {
        self.are_two
    }

    /// Takes in that a finger came down. Says whether it is the second, with which the press of the first is over.
    pub fn down(&mut self, id: u64, at: Point) -> bool {
        self.down.retain(|it| it.0 != id);
        self.down.push((id, at));
        let were_two = self.are_two;
        self.are_two |= self.down.len() > 1;
        self.are_two && !were_two
    }

    /// Takes in where a finger went. Says what the first two that are down did by it.
    pub fn go(&mut self, id: u64, at: Point) -> Option<Pinch> {
        let before = self.pair();
        self.down.iter_mut().find(|it| it.0 == id)?.1 = at;
        let ((from, was), (to, is)) = (before?, self.pair()?);
        let moved = (to.x - from.x, to.y - from.y);
        let by = is / was;
        (from != to || by != 1.0).then_some(Pinch { by, at: to, moved })
    }

    /// Takes in that a finger went up, or that the system took it for itself. Says whether it was the last of two or more.
    pub fn up(&mut self, id: u64) -> bool {
        self.down.retain(|it| it.0 != id);
        self.down.is_empty() && std::mem::take(&mut self.are_two)
    }

    /// The middle between the first two, and how far apart they are.
    fn pair(&self) -> Option<(Point, f32)> {
        let &[(_, one), (_, other), ..] = self.down.as_slice() else {
            return None;
        };
        let middle = Point::new(f32::midpoint(one.x, other.x), f32::midpoint(one.y, other.y));
        let apart = (one.x - other.x).hypot(one.y - other.y);
        Some((middle, apart.max(NEAR)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn two_fingers_say_how_far_they_part_and_where_their_middle_goes() {
        let mut fingers = Fingers::default();
        assert!(!fingers.down(7, at(100.0, 100.0)));
        assert_eq!(fingers.go(7, at(100.0, 90.0)), None, "one alone");
        assert!(!fingers.are_two());
        assert!(fingers.down(3, at(200.0, 90.0)));
        let parted = fingers.go(3, at(300.0, 90.0));
        let (by, moved) = (2.0, (50.0, 0.0));
        assert_eq!(
            parted,
            Some(Pinch {
                by,
                at: at(200.0, 90.0),
                moved
            })
        );
        assert_eq!(fingers.go(3, at(300.0, 90.0)), None, "it lies still");
        // A third says nothing, and takes the place of one that goes up, with no leap.
        assert!(!fingers.down(9, at(900.0, 900.0)));
        assert_eq!(fingers.go(9, at(500.0, 90.0)), None);
        assert!(!fingers.up(3));
        let pinch = fingers.go(9, at(300.0, 90.0)).unwrap();
        assert_eq!((pinch.by, pinch.moved), (0.5, (-100.0, 0.0)));
        // One that is left of them is no pointer, until it is up as well.
        assert!(!fingers.up(7) && fingers.are_two());
        assert_eq!(fingers.go(9, at(0.0, 0.0)), None);
        assert!(fingers.up(9) && !fingers.are_two());
        assert!(!fingers.down(1, at(0.0, 0.0)));
        assert!(!fingers.up(1), "it was alone");
    }

    #[test]
    fn fingers_that_meet_make_nothing_vanish_or_leap() {
        let mut fingers = Fingers::default();
        fingers.down(0, at(0.0, 0.0));
        fingers.down(1, at(48.0, 0.0));
        let mut size = 1.0;
        for x in [1.0, 0.0, -1.0, 0.0, 48.0] {
            size *= fingers.go(1, at(x, 0.0)).map_or(1.0, |it| it.by);
            assert!((0.49..=1.01).contains(&size), "{size}");
        }
        assert!((size - 1.0).abs() < 0.001, "{size}");
    }
}
