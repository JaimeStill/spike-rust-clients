//! What a component is shown with.

use super::budget::{Left, Spending};
use super::hint::Hint;
use super::popup::{OpenList, Popup};
use native_interaction::{
    Drawn, Landing, Lent, Opened, Over, Part, Pressing, Room, Scene, Stroke, ToldIn, Track,
};
use native_interface::aria::{Node, NodeId};
use native_interface::{Control, Key, node_id};
use native_surface::{Backend, Drag, Field, Job, Laid, Point, Rect, Style};
use std::hash::Hash;
use std::rc::Rc;

/// How far out of every window something is that nobody sees.
const AWAY: f32 = 10_000.0;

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

    /// How many of the display's own pixels one unit has, for what has to fit them: a picture that was drawn for its place.
    pub fn scale(&self) -> f32 {
        self.backend.scale()
    }

    /// The time, in seconds, as the backend counts it: for what shows only after a while, such as a hint.
    pub fn time(&self) -> f64 {
        self.given.lent.time()
    }

    /// Whether a person presses, anywhere in the window, for what would move something to wait for the end of that.
    pub fn pressing(&self) -> Pressing {
        self.given.lent.pressing()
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

    /// Says where a slider is drawn, and where its thumb goes in that. A press anywhere in the box takes it, a finger's too,
    /// and the page doesn't scroll by that finger.
    pub fn place_slider(&mut self, id: &I, rect: Rect, track: Track) {
        if self.control(id).is_some_and(|it| it.refused.is_some()) {
            // A finger on what does nothing scrolls the page.
            self.place(id, rect);
            return;
        }
        self.place_handle(id, rect);
        self.given.scene.add_track(id.clone(), track);
    }

    /// The value of a slider while a person holds it, which is where the thumb is then, whatever the program says of it.
    pub fn slid(&self, id: &I) -> Option<f64> {
        self.given.lent.slid(id)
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

    /// What a person did to have what a list shows larger, in order: how many times, and where.
    pub fn zooms(&self, list: &str, rect: Rect) -> Vec<(f32, Point)> {
        let strokes = self.strokes(list, rect).unwrap_or_default();
        let zooms = strokes.into_iter().filter_map(|it| match it {
            Stroke::Zoom { by, at } => Some((by, at)),
            _ => None,
        });
        zooms.collect()
    }

    /// Says how much of what a list shows is out of view at its left and at its right.
    pub(crate) fn show_beside(&mut self, list: &'static str, beside: (f64, f64)) {
        self.given.scene.show_beside(list, beside);
    }

    /// Says where a list is shown, and how far it can be scrolled from there.
    pub(crate) fn show_room(&mut self, room: Room) {
        self.given.scene.show_room(room);
    }

    /// Says that the wheel turns a list here too, where the list isn't.
    pub(crate) fn lend_wheel(&mut self, list: &'static str, rect: Rect) {
        self.given.scene.lend_wheel(list, rect.cut(&self.clip));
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

    /// A select's open list, to say how it [looks](Self::options): its options as they were when it opened.
    pub fn opened(&self, id: &I) -> Option<Opened<'a, I>> {
        self.given.lent.opened().filter(|it| it.id == id)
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

    /// Whether a control takes a press as this frame shows it, which is how it is to look. It is asked once the control is
    /// [placed](Self::place): one whose press [can't be taken back](Control::is_final) has to have stood there, and what a frame
    /// says of it here is what the next press finds.
    pub fn takes_press(&mut self, id: &I) -> bool {
        self.given.lent.takes_press(id, self.given.scene)
    }

    /// The same of a [final](native_interface::Control::is_final) one, by what whoever painted it was told: not where nobody
    /// asked. It is for what looks on, as a test does, and asks nothing itself.
    pub fn is_told_ready(&self, id: &I) -> bool {
        self.given.scene.is_told_ready(id)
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

    /// Whether a person took the focus where it is, and hasn't seen it there yet.
    pub(crate) fn has_just_come(&self) -> bool {
        self.given.lent.has_just_come()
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

    /// Has `show` paint nothing, as what lies under a sheet over all of the window: what it places keeps its places, and nothing in it
    /// [shows](Self::shows), so that none of it asks for a frame.
    pub fn unseen<T>(&mut self, show: impl FnOnce(&mut Self) -> T) -> T {
        self.within(Rect::sized(Point::new(-AWAY, -AWAY), 0.0, 0.0), show)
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
        let own = self
            .given
            .lent
            .in_field(id, shown, (field.lines, field.is_short));
        let Field { text, .. } = field;
        let field = Field {
            text: &mut *text,
            ..field
        };
        let edited = self.backend.edit(node_id(id), field, own.doing());
        self.given.scene.show_field(id, edited, text);
    }

    /// The nearest place to a box where what is told in it covers nothing that a person can press or write in, of what was
    /// shown so far, with this much space between them where there is room: it must take no click that was meant for something
    /// else. It is moved up or down, and to a side of the window. Where there is no such place, it is the one that covers least:
    /// of the fields and the controls of `these` before all, then of the other controls, of the rows of lists, which a person
    /// can scroll from there, and of the regions of `these`. Where the last frame showed it, it stays for as long as no
    /// place is better.
    pub fn clear_of_controls(
        &self,
        id: &I,
        these: impl Fn(&I) -> bool,
        rect: Rect,
        gap: f32,
    ) -> Rect {
        let in_use = self.given.lent.in_use(self.given.scene, these);
        let (window, wide, high) = (self.window(), rect.width(), rect.height());
        let is_as_large =
            |it: &Rect| (it.width() - wide).abs() < 0.5 && (it.height() - high).abs() < 0.5;
        let is_within = |it: &Rect| it.right <= window.right && it.bottom <= window.bottom;
        let stood = self.given.lent.stood(id).filter(is_as_large);
        let rect = stood.filter(is_within).unwrap_or(rect);
        let beside = in_use.iter();
        let beside = beside.flat_map(|(it, _)| {
            // Where there is no room for the space, no more than keeps their edges apart.
            [gap, 1.0].map(|gap| [it.top - gap - high, it.bottom + gap])
        });
        let is_held = |top: &f32| *top >= window.top && top + high <= window.bottom;
        let tops = beside.flatten().filter(is_held).chain([rect.top]);
        let lefts = [rect.left, window.left + gap, window.right - gap - wide];
        let places = tops.flat_map(|top| {
            lefts.map(|left| Rect::sized(Point::new(left.max(window.left), top), wide, high))
        });
        let cost = |own: &Rect| {
            let mut covers = [0.0; 4];
            for (it, what) in &in_use {
                let both = it.cut(own);
                covers[*what as usize] += both.width().max(0.0) * both.height().max(0.0);
            }
            (
                covers,
                (own.left - rect.left).abs() + (own.top - rect.top).abs(),
            )
        };
        let places = places.map(|own| (cost(&own), own));
        let least = places
            .min_by(|(one, _), (two, _)| one.partial_cmp(two).unwrap_or(std::cmp::Ordering::Equal));
        least.map_or(rect, |(_, own)| own)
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
