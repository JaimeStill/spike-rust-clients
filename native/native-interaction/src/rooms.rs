//! How much room the lists of a frame had, and how much more there was in each.

use native_surface::{Point, Rect};

/// Where one frame's lists were shown, and what each had more than it showed.
///
/// It owns that, derives nothing, and is a part of the [frame as it was shown](crate::scene::Scene): each list says it of
/// itself.
#[derive(Default)]
pub struct Rooms {
    rooms: Vec<Room>,
    /// The lists that there was no room for.
    cramped: Vec<&'static str>,
    /// Where the wheel is a list's though something else stands there, such as a line beneath it.
    lent: Vec<(&'static str, Rect)>,
    /// The lists that have more than they show, each with how low a stop has to end for its reveal to show the list's end.
    ends: Vec<(&'static str, f32)>,
    /// The lists with something wider than they are, each with how much of it is out of view at the left and at the right.
    beside: Vec<(&'static str, (f64, f64))>,
}

/// Where a list was, and how much there is above and below what it showed.
#[derive(Debug)]
pub struct Room {
    /// The list's name.
    pub list: &'static str,
    /// Where it was.
    pub rect: Rect,
    /// How much there was over what it showed.
    pub above: f64,
    /// How much there was under it.
    pub below: f64,
    /// By how much the person moved it in this frame, down where that is more than 0: by scrolling it, or by going to what it
    /// has brought into view.
    pub by_hand: f64,
    /// Whether it jumped by any of that, as by a key that turns a page and by Tab. Nobody watched it come then, as they do under
    /// the wheel, a finger and the bar.
    pub jumped: bool,
}

/// How the person moved something in a frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ByHand {
    /// By how much, down where that is more than 0.
    pub by: f64,
    /// Whether it jumped by any of that.
    pub jumped: bool,
}

impl Rooms {
    /// Takes in where a list is shown, and how far it can be scrolled from there.
    pub fn add(&mut self, room: Room) {
        self.rooms.push(room);
    }

    /// Takes in that a list is shown where it has no room.
    pub fn cramp(&mut self, list: &'static str) {
        self.cramped.push(list);
    }

    /// Takes in that the wheel turns a list here too, where the list isn't.
    pub fn lend(&mut self, list: &'static str, rect: Rect) {
        self.lent.push((list, rect));
    }

    /// The lists that have the wheel here though they aren't here, in the order in which they come to it.
    pub fn lent_to(&self, at: Point) -> impl Iterator<Item = &'static str> {
        let lent = self.lent.iter();
        lent.filter(move |(_, rect)| rect.contains(at))
            .map(|it| it.0)
    }

    /// Takes in how much of what a list shows is out of view at its left and at its right.
    pub fn add_beside(&mut self, list: &'static str, beside: (f64, f64)) {
        self.beside.push((list, beside));
    }

    /// Whether what this list shows could be moved to the side, to see more at its right, or at its left.
    pub fn has_beside(&self, list: &str, is_right: bool) -> bool {
        let left = |(at_left, at_right): (f64, f64)| if is_right { at_right } else { at_left };
        let mut beside = self.beside.iter();
        beside.any(|(own, it)| *own == list && left(*it) >= 1.0)
    }

    /// Takes in that a list has more than it shows, and how low a stop has to end for its reveal to show the list's end.
    pub fn add_end(&mut self, list: &'static str, least: f32) {
        self.ends.push((list, least));
    }

    /// The lists that were shown, with room or without.
    #[cfg(feature = "contract")]
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        let shown = self.rooms.iter().map(|it| it.list);
        shown.chain(self.cramped.iter().copied())
    }

    /// Whether there was no room for one of these.
    pub fn is_cramped(&self, lists: &[&'static str]) -> bool {
        lists.iter().any(|list| self.cramped.contains(list))
    }

    /// How high the lowest of these is that were shown.
    pub fn lowest(&self, lists: &[&'static str]) -> Option<f32> {
        let own = self.rooms.iter().filter(|it| lists.contains(&it.list));
        own.map(|it| it.rect.height()).reduce(f32::min)
    }

    /// Whether a place is in this list, or lent to it, as far as is known: one that wasn't shown may be anywhere.
    pub fn may_hold(&self, list: &str, at: Option<Point>) -> bool {
        let room = self.rooms.iter().find(|it| it.list == list);
        let is_there =
            |it: &Room, at| it.rect.contains(at) || self.lent_to(at).any(|it| it == list);
        room.is_none_or(|it| at.is_some_and(|at| is_there(it, at)))
    }

    /// How the person moved what scrolls with these lists in this frame.
    pub(crate) fn by_hand(&self, lists: &[&'static str]) -> ByHand {
        let own = || self.rooms.iter().filter(|it| lists.contains(&it.list));
        ByHand {
            by: own().map(|it| it.by_hand).sum(),
            jumped: own().any(|it| it.jumped),
        }
    }

    /// Whether this list could be scrolled down, or up.
    pub fn has_more(&self, list: &str, is_down: bool) -> bool {
        let left = |it: &Room| if is_down { it.below } else { it.above };
        let mut rooms = self.rooms.iter();
        rooms.any(|it| it.list == list && left(it) >= 1.0)
    }

    /// The lists that have more than they show, each with how low a stop has to end for its reveal to show the list's end.
    pub fn ends(&self) -> &[(&'static str, f32)] {
        &self.ends
    }
}
