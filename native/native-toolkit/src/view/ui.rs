//! What a component is shown with.

use crate::interaction::focus::Focus;
use crate::interaction::hint::{Hint, Hints};
use crate::interaction::places::{Drawn, Part};
use crate::interaction::pointer::Pointer;
use crate::interaction::rooms::Room;
use crate::interaction::scene::Scene;
use crate::interaction::scroll::{Scroll, Turn};
use crate::interaction::select::{Popup, Select};
use crate::interaction::telling::Telling;
use crate::interaction::typed::{Typed, begins_line};
use crate::{
    Backend, Budget, Control, Doing, Drag, Event, Field, Input, Job, Laid, Point, Rect, Style,
    Wheel, node_id,
};
use native_interface::aria::{Node, NodeId, Role};
use native_interface::{Key, Kind};
use std::hash::Hash;
use std::rc::Rc;

/// One frame, as a component sees it: what happened, where the focus is, and the backend to paint with.
pub struct Ui<'a, I> {
    /// Paints, and lays text out.
    pub backend: &'a mut dyn Backend,
    given: Given<'a, I>,
    clip: Rect,
}

/// What a frame is shown with, besides the backend: what can be asked, what is said of the frame, and what shows itself
/// over all of it.
pub(crate) struct Given<'a, I> {
    /// What happened. Components don't see it: what it means is decided before they are shown.
    pub input: &'a Input,
    pub budget: &'a mut Budget,
    pub facts: Facts<'a, I>,
    /// The frame as it is shown so far.
    pub scene: &'a mut Scene<I>,
    pub select: &'a mut Select<I>,
    pub hints: &'a mut Hints<I>,
}

/// What holds as a frame is shown, which nothing in it changes: what [`Ui`] answers a component from.
pub(crate) struct Facts<'a, I> {
    pub focus: &'a Focus<I>,
    pub pointer: &'a Pointer<I>,
    pub typed: &'a Typed,
    pub scroll: &'a Scroll,
    pub telling: &'a Telling,
    /// Which regions are stops since no other reaches their end.
    #[cfg(feature = "contract")]
    pub ends: &'a crate::interaction::ends::Ends,
    /// The page's controls, but for those in lists, without their commands, and whether something covers them.
    pub controls: &'a [(I, Control<()>, bool)],
    /// The frame before this one, as it was shown.
    pub last: &'a Scene<I>,
    /// This frame's number.
    pub frame: u64,
}

impl<I> Clone for Facts<'_, I> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<I> Copy for Facts<'_, I> {}

