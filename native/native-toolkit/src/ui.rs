//! What a component is shown with.

use crate::places::{Drawn, Part};
use crate::toolkit::{Drag, Toolkit, begins_line};
use crate::{
    Backend, Budget, Control, Doing, Event, Field, Input, Job, Laid, Point, Rect, Style, node_id,
};
use native_controls::aria::{Action, Node, NodeId, Role};
use native_controls::{Key, Kind};
use std::hash::Hash;
use std::rc::Rc;

/// One frame, as a component sees it: what happened, where the focus is, and the backend to paint with.
pub struct Ui<'a, I> {
    /// Paints, and lays text out.
    pub backend: &'a mut dyn Backend,
    /// What happened. Components don't see it: what it means is decided before they are shown.
    pub(crate) input: &'a Input,
    pub(crate) toolkit: &'a mut Toolkit<I>,
    clip: Rect,
}

impl<'a, I: Clone + PartialEq + Hash> Ui<'a, I> {
    pub(crate) fn new(
        toolkit: &'a mut Toolkit<I>,
        input: &'a Input,
        backend: &'a mut dyn Backend,
    ) -> Self {
        let (width, height) = input.size;
        Self {
            backend,
            input,
            toolkit,
            clip: Rect::sized(Point::ZERO, width, height),
        }
    }

    /// The whole window.
    pub fn window(&self) -> Rect {
        let (width, height) = self.input.size;
        Rect::sized(Point::ZERO, width, height)
    }

    /// The time, in seconds, as the backend counts it: for what shows only after a while, such as a hint.
    pub fn time(&self) -> f64 {
        self.input.time
    }

    /// What a frame takes, in seconds, for what moves by itself.
    pub fn step(&self) -> f32 {
        self.input.step
    }

    /// Says where a control is drawn, so that a click there is a click on it. Something with no command takes the
    /// click all the same, and does nothing: the ground of a dialog is such a one.
    pub fn place(&mut self, id: &I, rect: Rect) {
        self.draw(id, rect, Part::Whole, false);
    }

    /// Says where a control is drawn that follows a drag, such as text to select. [`Self::drags`] says what it
    /// does. A drag may begin on a control inside it, and then isn't a click on that.
    pub fn place_drag(&mut self, id: &I, rect: Rect) {
        self.draw(id, rect, Part::Whole, true);
    }

    /// Says where a handle is drawn, which a finger drags as well as the pointer, such as an end of a selection.
    pub fn place_handle(&mut self, id: &I, rect: Rect) {
        let drawn = self.drawn_at(id, rect, Part::Whole);
        self.toolkit.places.add(Drawn {
            drags: true,
            handle: true,
            ..drawn
        });
    }

    /// What was dragged on a control since the last frame, in order. A finger scrolls instead, but for a
    /// handle, and selects a word where it stays still.
    pub fn drags(&self, id: &I) -> Vec<Drag> {
        let all = self.toolkit.drags.iter();
        all.filter(|(own, _)| own == id)
            .map(|(_, drag)| *drag)
            .collect()
    }

    /// Whether a press or a turn of the wheel at the pointer is for a list, and not for what lies over it.
    pub(crate) fn reaches(&self, list: &str) -> bool {
        let reached = self.toolkit.reached.as_ref();
        reached.is_none_or(|lists| lists.contains(&list))
    }

    /// Whether what scrolls down or up at the pointer moves this list. Where one list is in another, it's the innermost
    /// that has room that way, as in a browser, so that one turn of the wheel never moves two.
    pub(crate) fn moves(&self, list: &str, is_down: bool) -> bool {
        let Some(lists) = &self.toolkit.reached else {
            return true;
        };
        let rooms = &self.toolkit.room.0;
        let has_room = |name: &&&str| rooms.iter().any(|it| it.list == **name && it.has(is_down));
        lists.iter().find(has_room).or(lists.first()) == Some(&list)
    }

    /// The same for the pointer that only hovers.
    pub(crate) fn points_at(&self, list: &str) -> bool {
        let under = self.toolkit.under.as_ref();
        !self.is_covered(list) && under.is_none_or(|(_, lists)| lists.contains(&list))
    }

