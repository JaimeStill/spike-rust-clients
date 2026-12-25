//! What a frame is shown by: what whoever shows it may ask, before anything of it is known.

use super::Interaction;
use super::scene::Scene;
use super::scroll::Turn;
use super::typed::begins_line;
use crate::{Control, Doing, Drag, Event, Point, Rect, Wheel, node_id};
use native_interface::aria::{Node, NodeId, Role};
use native_interface::{Kind, SelectOption};
use std::borrow::Cow;
use std::hash::Hash;

/// An [`Interaction`] at rest, for a frame to be shown by. It answers and changes nothing: what is shown is said to the
/// [`Scene`] that it [begins](Self::scene), and that is handed back.
pub(crate) struct Lent<'a, I> {
    own: &'a Interaction<I>,
}

impl<I> Clone for Lent<'_, I> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<I> Copy for Lent<'_, I> {}

/// The one thing that lies over all else in a frame.
pub(crate) enum Over<'a, I> {
    /// The open list of a select.
    List(Opened<'a, I>),
    /// A hint, by its place among those that the frame's controls have.
    Hint(usize),
    /// The page is all there is.
    Nothing,
}

/// The open list of a select, as it is to be shown.
pub(crate) struct Opened<'a, I> {
    /// The select.
    pub id: &'a I,
    /// Which opening this is: another has another number, on the same select too.
    pub opening: u64,
    /// What can be chosen.
    pub options: &'a [SelectOption<()>],
    /// The option that a person has come to, by its place.
    pub active: Option<usize>,
    /// Whether the active option is to come into view.
    pub is_due: bool,
}

/// What a person did in a field, for the backend that shows it.
pub(crate) struct InField<'a> {
    node: Node,
    typed: Option<Cow<'a, [Event]>>,
    drags: Vec<Drag>,
    is_under: bool,
    is_new: bool,
    is_whole: bool,
    is_held: bool,
}