impl<I> Given<'_, I> {
    /// The same, for something within this.
    #[cfg(feature = "contract")]
    pub fn again(&mut self) -> Given<'_, I> {
        Given {
            input: self.input,
            budget: self.budget,
            facts: self.facts,
            scene: self.scene,
            select: self.select,
            hints: self.hints,
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Ui<'a, I> {
    pub(crate) fn new(given: Given<'a, I>, backend: &'a mut dyn Backend) -> Self {
        let (width, height) = given.input.size;
        Self {
            backend,
            given,
            clip: Rect::sized(Point::ZERO, width, height),
        }
    }

    /// The backend, and all else, for showing something on another.
    #[cfg(feature = "contract")]
    pub(crate) fn split(&mut self) -> (&mut dyn Backend, Given<'_, I>) {
        (&mut *self.backend, self.given.again())
    }

    /// Shows what lies over all that was shown: the open list of a select, or else the hint that is due.
    pub(crate) fn show_over(&mut self) {
        let popup = self.given.scene.popup.take();
        let hints = std::mem::take(&mut self.given.scene.hints);
        // Each shows itself with what a component has, and is out of that meanwhile.
        let focus = self.given.facts.focus;
        if self.given.select.is_open(focus) {
            let mut select = std::mem::take(self.given.select);
            if let Some(popup) = popup {
                select.show(focus, &popup, self);
            }
            *self.given.select = select;
        } else {
            let mut own = std::mem::take(self.given.hints);
            own.show(&hints, self);
            *self.given.hints = own;
        }
    }

    /// The whole window.
    pub fn window(&self) -> Rect {
        let (width, height) = self.given.input.size;
        Rect::sized(Point::ZERO, width, height)
    }

    /// The time, in seconds, as the backend counts it: for what shows only after a while, such as a hint.
    pub fn time(&self) -> f64 {
        self.given.input.time
    }

    /// What a frame takes, in seconds, for what moves by itself.
    pub fn step(&self) -> f32 {
        self.given.input.step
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
        self.given.scene.places.add(Drawn {
            drags: true,
            handle: true,
            ..drawn
        });
    }

    /// What was dragged on a control since the last frame, in order. A finger scrolls instead, but for a
    /// handle, and selects a word where it stays still.
    pub fn drags(&self, id: &I) -> Vec<Drag> {
        self.given.facts.pointer.drags(id)
    }

    /// Whether a press or a turn of the wheel at the pointer is for a list, and not for what lies over it.
    pub(crate) fn reaches(&self, list: &str) -> bool {
        self.given.facts.scroll.reaches(list)
    }

    /// Whether what scrolls down or up at the pointer moves this list. Where one list is in another, it's the innermost
    /// that has room that way, as in a browser, so that one turn of the wheel never moves two.
    pub(crate) fn moves(&self, list: &str, is_down: bool) -> bool {
        let Facts { scroll, last, .. } = self.given.facts;
        scroll.moves(list, is_down, &last.rooms)
    }

    /// The same for the pointer that only hovers.
    pub(crate) fn points_at(&self, list: &str) -> bool {
        let under = self.given.facts.pointer.lists();
        !self.is_covered(list) && under.is_none_or(|lists| lists.contains(&list))
    }

    pub(crate) fn is_covered(&self, list: &str) -> bool {
        self.given.facts.scroll.is_covered(list)
    }

    /// Says where a part of a control is drawn that does what one of its keys does.
    pub fn place_key(&mut self, id: &I, rect: Rect, key: Key) {
        self.draw(id, rect, Part::Key(key), false);
    }

    /// Says where one of a choice's options is drawn, by its place among them.
    pub fn place_option(&mut self, id: &I, index: usize, rect: Rect) {
        self.draw(id, rect, Part::Option(index), false);
    }

    /// How the keys turn a list in this frame, in order.
    pub(crate) fn turns(&self, list: &str) -> impl Iterator<Item = Turn> {
        self.given.facts.scroll.turns(list)
    }

    /// Whether a drag goes on, so that a finger doesn't scroll as well.
    pub(crate) fn is_dragged(&self) -> bool {
        self.given.facts.pointer.is_dragged()
    }

    /// What happened, for a list to follow the pointer by.
    pub(crate) fn events(&self) -> &'a [Event] {
        &self.given.input.events
    }

    /// Whether the pointer's button is down.
    pub(crate) fn is_held(&self) -> bool {
        self.given.input.held
    }

    /// How far the wheel turned.
    pub(crate) fn wheel(&self) -> Wheel {
        self.given.input.wheel
    }

    /// Says where a list is shown, and how far it can be scrolled from there.
    pub(crate) fn show_room(&mut self, room: Room) {
        self.given.scene.rooms.add(room);
    }

    /// Says that a list is shown where it has no room.
    pub(crate) fn cramp(&mut self, list: &'static str) {
        self.given.scene.rooms.cramp(list);
    }

    /// Says that a list has more than it shows, and how low a stop has to end for its reveal to show the list's end.
    pub(crate) fn show_end(&mut self, list: &'static str, least: f32) {
        self.given.scene.rooms.add_end(list, least);
    }

    /// Gives a control that stands here a hint. It shows over everything while the pointer, or else the keyboard, is on
    /// the control: at once, or after half a second where it [waits](Hint::waits). An accessibility tool isn't told: the control has its name.
    pub fn hint(&mut self, id: &I, around: Rect, hint: Hint) {
        self.given.scene.hints.push((id.clone(), around, hint));
    }

    /// Whether a select's list is open.
    pub fn is_open(&self, id: &I) -> bool {
        self.given.select.is_open_on(self.given.facts.focus, id)
    }

    /// The place of the active option in a select's open list: what a person has come to, and hasn't chosen yet.
    pub fn active_option(&self, id: &I) -> Option<usize> {
        let (own, active) = self.given.select.active(self.given.facts.focus)?;
        (own == id).then_some(active)
    }

    /// Says how the list of a select looks, which shows over everything where it [is open](Self::is_open).
    pub fn options(&mut self, id: &I, popup: Popup<I>) {
        if self.is_open(id) {
            self.given.scene.popup = Some(popup);
        }
    }

    fn draw(&mut self, id: &I, rect: Rect, part: Part, drags: bool) {
        let drawn = self.drawn_at(id, rect, part);
        self.given.scene.places.add(Drawn { drags, ..drawn });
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
        let mut all = self.given.facts.controls.iter();
        let found = all.find(|(own, ..)| own == id);
        found.map(|(_, control, _)| control.clone())
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&I> {
        self.given.facts.focus.id()
    }

    /// Whether a control is to be marked as the one with the keyboard.
    pub fn is_marked(&self, id: &I) -> bool {
        self.given.facts.focus.is_marked() && self.focus() == Some(id)
    }

    /// Whether the focus has just gone somewhere that may be out of view, or was typed in there: it comes into view then.
    pub fn has_gone(&self) -> bool {
        self.given.facts.focus.is_due()
    }

    /// Where the pointer is, if a control is under it, or a region around that. What lies over it, or covers it,
    /// keeps the pointer from it.
    pub fn pointer_on(&self, id: &I) -> Option<Point> {
        self.given.facts.pointer.on(id)
    }

    /// Where the pointer is.
    pub(crate) fn pointer(&self) -> Option<Point> {
        self.given.facts.pointer.at()
    }

    /// Where the pointer is, if it's in a box, whatever lies over that.
    pub(crate) fn pointer_in(&self, rect: Rect) -> Option<Point> {
        let shown = rect.cut(&self.clip);
        self.pointer().filter(|at| shown.contains(*at))
    }

    /// What is left of the frame's time.
    pub fn budget(&mut self) -> (&mut Budget, &mut dyn Backend) {
        (self.given.budget, self.backend)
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
        let is_new = !self.given.facts.last.fields.has(node);
        self.given.scene.fields.show(node);
        let has_focus = self.focus() == Some(id);
        let typed = has_focus.then(|| self.given.facts.typed.of_focus());
        let at = self.pointer_in(field.rect);
        let mut controls = self.given.facts.controls.iter();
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
            is_whole: typed.is_some() && self.given.facts.focus.is_tabbed() && !field.lines,
            is_held,
        };
        let Field { text, .. } = field;
        let field = Field {
            text: &mut *text,
            ..field
        };
        let edited = self.backend.edit(node, field, doing);
        self.given.scene.fields.write(id, edited, text);
    }

    /// The nearest place at or above a box where it covers no field that was shown so far, with this much space between
    /// them: what is told a person must not hide what they type. Where the window has no room above, it is under the lowest
    /// field that it would cover, and where there is none either, it stays.
    pub fn clear_of_fields(&self, rect: Rect, gap: f32) -> Rect {
        let Scene { places, fields, .. } = &*self.given.scene;
        let fields = places.shown_of(|own| fields.has(node_id(own)));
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
        self.given.facts.telling.wanted()
    }

    /// How much of the page's other controls a place would cover. Those in lists don't count: a link in a text has a
    /// line of the text above it and below.
    pub(crate) fn covers(&self, id: &I, place: Rect) -> f32 {
        let others = self.given.facts.controls.iter();
        let others = others.filter(|(own, control, _)| own != id && control.takes_focus());
        let is_other = |it: &I| others.clone().any(|(own, ..)| own == it);
        self.given.scene.places.covered_by(place, is_other)
    }

    /// The frame's number.
    pub(crate) fn frame(&self) -> u64 {
        self.given.facts.frame
    }

    /// The frame's number, and whether a tool is listening and knows nothing yet.
    pub(crate) fn listener(&self) -> (u64, Option<bool>) {
        let listener = self.given.input.listener;
        (self.frame(), self.given.facts.telling.is_new(listener))
    }

    /// Adds a list's nodes to this frame's accessibility tree update.
    pub(crate) fn add_nodes(&mut self, list: &'static str, nodes: Vec<(NodeId, Node)>) {
        self.given.scene.described.add(list, nodes);
    }
}