    pub(crate) fn is_covered(&self, list: &str) -> bool {
        self.toolkit.covered.contains(&list)
    }

    /// Says where a part of a control is drawn that does what one of its keys does.
    pub fn place_key(&mut self, id: &I, rect: Rect, key: Key) {
        self.draw(id, rect, Part::Key(key), false);
    }

    /// Says where one of a choice's options is drawn, by its place among them.
    pub fn place_option(&mut self, id: &I, index: usize, rect: Rect) {
        self.draw(id, rect, Part::Option(index), false);
    }

    fn draw(&mut self, id: &I, rect: Rect, part: Part, drags: bool) {
        let drawn = self.drawn_at(id, rect, part);
        self.toolkit.places.add(Drawn { drags, ..drawn });
    }

    /// What is drawn here, with as much of it as shows.
    pub(crate) fn drawn_at(&self, id: &I, rect: Rect, part: Part) -> Drawn<I> {
        Drawn {
            id: id.clone(),
            rect,
            shown: rect.cut(&self.clip),
            part,
            drags: false,
            handle: false,
        }
    }

    /// Lays out a text in one style, on one line.
    pub fn words(&mut self, text: &str, style: Style) -> Rc<Laid> {
        self.backend.lay(Job::new(text, style))
    }

    /// A control as the page declared it for this frame, without its commands. Those in lists aren't found.
    pub fn control(&self, id: &I) -> Option<Control<()>> {
        let mut all = self.toolkit.controls.iter();
        let found = all.find(|(own, ..)| own == id);
        found.map(|(_, control, _)| control.clone())
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&I> {
        self.toolkit.focus.id()
    }

    /// Whether a control is to be marked as the one with the keyboard.
    pub fn is_marked(&self, id: &I) -> bool {
        self.toolkit.focus.is_marked() && self.focus() == Some(id)
    }

    /// Whether the focus has just gone somewhere that may be out of view, or was typed in there: it comes into view then.
    pub fn has_gone(&self) -> bool {
        self.toolkit.focus.is_due()
    }

    /// Where the pointer is, if a control is under it, or a region around that. What lies over it, or covers it,
    /// keeps the pointer from it.
    pub fn pointer_on(&self, id: &I) -> Option<Point> {
        let (around, _) = self.toolkit.under.as_ref()?;
        self.toolkit.pointer.filter(|_| around.contains(id))
    }

    /// Where the pointer is, if it's in a box, whatever lies over that.
    pub(crate) fn pointer_in(&self, rect: Rect) -> Option<Point> {
        let shown = rect.cut(&self.clip);
        self.toolkit.pointer.filter(|at| shown.contains(*at))
    }

    /// What is left of the frame's time.
    pub fn budget(&mut self) -> (&mut Budget, &mut dyn Backend) {
        (&mut self.toolkit.budget, self.backend)
    }

    /// Whether anything at `rect` can be seen: whether it reaches into what is drawn in now.
    pub fn shows(&self, rect: Rect) -> bool {
        // Ink can reach a little out of its place.
        let near = rect.inset(-8.0, -8.0);
        near.left < self.clip.right
            && near.right > self.clip.left
            && near.top < self.clip.bottom
            && near.bottom > self.clip.top
    }

    /// Keeps what `show` paints and places inside a box.
    pub fn within<T>(&mut self, rect: Rect, show: impl FnOnce(&mut Self) -> T) -> T {
        let around = self.clip;
        self.clip = rect.cut(&around);
        self.backend.clip(self.clip);
        let shown = show(self);
        self.clip = around;
        self.backend.clip(around);
        shown
    }

    /// Shows a field for a control, which is named in the accessibility tree by the backend. What a person changes
    /// in it is run as the command that [`Page::write`](crate::Page::write) makes of it, once everything is shown.
    ///
    /// One line that Tab comes to is selected whole, so that what is typed next takes its place, as in a browser and in
    /// the systems' own fields.
    ///
    /// One that is [refused](crate::Control::refused) keeps its text, and nothing typed there shows. The program is still
    /// asked to write what is there each time a person tries, so that it can say why not.
    pub fn edit(&mut self, id: &I, field: Field<'_>) {
        self.place_drag(id, field.rect);
        let drags = self.drags(id);
        let node = node_id(id);
        self.toolkit.fields.insert(node);
        let is_new = !self.toolkit.known.contains(&node);
        let typed = self.input.events.get(self.toolkit.own..);
        let typed = typed.filter(|_| self.focus() == Some(id));
        let at = self.pointer_in(field.rect);
        let mut controls = self.toolkit.controls.iter();
        let is_covered = controls.any(|(own, _, is_covered)| own == id && *is_covered);
        let control = self.control(id);
        let is_held = control.as_ref().is_some_and(|it| it.refused.is_some());
        let sends_nothing = control
            .as_ref()
            .is_some_and(|it| matches!(it.kind, Kind::Lines));
        // A backend's field leaves Enter alone to the program, which here has the line that it begins as text.
        let begun = typed.filter(|_| sends_nothing).map(|typed| {
            let own = typed.iter().map(|event| match begins_line(event) {
                true => Event::Text("\n".to_owned()),
                false => event.clone(),
            });
            own.collect::<Vec<_>>()
        });
        let typed = begun.as_deref().or(typed);
        let own = control.map_or_else(|| Node::new(Role::Textbox), |it| it.node());
        let doing = Doing {
            node: &own,
            typed,
            drags: &drags,
            is_under: is_covered || at.is_some() && self.pointer_on(id).is_none(),
            is_new,
            is_whole: typed.is_some() && self.toolkit.focus.is_tabbed() && !field.lines,
            is_held,
        };
        let Field { text, .. } = field;
        let field = Field {
            text: &mut *text,
            ..field
        };
        let edited = self.backend.edit(node, field, doing);
        self.toolkit.has_caret_moved |= edited.has_caret_moved;
        if edited.is_changed {
            self.toolkit.edits.push((id.clone(), text.clone()));
        }
    }

    /// The nearest place at or above a box where it covers no field that was shown so far, with this much space between
    /// them: what is told a person must not hide what they type. Where the window has no room above, it is under the lowest
    /// field that it would cover, and where there is none either, it stays.
    pub fn clear_of_fields(&self, rect: Rect, gap: f32) -> Rect {
        let drawn = self.toolkit.places.all();
        let fields = drawn.filter(|it| self.toolkit.fields.contains(&node_id(&it.id)));
        let fields: Vec<Rect> = fields.map(|it| it.shown).collect();
        let covers = |own: &Rect| {
            let mut fields = fields.iter();
            let cut = |field: &&Rect| {
                let both = field.cut(own);
                both.width() > 0.0 && both.height() > 0.0
            };
            fields.find(cut).copied()
        };
        let (window, high) = (self.window(), rect.height());
        let clear = |mut own: Rect, step: fn(&Rect, f32, f32) -> f32| {
            // Each step passes a field, and comes back to none.
            for _ in 0..=fields.len() {
                let Some(field) = covers(&own) else {
                    let is_held = own.top >= window.top && own.bottom <= window.bottom;
                    return is_held.then_some(own);
                };
                let top = step(&field, gap, high);
                own = Rect {
                    top,
                    bottom: top + high,
                    ..own
                };
            }
            None
        };
        let above = clear(rect, |field, gap, high| field.top - gap - high);
        let below = || clear(rect, |field, gap, _| field.bottom + gap);
        above.or_else(below).unwrap_or(rect)
    }

    /// The node that an accessibility tool asks a list to have in view.
    pub fn wanted(&self, list: &str) -> Option<NodeId> {
        if self.is_covered(list) {
            return None;
        }
        let mut asked = self.toolkit.asked.iter();
        let wanted = asked.rfind(|(action, _)| *action == Action::ScrollIntoView);
        wanted.map(|(_, node)| *node)
    }

    /// The frame's number, and whether a tool is listening and knows nothing yet.
    pub(crate) fn listener(&self) -> (u64, Option<bool>) {
        (self.toolkit.frame, self.toolkit.listener(self.input))
    }

    /// Adds a list's nodes to this frame's accessibility tree update.
    pub(crate) fn add_nodes(&mut self, list: &'static str, nodes: Vec<(NodeId, Node)>) {
        self.toolkit.lists.insert(list);
        self.toolkit.nodes.extend(nodes);
    }
}
