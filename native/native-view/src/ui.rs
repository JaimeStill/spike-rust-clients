//! What a component is shown with.

use super::budget::{Left, Spending};
use super::hint::Hint;
use super::popup::{OpenList, Popup};
use native_interaction::{Drawn, Landing, Lent, Over, Part, Room, Scene, Stroke, ToldIn};
use native_interface::aria::{Node, NodeId};
use native_interface::{Control, Key, node_id};
use native_surface::{Backend, Drag, Field, Job, Laid, Point, Rect, Style};
use std::hash::Hash;
use std::rc::Rc;

/// One frame, as a component sees it: what happened, where the focus is, and the backend to paint with.
pub struct Ui<'a, I> {
    /// Paints, and lays text out.
    pub backend: &'a mut dyn Backend,
    pub(crate) given: Given<'a, I>,
    clip: Rect,
}

/// What a frame is shown with, besides the backend: what can be asked, what is said of the frame, and what shows itself
/// over all of it.
pub(crate) struct Given<'a, I> {
    /// What can be asked.
    pub lent: Lent<'a, I>,
    /// The frame as it is shown so far.
    pub scene: &'a mut Scene<I>,
    pub(crate) above: &'a mut Above<I>,
    pub(crate) open: &'a mut Option<OpenList>,
    pub(crate) spending: &'a mut Spending,
}

/// How what lies over everything looks, as the frame's components say it, one of which is shown at most.
pub(crate) struct Above<I> {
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
    /// Begins to show a frame, or a part of one, on this backend.
    pub(crate) fn new(given: Given<'a, I>, backend: &'a mut dyn Backend) -> Self {
        Self {
            backend,
            clip: given.lent.window(),
            given,
        }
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

    /// Says where a part of a control is drawn that does what one of its keys does.
    pub fn place_key(&mut self, id: &I, rect: Rect, key: Key) {
        self.draw(id, rect, Part::Key(key), false);
    }

    /// Says where one of a choice's options is drawn, by its place among them.
    pub fn place_option(&mut self, id: &I, index: usize, rect: Rect) {
        self.draw(id, rect, Part::Option(index), false);
    }

    /// What a person did to a list that stands here, in order, or `None` where something covers it.
    pub(crate) fn strokes(&self, list: &str, rect: Rect) -> Option<Vec<Stroke>> {
        self.given.lent.strokes(list, rect, rect.cut(&self.clip))
    }

    /// Whether the pointer rests here, on a part of a list, and is for that.
    pub(crate) fn hovers(&self, list: &str, rect: Rect) -> bool {
        self.given.lent.hovers(list, rect.cut(&self.clip))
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
    pub(crate) fn place_in_list(&mut self, id: &I, rect: Rect, part: Part) {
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

    /// A control as the page declared it for this frame, without its commands. Those in lists aren't found. It is lent for the
    /// frame, and not from this, so a component goes on showing itself while it reads it.
    pub fn control(&self, id: &I) -> Option<&'a Control<()>> {
        self.given.lent.control(id)
    }

    /// What the page declared in a region for this frame, in its order, but for what is in lists: what a layout of that region
    /// is held to, and what it takes its texts from.
    pub fn inside(
        &self,
        region: &I,
    ) -> impl Iterator<Item = (&'a I, &'a Control<()>)> + use<'a, I> {
        self.given.lent.inside(region)
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&I> {
        self.given.lent.focus()
    }

    /// The stay of the focus where it is.
    pub(crate) fn landing(&self) -> Landing {
        self.given.lent.landing()
    }

    /// Whether a control is to be marked as the one with the keyboard.
    pub fn is_marked(&self, id: &I) -> bool {
        self.given.lent.is_marked(id)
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
    /// One that is [refused](native_interface::Control::refused) keeps its text, and nothing typed there shows. The program is still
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

    /// The nearest place at or above a box where it covers no field that was shown so far, nor any of `these`, with this
    /// much space between them: what is told a person must not hide what they type, nor what they press next. Where the
    /// window has no room above, it is under the lowest that it would cover. Where there is none either, it is clear of the
    /// fields alone, in the same way, and where even that can't be, it stays.
    pub fn clear_of_fields(&self, these: impl Fn(&I) -> bool, rect: Rect, gap: f32) -> Rect {
        let scene = &self.given.scene;
        let clear = |of: Vec<Rect>| self.clear_of(&of, rect, gap);
        clear(scene.fields_and(these))
            .or_else(|| clear(scene.fields_and(|_| false)))
            .unwrap_or(rect)
    }

    /// The nearest place at or above a box, or else below it, where it covers none of these and is within the window.
    fn clear_of(&self, these: &[Rect], rect: Rect, gap: f32) -> Option<Rect> {
        let covers = |own: &Rect| {
            let mut these = these.iter();
            let cut = |it: &&Rect| {
                let both = it.cut(own);
                both.width() > 0.0 && both.height() > 0.0
            };
            these.find(cut).copied()
        };
        let (window, high) = (self.window(), rect.height());
        let clear = |mut own: Rect, step: fn(&Rect, f32, f32) -> f32| {
            // Each step passes one of them, and comes back to none.
            for _ in 0..=these.len() {
                let Some(it) = covers(&own) else {
                    let is_held = own.top >= window.top && own.bottom <= window.bottom;
                    return is_held.then_some(own);
                };
                let top = step(&it, gap, high);
                own = Rect {
                    top,
                    bottom: top + high,
                    ..own
                };
            }
            None
        };
        let above = clear(rect, |it, gap, high| it.top - gap - high);
        above.or_else(|| clear(rect, |it, gap, _| it.bottom + gap))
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

    /// Whether a list is to tell a tool of all its rows anew, or `None` where no tool listens. `last` is when it last did.
    pub(crate) fn tells_anew(&self, last: &mut Option<ToldIn>) -> Option<bool> {
        self.given.lent.tells_anew(last)
    }

    /// Adds a list's nodes to this frame's accessibility tree update.
    pub(crate) fn add_nodes(&mut self, list: &'static str, nodes: Vec<(NodeId, Node)>) {
        self.given.scene.add_nodes(list, nodes);
    }
}
