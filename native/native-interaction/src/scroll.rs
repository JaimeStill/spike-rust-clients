//! Which of the lists a turn of the wheel, a press, or a key is for.

use super::rooms::Rooms;
use crate::Used;
use native_interface::{Entry, Key, Kind, Modifiers, Press};
use native_surface::{Event, Input, Point, Rect, Wheel};
use std::hash::Hash;

/// What a window's lists are to each other as they scroll, each by its name.
///
/// It owns which lists a turn of the wheel or a press is for, and how far the frame's keys turn each. How far a list is
/// scrolled is its own. It derives which of them is meant from the [room](Rooms) that the last frame had for
/// each. It keeps which lists the page says are covered, for the frame that is shown.
#[derive(Default)]
pub struct Scroll {
    /// The lists that a press or a turn of the wheel at the pointer is for, from the innermost out, or `None` where
    /// nothing is drawn.
    reached: Option<Vec<&'static str>>,
    /// The lists that are covered.
    covered: Vec<&'static str>,
    /// How far the keys turn lists in this frame, in order.
    turns: Vec<(&'static str, Turn)>,
}

/// How a key moves what scrolls, as a browser's does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// By lines, up where it is less than 0.
    Lines(f64),
    /// By nearly a view.
    Pages(f64),
    /// To the start.
    Start,
    /// To the end.
    End,
    /// To the side, by lines, to the left where it is less than 0.
    Across(f64),
}

/// What a person does to one list in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    /// The wheel turned by this much, which is nothing where it is for another.
    Wheel(Wheel),
    /// The same to the side, where this is the innermost list that can go there.
    Across(Wheel),
    /// A key turns it.
    Turn(Turn),
    /// What is in it is to show so many times as large, and what is there to stay there. Each list under the pointer is told
    /// so, and the one that can does it.
    Zoom {
        /// How many times.
        by: f32,
        /// Where.
        at: Point,
    },
    /// The button, or a finger, went down on it. A finger that drags something in it doesn't scroll as well.
    Down {
        /// Where that is.
        at: Point,
        /// Whether it scrolls by being drawn over the view.
        scrolls: bool,
    },
    /// The pointer, or the finger, went there, wherever that is.
    Moved {
        /// Where that is.
        at: Point,
        /// Whether a finger there scrolls it down, and up: another list may have room that way before it.
        may: (bool, bool),
    },
    /// The button, or the finger, is up.
    Up,
}

impl Scroll {
    /// Forgets what the keys of the last frame did.
    pub fn start_frame(&mut self) {
        self.turns.clear();
    }

    /// Takes in that a press, or a turn of the wheel, is for these lists, from the innermost out, or for whatever is there
    /// where nothing is drawn: for those of them that it is over, as each was shown last. One that wasn't yet is kept.
    pub fn aim(&mut self, lists: Option<Vec<&'static str>>, at: Option<Point>, last: &Rooms) {
        self.reached = lists.map(|mut lists| {
            lists.retain(|list| last.may_hold(list, at));
            lists
        });
    }

