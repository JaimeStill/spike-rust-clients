//! The regions that scroll: which of them a turn of the wheel, a press, or a key is for, and which a person can't see.

use crate::places::Drawn;
use crate::{Page, Point, Rect};
use native_controls::{Key, Kind, Modifiers, Place, Press, route};
use std::hash::Hash;

/// What a window's lists are to each other as they scroll, each by its name.
///
/// It owns which lists a turn of the wheel or a press is for, and how far the frame's keys turn each. How far a list is
/// scrolled is [its own](crate::List). It derives from the [`Page`] which lists are covered, and which show a region whose
/// end no stop reaches, so that it is one. It keeps what each list said of its room as it was shown last.
#[derive(Default)]
pub(crate) struct Scroll {
    /// The lists that a press or a turn of the wheel at the pointer is for, from the innermost out, or `None` where
    /// nothing is drawn.
    reached: Option<Vec<&'static str>>,
    /// How far each list could still be scrolled in the last frame, and in this one.
    room: (Vec<Room>, Vec<Room>),
    /// The lists that are covered.
    covered: Vec<&'static str>,
    /// The lists that the last frame had no room for.
    cramped: Vec<&'static str>,
    /// How far the keys turn lists in this frame, in order.
    turns: Vec<(&'static str, Turn)>,
    /// The frame's lists that have more than they show, each with how low a stop has to end for its reveal to show the
    /// list's end.
    ends: Vec<(&'static str, f32)>,
    /// The lists that show a region whose end Tab couldn't reach in the last frame, and which is a stop for that.
    unreached: Vec<&'static str>,
}

/// Where a list was, and how much there is above and below what it showed.
#[derive(Debug)]
pub(crate) struct Room {
    pub list: &'static str,
    pub rect: Rect,
    pub above: f64,
    pub below: f64,
}

/// How a key moves what scrolls, as a browser's does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Turn {
    /// By lines, up where it is less than 0.
    Lines(f64),
    /// By nearly a view.
    Pages(f64),
    /// To the start.
    Start,
    /// To the end.
    End,
}

impl Room {
    fn has(&self, is_down: bool) -> bool {
        let left = if is_down { self.below } else { self.above };
        left >= 1.0
    }
}

impl Scroll {
    /// Forgets what the keys of the last frame did.
    pub fn start_frame(&mut self) {
        self.turns.clear();
    }

    /// Takes in that a press, or a turn of the wheel, is for these lists, from the innermost out, or for whatever is there
    /// where nothing is drawn: for those of them that it is over, as each was shown last. One that wasn't yet is kept.
    pub fn aim(&mut self, lists: Option<Vec<&'static str>>, at: Option<Point>) {
        self.reached = lists.map(|mut lists| {
            lists.retain(|list| {
                let room = self.room.1.iter().find(|it| it.list == *list);
                room.is_none_or(|it| at.is_some_and(|at| it.rect.contains(at)))
            });
            lists
        });
    }

    /// Has that be for this list at most.
    pub fn keep_to(&mut self, list: &str) {
        let reached = self.reached.get_or_insert_default();
        reached.retain(|it| *it == list);
    }

    /// Takes in how a key turns a list.
    pub fn turn(&mut self, list: &'static str, turn: Turn) {
        self.turns.push((list, turn));
    }

    /// How the frame's keys turn a list, in order.
    pub fn turns(&self, list: &str) -> impl Iterator<Item = Turn> {
        let own = self.turns.iter().filter(move |(own, _)| *own == list);
        own.map(|(_, turn)| *turn)
    }

    /// Takes in that the lists of this page are shown anew, and what covers them.
    pub fn start_showing<I: Clone + PartialEq + Hash, C: Clone>(&mut self, page: &Page<'_, I, C>) {
        self.covered = page.covered_lists();
        self.cramped.clear();
        self.room.0 = std::mem::take(&mut self.room.1);
    }

    /// Whether a list is covered, and doesn't scroll.
    pub fn is_covered(&self, list: &str) -> bool {
        self.covered.contains(&list)
    }

