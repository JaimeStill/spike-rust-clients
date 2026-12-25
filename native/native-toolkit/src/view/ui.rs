//! What a component is shown with.

use super::budget::{Left, Spending};
use super::hint::Hint;
use super::popup::{OpenList, Popup};
use crate::interaction::{Drawn, Lent, Over, Part, Room, Scene, Turn};
use crate::{Backend, Control, Drag, Event, Field, Job, Laid, Point, Rect, Style, Wheel, node_id};
use native_interface::Key;
use native_interface::aria::{Node, NodeId};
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
    pub lent: Lent<'a, I>,
    /// The frame as it is shown so far.
    pub scene: &'a mut Scene<I>,
    pub(super) above: &'a mut Above<I>,
    pub(super) open: &'a mut Option<OpenList>,
    pub(super) spending: &'a mut Spending,
}

/// How what lies over everything looks, as the frame's components say it, one of which is shown at most.
pub(super) struct Above<I> {
    /// The hint of each control that has one, and where that control stands.
    hints: Vec<(I, Rect, Hint)>,
    /// How the list of the select that is open looks.
    popup: Option<Popup<I>>,
}

impl<I> Default for Above<I> {
    fn default() -> Self {
        Self {
            hints: Vec::new(),
            popup: None,
        }
    }
}

