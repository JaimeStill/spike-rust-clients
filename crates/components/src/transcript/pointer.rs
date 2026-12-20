//! The pointer in a conversation: what it selects.

use super::{Transcript, View};
use crate::Grip;
use crate::Theme;
use crate::transcript::rows::inset;
use native_markdown::{At, Grain, Reference, Selection};
use native_toolkit::{Drag, Point, Ui};
use std::hash::Hash;
use std::ops::Range;

/// The pointer's button.
#[derive(Default)]
pub struct Pointer {
    at: Point,
    /// Whether it's down, on a press that began here.
    is_held: bool,
    /// Whether the end was in view when it went down.
    was_at_end: bool,
    /// How far a handle being dragged is from the gap between letters it points at.
    grabbed: Point,
}

impl Pointer {
    /// Where it is, while it's held.
    pub fn held_at(&self) -> Option<Point> {
        self.is_held.then_some(self.at)
    }
}

impl<I: Clone + PartialEq + Hash> Transcript<I> {
    /// Takes what was dragged, in order.
    pub(super) fn follow_pointer(&mut self, ui: &Ui<'_, I>, theme: &Theme, view: View) {
        for drag in ui.drags(&self.names.whole) {
            let (Drag::Began { at, .. } | Drag::Moved(at) | Drag::Ended(at)) = drag;
            self.pointer.at = at;
            match drag {
                Drag::Began {
                    shift,
                    count,
                    finger,
                    ..
                } => {
                    self.is_touched = finger;
                    self.press(theme, view, shift, count);
                }
                Drag::Moved(_) => self.extend(theme, view),
                Drag::Ended(_) => {
                    self.extend(theme, view);
                    self.release(ui.focus().is_some_and(|id| self.link(id).is_some()));
                }
            }
        }
        for grip in [Grip::Start, Grip::End] {
            for drag in ui.drags(&(self.names.touch)(grip)) {
                self.move_end(theme, view, grip, drag);
            }
        }
    }

    /// Follows a handle: the other end stays, and this one goes where the handle points.
    fn move_end(&mut self, theme: &Theme, view: View, grip: Grip, drag: Drag) {
        let (Drag::Began { at, .. } | Drag::Moved(at) | Drag::Ended(at)) = drag;
        if let Drag::Began { .. } = drag {
            let range = self.selection.and_then(|it| it.range(&self.conversation));
            let (Some((start, end)), [Some(from), Some(to)]) = (range, self.ends(theme, view))
            else {
                return;
            };
            let (stays, (point, height)) = if grip == Grip::Start {
                (end, from)
            } else {
                (start, to)
            };
            self.pointer.grabbed = Point::new(point.x - at.x, point.y + height / 2.0 - at.y);
            self.selection = Selection::new(&self.conversation, stays, stays, Grain::Letter);
        }
        let at = at.moved(self.pointer.grabbed.x, self.pointer.grabbed.y);
        if let (Some(mut selection), Some((near, under))) =
            (self.selection, self.hit(theme, view, at))
        {
            selection.extend(&self.conversation, near, under);
            self.selection = Some(selection);
        }
    }

    /// Where the selection starts and ends on the screen: the gap between letters, at the top of its line, and
    /// how high the line is.
    pub(super) fn ends(&self, theme: &Theme, view: View) -> [Option<(Point, f32)>; 2] {
        let range = self.selection.and_then(|it| it.range(&self.conversation));
        let Some((start, end)) = range else {
            return [None, None];
        };
        let gap = |at: At, is_start: bool| {
            let row = self.starts[at.message] + at.block;
            if !self.list.shown().contains(&row) {
                return None;
            }
            let shaped = &self.list.rows()[row].laid;
            let rects = if is_start {
                shaped
                    .rects(at.text, &(at.offset..usize::MAX))
                    .into_iter()
                    .next()
            } else {
                shaped.rects(at.text, &(0..at.offset)).pop()
            }?;
            let origin = self.origin(theme, view, row);
            let x = if is_start { rects.left } else { rects.right };
            Some((
                Point::new(x + origin.x, rects.top + origin.y),
                rects.height(),
            ))
        };
        [gap(start, true), gap(end, false)]
    }

    fn press(&mut self, theme: &Theme, view: View, shift: bool, count: u32) {
        self.pointer.is_held = true;
        self.pointer.was_at_end = self.list.is_at_end();
        self.list.hold();
        let grain = match count {
            1 => Grain::Letter,
            2 => Grain::Word,
            _ => Grain::Passage,
        };
        if shift && self.selection.is_some() {
            self.extend(theme, view);
        } else if let Some((near, under)) = self.hit(theme, view, self.pointer.at) {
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

    /// Follows the end again, where nothing was selected and no link has the focus, which would go out of view.
    fn release(&mut self, is_on_link: bool) {
        self.pointer.is_held = false;
        let range = self.selection.and_then(|it| it.range(&self.conversation));
        if range.is_none() && self.pointer.was_at_end && !is_on_link {
            self.list.follow();
        }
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
            let by = (speed * ui.step()).abs().max(1.0).copysign(over);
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