    /// Whether the last frame had no room for one of these.
    pub fn is_cramped(&self, lists: &[&'static str]) -> bool {
        lists.iter().any(|list| self.cramped.contains(list))
    }

    /// Whether a press or a turn of the wheel is for a list, and not for what lies over it.
    pub fn reaches(&self, list: &str) -> bool {
        let reached = self.reached.as_ref();
        reached.is_none_or(|lists| lists.contains(&list))
    }

    /// Whether what scrolls down or up there moves this list. Where one list is in another, it's the innermost
    /// that has room that way, as in a browser, so that one turn of the wheel never moves two.
    pub fn moves(&self, list: &str, is_down: bool) -> bool {
        let Some(lists) = &self.reached else {
            return true;
        };
        let rooms = &self.room.0;
        let has_room = |name: &&&str| rooms.iter().any(|it| it.list == **name && it.has(is_down));
        lists.iter().find(has_room).or(lists.first()) == Some(&list)
    }

    /// Takes in that a list is shown where it has no room.
    pub fn cramp(&mut self, list: &'static str) {
        self.cramped.push(list);
    }

    /// Takes in where a list is shown, and how far it can be scrolled from there.
    pub fn show(&mut self, room: Room) {
        self.room.1.push(room);
    }

    /// Takes in that a list has more than it shows, and how low a stop has to end for its reveal to show the list's end.
    pub fn show_end(&mut self, list: &'static str, least: f32) {
        self.ends.push((list, least));
    }

    /// Finds the regions whose end no stop reaches, on the page as the program declares it, where all that was drawn is. Says whether
    /// they are others than before.
    pub fn end_showing<'p, 'd, I: Clone + PartialEq + Hash + 'p + 'd, C: Clone + 'p>(
        &mut self,
        page: impl FnOnce() -> Page<'p, I, C>,
        drawn: impl Iterator<Item = &'d Drawn<I>> + Clone,
    ) -> bool {
        let ends = std::mem::take(&mut self.ends);
        let unreached = if ends.is_empty() {
            Vec::new()
        } else {
            let drawn = drawn.map(|it| (&it.id, it.rect.bottom));
            page().unreached(&ends, drawn)
        };
        let is_other = unreached != self.unreached;
        self.unreached = unreached;
        is_other
    }

    /// The lists that show a region whose end no stop reaches: it is a stop itself, for the arrows.
    pub fn unreached(&self) -> &[&'static str] {
        &self.unreached
    }

    /// Those that have more than they show, until all is shown.
    #[cfg(feature = "contract")]
    pub fn scrolled(&self) -> impl Iterator<Item = &'static str> {
        self.ends.iter().map(|(list, _)| *list)
    }
}

/// How a press that nothing hears turns the innermost scrolling region around the control with the focus, as in a
/// browser: the arrows by lines, the page keys and Space by pages, Home and End all the way.
pub(crate) fn turn_of<I, C>(
    page: &Page<'_, I, C>,
    id: &I,
    press: &Press,
) -> Option<(&'static str, Turn)>
where
    I: Clone + PartialEq + Hash,
    C: Clone,
{
    let plain = Modifiers {
        shift: false,
        ..press.modifiers
    };
    let has_shift = press.modifiers.shift;
    if press.composed || plain != Modifiers::NONE || has_shift && press.key != Key::Space {
        return None;
    }
    let turn = match press.key {
        Key::Up => Turn::Lines(-1.0),
        Key::Down => Turn::Lines(1.0),
        Key::PageUp => Turn::Pages(-1.0),
        Key::PageDown => Turn::Pages(1.0),
        Key::Space if has_shift => Turn::Pages(-1.0),
        Key::Space => Turn::Pages(1.0),
        Key::Home => Turn::Start,
        Key::End => Turn::End,
        _ => return None,
    };
    let control = page.find(id)?;
    // A field's keys are its own, and Space is a choice's, which it leaves as it is.
    let is_choice = matches!(control.kind, Kind::Choice { .. });
    if control.kind.takes_text() || is_choice && press.key == Key::Space {
        return None;
    }
    let place = Place {
        kind: control.kind,
        leave: None,
        hears_shortcuts: false,
    };
    let first = Press {
        repeated: false,
        ..*press
    };
    if route(&first, &place, &[]).is_some() {
        // Its own, which a control that can't be used, or a key held down, doesn't send.
        return None;
    }
    Some((page.scroller_of(id)?, turn))
}