impl<I> Given<'_, I> {
    /// The same, for something within this.
    #[cfg(feature = "contract")]
    pub fn again(&mut self) -> Given<'_, I> {
        Given {
            lent: self.lent,
            scene: self.scene,
            above: self.above,
            open: self.open,
            spending: self.spending,
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Ui<'a, I> {
    pub(crate) fn new(given: Given<'a, I>, backend: &'a mut dyn Backend) -> Self {
        Self {
            backend,
            clip: given.lent.window(),
            given,
        }
    }

    /// The backend, and all else, for showing something on another.
    #[cfg(feature = "contract")]
    pub(crate) fn split(&mut self) -> (&mut dyn Backend, Given<'_, I>) {
        (&mut *self.backend, self.given.again())
    }

    /// Shows what lies over all that was shown.
    pub(crate) fn show_over(&mut self) {
        let Above { hints, popup } = std::mem::take(self.given.above);
        let given = hints.iter().map(|(id, _, hint)| (id, hint.waits));
        let over = self.given.lent.over(self.given.scene, given);
        // It is out of what it is shown with meanwhile.
        let own = self.given.open.take();
        match over {
            Over::List(opened) => {
                let mut open = OpenList::of(own, opened.opening);
                if let Some(popup) = popup {
                    open.show(&opened, &popup, self);
                }
                *self.given.open = Some(open);
            }
            Over::Hint(place) => {
                if let Some((id, around, hint)) = hints.get(place) {
                    hint.paint(id, *around, self);
                }
            }
            Over::Nothing => {}
        }
    }

    /// The whole window.
    pub fn window(&self) -> Rect {
        self.given.lent.window()
    }

    /// The time, in seconds, as the backend counts it: for what shows only after a while, such as a hint.
    pub fn time(&self) -> f64 {
        self.given.lent.time()
    }

    /// What a frame takes, in seconds, for what moves by itself.
    pub fn step(&self) -> f32 {
        self.given.lent.step()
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
        self.given.scene.place(Drawn {
            drags: true,
            handle: true,
            ..drawn
        });
    }

    /// What was dragged on a control since the last frame, in order. A finger scrolls instead, but for a
    /// handle, and selects a word where it stays still.
    pub fn drags(&self, id: &I) -> Vec<Drag> {
        self.given.lent.drags(id)
    }

    /// Whether a press or a turn of the wheel at the pointer is for a list, and not for what lies over it.
    pub(crate) fn reaches(&self, list: &str) -> bool {
        self.given.lent.reaches(list)
    }

    /// Whether what scrolls down or up at the pointer moves this list. Where one list is in another, it's the innermost
    /// that has room that way, as in a browser, so that one turn of the wheel never moves two.
    pub(crate) fn moves(&self, list: &str, is_down: bool) -> bool {
        self.given.lent.moves(list, is_down)
    }

    /// The same for the pointer that only hovers.
    pub(crate) fn points_at(&self, list: &str) -> bool {
        self.given.lent.points_at(list)
    }

    pub(crate) fn is_covered(&self, list: &str) -> bool {
        self.given.lent.is_covered(list)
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
        self.given.lent.turns(list)
    }

    /// Whether a drag goes on, so that a finger doesn't scroll as well.
    pub(crate) fn is_dragged(&self) -> bool {
        self.given.lent.is_dragged()
    }

    /// What happened, for a list to follow the pointer by.
    pub(crate) fn events(&self) -> &'a [Event] {
        self.given.lent.events()
    }

    /// Whether the pointer's button is down.
    pub(crate) fn is_held(&self) -> bool {
        self.given.lent.is_held()
    }

    /// How far the wheel turned.
    pub(crate) fn wheel(&self) -> Wheel {
        self.given.lent.wheel()
    }

    /// Says where a list is shown, and how far it can be scrolled from there.
    pub(crate) fn show_room(&mut self, room: Room) {
        self.given.scene.show_room(room);
    }

    /// Says that a list is shown where it has no room.
    pub(crate) fn cramp(&mut self, list: &'static str) {
        self.given.scene.cramp(list);
    }

    /// Says that a list has more than it shows, and how low a stop has to end for its reveal to show the list's end.
    pub(crate) fn show_end(&mut self, list: &'static str, least: f32) {
        self.given.scene.show_end(list, least);
    }

    /// Gives a control that stands here a hint. It shows over everything while the pointer, or else the keyboard, is on
    /// the control: at once, or after half a second where it [waits](Hint::waits). An accessibility tool isn't told: the control has its name.
    pub fn hint(&mut self, id: &I, around: Rect, hint: Hint) {
        self.given.above.hints.push((id.clone(), around, hint));
    }

    /// Whether a select's list is open.
    pub fn is_open(&self, id: &I) -> bool {
        self.given.lent.is_open(id)
    }

    /// The place of the active option in a select's open list: what a person has come to, and hasn't chosen yet.
    pub fn active_option(&self, id: &I) -> Option<usize> {
        let (own, active) = self.given.lent.active()?;
        (own == id).then_some(active)
    }

    /// Says how the list of a select looks, which shows over everything where it [is open](Self::is_open).
    pub fn options(&mut self, id: &I, popup: Popup<I>) {
        if self.is_open(id) {
            self.given.above.popup = Some(popup);
        }
    }

    fn draw(&mut self, id: &I, rect: Rect, part: Part, drags: bool) {
        let drawn = self.drawn_at(id, rect, part);
        self.given.scene.place(Drawn { drags, ..drawn });
    }

    /// Says where a part of the open list of a select is drawn, over all of the page.
    pub(super) fn place_in_list(&mut self, id: &I, rect: Rect, part: Part) {
        let drawn = self.drawn_at(id, rect, part);
        self.given.scene.place_in_list(drawn);
    }

    /// What is drawn here, with as much of it as shows.
    fn drawn_at(&self, id: &I, rect: Rect, part: Part) -> Drawn<I> {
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
        self.given.lent.control(id).cloned()
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&I> {
        self.given.lent.focus()
    }

    /// Whether a control is to be marked as the one with the keyboard.
    pub fn is_marked(&self, id: &I) -> bool {
        self.given.lent.is_marked() && self.focus() == Some(id)
    }

    /// Whether the focus has just gone somewhere that may be out of view, or was typed in there: it comes into view then.
    pub fn has_gone(&self) -> bool {
        self.given.lent.is_due()
    }

    /// Where the pointer is, if a control is under it, or a region around that. What lies over it, or covers it,
    /// keeps the pointer from it.
    pub fn pointer_on(&self, id: &I) -> Option<Point> {
        self.given.lent.pointer_on(id)
    }

    /// Where the pointer is.
    pub(crate) fn pointer(&self) -> Option<Point> {
        self.given.lent.pointer()
    }

    /// Where the pointer is, if it's in a box, whatever lies over that.
    pub(crate) fn pointer_in(&self, rect: Rect) -> Option<Point> {
        let shown = rect.cut(&self.clip);
        self.pointer().filter(|at| shown.contains(*at))
    }

    /// What is left of the frame's time.
    pub fn budget(&mut self) -> (Left<'_>, &mut dyn Backend) {
        (self.given.spending.left(), self.backend)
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
        let shown = field.rect.cut(&self.clip);
        let own = self.given.lent.in_field(id, shown, field.lines);
        let Field { text, .. } = field;
        let field = Field {
            text: &mut *text,
            ..field
        };
        let edited = self.backend.edit(node_id(id), field, own.doing());
        self.given.scene.show_field(id, edited, text);
    }

    /// The nearest place at or above a box where it covers no field that was shown so far, with this much space between
    /// them: what is told a person must not hide what they type. Where the window has no room above, it is under the lowest
    /// field that it would cover, and where there is none either, it stays.
    pub fn clear_of_fields(&self, rect: Rect, gap: f32) -> Rect {
        let fields = self.given.scene.fields();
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
        self.given.lent.wanted(list)
    }

    /// How much of the page's other controls a place would cover. Those in lists don't count: a link in a text has a
    /// line of the text above it and below.
    pub(crate) fn covers(&self, id: &I, place: Rect) -> f32 {
        self.given.lent.covers(self.given.scene, id, place)
    }

    /// The frame's number, and whether a tool is listening and knows nothing yet.
    pub(crate) fn listener(&self) -> (u64, Option<bool>) {
        self.given.lent.listener()
    }

    /// Adds a list's nodes to this frame's accessibility tree update.
    pub(crate) fn add_nodes(&mut self, list: &'static str, nodes: Vec<(NodeId, Node)>) {
        self.given.scene.add_nodes(list, nodes);
    }
}