impl InField<'_> {
    /// The same, as a backend takes it.
    pub fn doing(&self) -> Doing<'_> {
        Doing {
            node: &self.node,
            typed: self.typed.as_deref(),
            drags: &self.drags,
            is_under: self.is_under,
            is_new: self.is_new,
            is_whole: self.is_whole,
            is_held: self.is_held,
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Lent<'a, I> {
    pub(super) fn new(own: &'a Interaction<I>) -> Self {
        Self { own }
    }

    /// Begins to note what is shown.
    pub fn scene(&self) -> Scene<I> {
        Scene::default()
    }

    /// The whole window.
    pub fn window(&self) -> Rect {
        let (width, height) = self.own.input.size;
        Rect::sized(Point::ZERO, width, height)
    }

    /// The time, in seconds.
    pub fn time(&self) -> f64 {
        self.own.input.time
    }

    /// What a frame takes, in seconds.
    pub fn step(&self) -> f32 {
        self.own.input.step
    }

    /// The frame's number, and whether a tool is listening and knows nothing yet.
    pub fn listener(&self) -> (u64, Option<bool>) {
        let listener = self.own.input.listener;
        (self.own.frame, self.own.telling.is_new(listener))
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&'a I> {
        self.own.focus.id()
    }

    /// Whether what has the focus is to be marked.
    pub fn is_marked(&self) -> bool {
        self.own.focus.is_marked()
    }

    /// Whether what has the focus is to come into view.
    pub fn is_due(&self) -> bool {
        self.own.focus.is_due()
    }

    /// Where the pointer is.
    pub fn pointer(&self) -> Option<Point> {
        self.own.pointer.at()
    }

    /// Whether a drag goes on, so that a finger doesn't scroll as well.
    pub fn is_dragged(&self) -> bool {
        self.own.pointer.is_dragged()
    }

    /// Whether the pointer's button is down.
    pub fn is_held(&self) -> bool {
        self.own.input.held
    }

    /// What happened, for a list to follow the pointer by.
    pub fn events(&self) -> &'a [Event] {
        &self.own.input.events
    }

    /// How far the wheel turned.
    pub fn wheel(&self) -> Wheel {
        self.own.input.wheel
    }

    /// Whether something covers a list, which then doesn't scroll.
    pub fn is_covered(&self, list: &str) -> bool {
        self.own.scroll.is_covered(list)
    }

    /// Whether a press or a turn of the wheel at the pointer is for a list, and not for what lies over it.
    pub fn reaches(&self, list: &str) -> bool {
        self.own.scroll.reaches(list)
    }

    /// Whether what scrolls down or up at the pointer moves this list. Where one list is in another, it's the innermost
    /// that has room that way, as in a browser, so that one turn of the wheel never moves two.
    pub fn moves(&self, list: &str, is_down: bool) -> bool {
        self.own.scroll.moves(list, is_down, &self.own.last.rooms)
    }

    /// How the keys turn a list in this frame, in order.
    pub fn turns(&self, list: &str) -> impl Iterator<Item = Turn> {
        self.own.scroll.turns(list)
    }

    /// The node that an accessibility tool asks a list to have in view.
    pub fn wanted(&self, list: &str) -> Option<NodeId> {
        if self.is_covered(list) {
            return None;
        }
        self.own.telling.wanted()
    }

    /// The lists whose regions are stops since no other stop reaches their end.
    #[cfg(feature = "contract")]
    pub fn unreached(&self) -> &'a [&'static str] {
        self.own.ends.unreached()
    }

    /// A control as the page declared it for this frame, without its commands. Those in lists aren't found.
    pub fn control(&self, id: &I) -> Option<&'a Control<()>> {
        let mut all = self.own.controls.iter();
        all.find(|(own, ..)| own == id)
            .map(|(_, control, _)| control)
    }

    /// Where the pointer is, if a control is under it, or a region around that.
    pub fn pointer_on(&self, id: &I) -> Option<Point> {
        self.own.pointer.on(id)
    }

    /// Whether the pointer that only hovers is for a list.
    pub fn points_at(&self, list: &str) -> bool {
        let under = self.own.pointer.lists();
        !self.is_covered(list) && under.is_none_or(|lists| lists.contains(&list))
    }

    /// What was dragged on a control since the last frame, in order.
    pub fn drags(&self, id: &I) -> Vec<Drag> {
        self.own.pointer.drags(id)
    }

    /// Whether the list of a select is open.
    pub fn is_open(&self, id: &I) -> bool {
        self.own.select.is_open_on(&self.own.focus, id)
    }

    /// The active option of the list that is open, with its select.
    pub fn active(&self) -> Option<(&'a I, usize)> {
        self.own.select.active(&self.own.focus)
    }

    /// What is for a field: `shown` is what shows of it, and `has_lines` says whether it has more than one.
    pub fn in_field(&self, id: &I, shown: Rect, has_lines: bool) -> InField<'a> {
        let own = self.own;
        let has_focus = own.focus.id() == Some(id);
        let typed = has_focus.then(|| own.typed.of_focus());
        let is_there = own.pointer.at().is_some_and(|at| shown.contains(at));
        let mut controls = own.controls.iter();
        let is_covered = controls.any(|(own, _, is_covered)| own == id && *is_covered);
        let control = self.control(id);
        let sends_nothing = control.is_some_and(|it| matches!(it.kind, Kind::Lines));
        // A backend's field leaves Enter alone to the program, which here has the line that it begins as text.
        let typed = typed.map(|typed| {
            if !sends_nothing {
                return Cow::Borrowed(typed);
            }
            let own = typed.iter().map(|event| match begins_line(event) {
                true => Event::Text("\n".to_owned()),
                false => event.clone(),
            });
            Cow::Owned(own.collect())
        });
        InField {
            node: control.map_or_else(|| Node::new(Role::Textbox), Control::node),
            is_under: is_covered || is_there && self.pointer_on(id).is_none(),
            is_new: !own.last.fields.has(node_id(id)),
            is_whole: has_focus && own.focus.is_tabbed() && !has_lines,
            is_held: control.is_some_and(|it| it.refused.is_some()),
            drags: self.drags(id),
            typed,
        }
    }

    /// How much of the page's other controls a place would cover, as they were shown so far. Those in lists don't count: a
    /// link in a text has a line of the text above it and below.
    pub fn covers(&self, scene: &Scene<I>, id: &I, place: Rect) -> f32 {
        let others = self.own.controls.iter();
        let others = others.filter(|(own, control, _)| own != id && control.takes_focus());
        let is_other = |it: &I| others.clone().any(|(own, ..)| own == it);
        scene.places.covered_by(place, is_other)
    }

    /// Decides what lies over all that was shown: the open list of a select, or else the hint that is due of those that the
    /// frame's controls have, each given with whether it waits. Asked again without them, it leaves what it decided.
    pub fn over<'g>(
        &self,
        scene: &mut Scene<I>,
        hints: impl Iterator<Item = (&'g I, bool)> + Clone,
    ) -> Over<'a, I>
    where
        I: 'g,
    {
        let own = self.own;
        if own.select.is_open(&own.focus) {
            let opened = own.select.opened(&own.focus, |id| self.control(id));
            return opened.map_or(Over::Nothing, Over::List);
        }
        let due = own
            .hints
            .due(hints, &own.pointer, &own.focus, (own.input.time, own.frame));
        let Some(due) = due else {
            return Over::Nothing;
        };
        let shown = due.place();
        scene.due = Some(due);
        shown.map_or(Over::Nothing, Over::Hint)
    }
}
