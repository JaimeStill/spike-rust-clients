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
    /// Where the first two were as the last of what they did was told, or as they became the first two.
    from: Option<Pair>,
    /// What was done by two of which one isn't down any more, or isn't one of the first.
    done: Vec<Pinch>,
}

/// What two fingers did, in this order: what was between them grew where it was, and then went along with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    /// How many times as far apart they are.
    pub by: f32,
    /// The middle between them, before they moved.
    pub at: Point,
    /// How far that went, to the right and down.
    pub moved: (f32, f32),
}

/// The middle between two fingers, and how far apart they are.
type Pair = (Point, f32);

/// Fingers that are nearer than this count as this far apart. A hand trembles by as much as that is of it.
const NEAR: f32 = 24.0;

impl Fingers {
    /// Whether what the fingers do is that of two, and no pointer's.
    pub fn are_two(&self) -> bool {
        self.are_two
    }

    /// Takes in that a finger came down. Says whether it is the second, with which the press of the first is over.
    pub fn down(&mut self, id: u64, at: Point) -> bool {
        self.end();
        self.down.retain(|it| it.0 != id);
        self.down.push((id, at));
        self.from = self.pair();
        let were_two = self.are_two;
        self.are_two |= self.down.len() > 1;
        self.are_two && !were_two
    }

    /// Takes in where a finger went.
    pub fn go(&mut self, id: u64, at: Point) {
        if let Some(own) = self.down.iter_mut().find(|it| it.0 == id) {
            own.1 = at;
        }
    }

    /// Takes in that a finger went up, or that the system took it for itself. Says whether it was the last of two or more.
    pub fn up(&mut self, id: u64) -> bool {
        self.end();
        self.down.retain(|it| it.0 != id);
        self.from = self.pair();
        self.down.is_empty() && std::mem::take(&mut self.are_two)
    }

    /// What two of them did since this was asked last: once for a frame, in which each of them may have moved, so that neither
    /// leads the other. The first two that are down count.
    pub fn take(&mut self) -> Vec<Pinch> {
        self.end();
        self.from = self.pair();
        std::mem::take(&mut self.done)
    }

    /// Notes what the first two did until now.
    fn end(&mut self) {
        let Some(((at, was), (to, is))) = self.from.zip(self.pair()) else {
            return;
        };
        let moved = (to.x - at.x, to.y - at.y);
        let by = is / was;
        if moved != (0.0, 0.0) || by != 1.0 {
            self.done.push(Pinch { by, at, moved });
        }
    }

    fn pair(&self) -> Option<Pair> {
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
        fingers.go(7, at(100.0, 90.0));
        assert!(fingers.take().is_empty(), "one alone");
        assert!(!fingers.are_two());
        assert!(fingers.down(3, at(200.0, 90.0)));
        fingers.go(3, at(320.0, 90.0));
        fingers.go(7, at(120.0, 90.0));
        let (by, moved) = (2.0, (70.0, 0.0));
        let once = Pinch {
            by,
            at: at(150.0, 90.0),
            moved,
        };
        assert_eq!(fingers.take(), [once], "one step, though each moved");
        fingers.go(3, at(320.0, 90.0));
        assert!(fingers.take().is_empty(), "they lie still");
        // A third says nothing, and takes the place of one that goes up, with no leap. What that one did is told.
        assert!(!fingers.down(9, at(900.0, 900.0)));
        fingers.go(9, at(420.0, 90.0));
        assert!(fingers.take().is_empty());
        fingers.go(3, at(220.0, 90.0));
        assert!(!fingers.up(3));
        fingers.go(9, at(270.0, 90.0));
        let told = fingers.take();
        let told: Vec<_> = told.iter().map(|it| (it.by, it.moved.0)).collect();
        assert_eq!(told, [(0.5, -50.0), (0.5, -75.0)]);
        // One that is left of them is no pointer, until it is up as well.
        assert!(!fingers.up(7) && fingers.are_two());
        fingers.go(9, at(0.0, 0.0));
        assert!(fingers.take().is_empty());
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
            fingers.go(1, at(x, 0.0));
            size *= fingers.take().iter().map(|it| it.by).product::<f32>();
            assert!((0.49..=1.01).contains(&size), "{size}");
        }
        assert!((size - 1.0).abs() < 0.001, "{size}");
    }
}