    /// Takes in that a turn of the wheel is for this list, too, once those that it is over have no more room.
    pub fn lend(&mut self, list: &'static str) {
        if let Some(reached) = &mut self.reached {
            reached.push(list);
        }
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

    /// What a person did to a list in this frame, in order, the wheel first: `rect` is where it stands and `shown` what
    /// shows of that. `is_dragged` says whether a drag of something else goes on. Nothing where the list is covered.
    pub fn strokes(
        &self,
        list: &str,
        (rect, shown): (Rect, Rect),
        input: &Input,
        (pointer, is_dragged): (Option<Point>, bool),
        last: &Rooms,
    ) -> Option<Vec<Stroke>> {
        if self.is_covered(list) {
            return None;
        }
        let reaches = self.reaches(list);
        let may = (self.moves(list, true, last), self.moves(list, false, last));
        // Less than 0 is down, as systems have it.
        let part = |by: f32| {
            let is_its_own = if by < 0.0 { may.0 } else { may.1 };
            if is_its_own { by } else { 0.0 }
        };
        let is_here = |at| shown.contains(at) || last.lent_to(at).any(|it| it == list);
        let is_over = reaches && pointer.is_some_and(is_here);
        let wheel = if is_over {
            input.wheel
        } else {
            Wheel::default()
        };
        let mut strokes = vec![Stroke::Wheel(Wheel {
            lines: part(wheel.lines),
            points: part(wheel.points),
        })];
        if is_over && input.across != Wheel::default() {
            let part = |by: f32| {
                let is_its_own = self.moves_across(list, by < 0.0, last);
                if is_its_own { by } else { 0.0 }
            };
            strokes.push(Stroke::Across(Wheel {
                lines: part(input.across.lines),
                points: part(input.across.points),
            }));
        }
        strokes.extend(self.turns(list).map(Stroke::Turn));
        strokes.extend(input.events.iter().filter_map(|event| match *event {
            Event::Down { at, touch, .. } => {
                let scrolls = touch && !is_dragged;
                (reaches && rect.contains(at)).then_some(Stroke::Down { at, scrolls })
            }
            Event::Moved(at) => Some(Stroke::Moved { at, may }),
            Event::Zoom { by, at } => is_over.then_some(Stroke::Zoom { by, at }),
            Event::Up(_) | Event::Left | Event::Lost => Some(Stroke::Up),
            _ => None,
        }));
        if !input.held {
            // It may have ended where we weren't told.
            strokes.push(Stroke::Up);
        }
        Some(strokes)
    }

    /// How the frame's keys turn a list, in order.
    fn turns(&self, list: &str) -> impl Iterator<Item = Turn> {
        let own = self.turns.iter().filter(move |(own, _)| *own == list);
        own.map(|(_, turn)| *turn)
    }

    /// Takes in which lists are covered on this page.
    pub fn follow<I: Clone + PartialEq + Hash, C: Clone>(&mut self, page: &Used<'_, I, C>) {
        let covered = page.entries().filter(|(_, cover)| cover.is_some());
        let lists = covered.filter_map(|(entry, _)| match entry {
            Entry::List(list, _) | Entry::Scrolls(list) => Some(list),
            _ => None,
        });
        self.covered = lists.collect();
    }

    /// Whether a list is covered, and doesn't scroll.
    pub fn is_covered(&self, list: &str) -> bool {
        self.covered.contains(&list)
    }

    /// Whether a press or a turn of the wheel is for a list, and not for what lies over it.
    fn reaches(&self, list: &str) -> bool {
        let reached = self.reached.as_ref();
        reached.is_none_or(|lists| lists.contains(&list))
    }

    /// Whether what scrolls down or up there moves this list. Where one list is in another, it's the innermost
    /// that has room that way, as in a browser, so that one turn of the wheel never moves two.
    fn moves(&self, list: &str, is_down: bool, last: &Rooms) -> bool {
        let Some(lists) = &self.reached else {
            return true;
        };
        let has_room = |name: &&&str| last.has_more(name, is_down);
        lists.iter().find(has_room).or(lists.first()) == Some(&list)
    }

    /// The same to the side, where a list that has no room moves nothing.
    fn moves_across(&self, list: &str, is_right: bool, last: &Rooms) -> bool {
        let has_room = |name: &&str| last.has_beside(name, is_right);
        match &self.reached {
            Some(lists) => lists.iter().copied().find(has_room) == Some(list),
            None => has_room(&list),
        }
    }
}

/// How a press that nothing hears turns the innermost scrolling region around the control with the focus, as in a
/// browser: the arrows by lines, to the side too, the page keys and Space by pages, Home and End all the way.
pub fn turn_of<I, C>(page: &Used<'_, I, C>, id: &I, press: &Press) -> Option<(&'static str, Turn)>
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
        Key::Left => Turn::Across(-1.0),
        Key::Right => Turn::Across(1.0),
        _ => return None,
    };
    let control = page.find(id)?;
    // A field's keys are its own, and Space is a choice's and a slider's, which it leaves as they are.
    let has_space = matches!(control.kind, Kind::Choice { .. } | Kind::Slider(_));
    if control.kind.takes_text() || has_space && press.key == Key::Space {
        return None;
    }
    if control.kind.acts_on(press) {
        // Its own, which a control that can't be used, or a key held down, doesn't send.
        return None;
    }
    Some((page.scroller_of(id)?, turn))
}
