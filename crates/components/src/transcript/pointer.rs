//! The pointer in a conversation: what it selects, and the links it opens.

use super::{Transcript, View};
use crate::Theme;
use crate::transcript::rows::inset;
use native_markdown::{At, Command, Grain, Reference, Selection};
use native_toolkit::{Event, Point, Ui};
use std::hash::Hash;
use std::ops::Range;

/// How long after a press, and how near to it, another is one more of the same.
const AGAIN: (f64, f32) = (0.3, 6.0);

/// The pointer's button.
#[derive(Default)]
pub struct Pointer {
    at: Point,
    /// Whether it's down, on a press that began here.
    is_held: bool,
    /// Whether the end was in view when it went down.
    was_at_end: bool,
    /// The link it went down on.
    link: Option<usize>,
    /// When and where it last went down, and how often in a row.
    last: Option<(f64, Point)>,
    count: u32,
}

impl Pointer {
    pub fn is_held(&self) -> bool {
        self.is_held
    }

    /// Where it is, while it's held.
    pub fn held_at(&self) -> Option<Point> {
        self.is_held.then_some(self.at)
    }
}

impl<I: Clone + PartialEq + Hash> Transcript<I> {
    /// Takes what the pointer did, in order.
    pub(super) fn follow_pointer(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        view: View,
    ) -> Vec<Command> {
        let mut asked = Vec::new();
        for event in &ui.input.events {
            match *event {
                Event::Moved(at) => {
                    self.pointer.at = at;
                    if self.pointer.is_held {
                        self.extend(theme, view);
                    }
                }
                Event::Down { at, shift, touch } if view.rect.contains(at) && !touch => {
                    self.pointer.at = at;
                    self.press(ui, theme, view, shift);
                }
                Event::Up(at) if self.pointer.is_held => {
                    self.pointer.at = at;
                    self.extend(theme, view);
                    asked.extend(self.release(theme, view));
                }
                _ => {}
            }
        }
        // A press that ended where we weren't told.
        if self.pointer.is_held && !ui.input.held {
            asked.extend(self.release(theme, view));
        }
        asked
    }

    fn press(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View, shift: bool) {
        let (now, at) = (ui.input.time, self.pointer.at);
        let is_again = self.pointer.last.is_some_and(|(time, before)| {
            let away = (at.x - before.x).hypot(at.y - before.y);
            now - time <= AGAIN.0 && away <= AGAIN.1
        });
        let count = if is_again {
            self.pointer.count % 3 + 1
        } else {
            1
        };
        let link = self.link_at(theme, view, at);
        if let Some(link) = link {
            ui.go(self.name_of(&self.links[link]));
        }
        self.pointer = Pointer {
            at,
            is_held: true,
            was_at_end: self.list.is_at_end(),
            link,
            last: Some((now, at)),
            count,
        };
        self.list.hold();
        let grain = match count {
            1 => Grain::Letter,
            2 => Grain::Word,
            _ => Grain::Passage,
        };
        if shift && self.selection.is_some() {
            self.extend(theme, view);
        } else if let Some((near, under)) = self.hit(theme, view, at) {
            self.selection = Selection::new(&self.conversation, near, under, grain);
        }
    }

    fn extend(&mut self, theme: &Theme, view: View) {
        if let (Some(mut selection), Some((near, under))) =
            (self.selection, self.hit(theme, view, self.pointer.at))
        {
            selection.extend(&self.conversation, near, under);
            self.selection = Some(selection);
        }
    }

    /// Asks for a link that was clicked.
    fn release(&mut self, theme: &Theme, view: View) -> Option<Command> {
        self.pointer.is_held = false;
        let selection = self.selection;
        let range = selection.and_then(|it| it.range(&self.conversation));
        if range.is_some() {
            return None;
        }
        if self.pointer.was_at_end {
            self.list.follow();
        }
        let is_click = selection.is_none_or(|it| it.is_click());
        let link = self.pointer.link.filter(|_| is_click)?;
        let is_same = self.link_at(theme, view, self.pointer.at) == Some(link);
        is_same.then(|| Command::Open(self.links[link].target.clone()))
    }

    /// Scrolls while a selection is drawn past an edge, and takes it along with whatever moved.
    pub(super) fn drag(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        if !self.pointer.is_held {
            return;
        }
        let y = self.pointer.at.y;
        let over = (y - view.rect.bottom).max(0.0) + (y - view.rect.top).min(0.0);
        if over != 0.0 {
            let speed = (over * 12.0).clamp(-1800.0, 1800.0);
            // At least a point, which is what the view moves by.
            let by = (speed * ui.input.step).abs().max(1.0).copysign(over);
            self.list.scroll_by(f64::from(by));
            self.list.hold();
            ui.backend.wake();
        }
        self.extend(theme, view);
    }

    /// The gap between letters that is nearest to a point, and the start of the letter under it.
    fn hit(&self, theme: &Theme, view: View, point: Point) -> Option<(At, At)> {
        let (first, last) = self.conversation.ends()?;
        let rows = self.list.rows();
        let y = self.list.distance(point.y);
        let end = rows.last()?;
        if y > end.top + f64::from(end.height) {
            return Some((last, last));
        }
        if y < rows.first()?.top {
            return Some((first, first));
        }
        let top = self.list.distance(view.rect.top);
        let y = y.clamp(top, top + f64::from(view.rect.height()));
        let off = |row: usize| {
            let row = &rows[row];
            let below = y - row.top - f64::from(row.height);
            (row.top - y).max(below).max(0.0)
        };
        let nearest = self
            .list
            .shown()
            .filter(|row| !rows[*row].laid.texts.is_empty())
            .min_by(|a, b| off(*a).total_cmp(&off(*b)))?;
        let row = &rows[nearest];
        let (message, block) = row.key;
        let said = &self.conversation.messages()[message];
        let left = view.left + inset(theme, said.speaker);
        let point = Point::new(point.x - left, (y - row.top) as f32);
        let (text, hit) = row.laid.hit(&said.blocks()[block], point)?;
        let at = |offset| At {
            message,
            block,
            text,
            offset,
        };
        Some((at(hit.near), at(hit.under)))
    }

    pub(super) fn link_at(&self, theme: &Theme, view: View, point: Point) -> Option<usize> {
        if !view.rect.contains(point) {
            return None;
        }
        self.links_shown().find(|link| {
            let rects = self.rects_of(theme, view, &self.links[*link]);
            rects.iter().any(|rect| rect.contains(point))
        })
    }

    /// The links in the rows in view.
    pub(super) fn links_shown(&self) -> Range<usize> {
        let rows = &self.list.rows()[self.list.shown()];
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return 0..0;
        };
        let block = |link: &Reference| (link.at.message, link.at.block);
        let from = self.links.partition_point(|link| block(link) < first.key);
        let to = self.links.partition_point(|link| block(link) <= last.key);
        from..to
    }
}
