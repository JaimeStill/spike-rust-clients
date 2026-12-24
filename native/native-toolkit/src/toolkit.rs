//! What outlives the frames: the focus, what was drawn where, and what an accessibility tool knows.

use crate::access::content_id;
use crate::adapter::Update;
use crate::control::{Entry, focus_node, option_id};
use crate::focus::Focus;
use crate::hint::{Hushed, Rested};
use crate::list::Room;
use crate::select::{self, Popup};
use crate::{
    Backend, Budget, Control, Event, Hint, Input, Page, Point, Rect, Stop, Ui, Wheel, node_id,
};
use native_controls::aria::{Action, Bounds, Node, NodeId, Role};
use native_controls::{Key, Kind, Modifiers, Place, Press, opens, route};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::Duration;

/// A program in a window.
pub trait App {
    /// What names a control.
    type Id: Clone + PartialEq + Hash;
    /// What a person can ask for.
    type Command: Clone;

    /// Called as each frame starts, before anything a person did is looked at.
    fn begin(&mut self, _input: &Input, _backend: &mut dyn Backend) {}
    /// The controls there are now. It's asked for several times a frame, so it must be quick.
    fn page(&self) -> Page<'_, Self::Id, Self::Command>;
    /// Does what was asked for. Nothing else does anything.
    fn run(&mut self, command: Self::Command, backend: &mut dyn Backend);
    /// Shows itself.
    fn show(&mut self, ui: &mut Ui<'_, Self::Id>);

    /// Does what a control's [`Page::on_focus`] asks as the focus lands on it: what [`run`](Self::run) does,
    /// unless it says otherwise. No person asked for it.
    fn landed(&mut self, command: Self::Command, backend: &mut dyn Backend) {
        self.run(command, backend);
    }
    /// What it asks of the toolkit since it was last asked, oldest first, each once: its outbox. The toolkit asks
    /// after each frame begins and after each command.
    fn events(&mut self) -> Vec<Effect<Self::Id>> {
        Vec::new()
    }
}

/// What a program asks of the toolkit.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect<I> {
    /// Moves the focus to a control, as the DOM's `focus()` does: at once where it can have it, and otherwise
    /// not at all. Nothing waits.
    Focus(I),
    /// Moves the focus back to what had it when a person left a view that now comes back, which stands as they left it:
    /// as [`Focus`](Self::Focus), but the view doesn't scroll to it, as the DOM's `focus({ preventScroll: true })`.
    Restore(I),
    /// Gives the focus back to what had it before it came to a control, by a person or by [`Focus`](Self::Focus), and the
    /// view doesn't scroll to it either. Where the focus is on another control by now, nothing is to be given back.
    Return {
        /// The control that is left.
        from: I,
        /// Where it goes if what had it is gone, as from any that is gone. Where this isn't there either, it stays.
        to: I,
    },
}

/// What had the focus as it went elsewhere, for giving it back.
struct Left<I> {
    id: Option<I>,
    /// The keyed regions around it.
    keys: Vec<(I, u64)>,
    /// Where the focus goes from it, should it be gone, and where it stood among the stops.
    fallbacks: Vec<I>,
    place: usize,
}

/// Where a control was drawn, and what a click there does.
pub(crate) struct Drawn<I> {
    pub id: I,
    /// Where it is, and how much of that shows.
    pub rect: Rect,
    pub shown: Rect,
    /// What of it this is.
    pub part: Part,
    /// Whether it follows a drag that begins there, or on something in it.
    pub drags: bool,
    /// Whether a finger drags it too, from the moment it touches, as the handles of a selection.
    pub handle: bool,
}

/// What of a control is drawn somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    /// All of it.
    Whole,
    /// What does as one of its keys.
    Key(Key),
    /// One of a choice's options, or of a select's in its open list.
    Option(usize),
    /// The open list of a select, around its options.
    List,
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

/// What the pointer does to a control that is shown with [`Ui::place_drag`], while its button is down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    /// The button went down.
    Began {
        /// Where.
        at: Point,
        /// Whether Shift is held.
        shift: bool,
        /// How many times it did in a row here, up to 3. A finger held still is a second time, which
        /// selects a word.
        count: u32,
        /// Whether it's a finger's.
        finger: bool,
    },
    /// The pointer moved.
    Moved(Point),
    /// The button went up.
    Ended(Point),
}

/// What the pointer, or a finger, went down on.
struct Pressed<I> {
    id: I,
    part: Part,
    at: Point,
    is_finger: bool,
}

/// A drag that goes on.
struct Held<I> {
    id: I,
    from: Point,
    /// Whether it's more than a click on something in the control.
    has_strayed: bool,
}

/// How far a finger can stray in a tap, and the pointer in a click on what can be dragged. Beyond that a finger
/// scrolls, and the pointer drags.
const STRAY: (f32, f32) = (8.0, 4.0);
/// How long after a press, and how near to it, another is one more of the same.
const AGAIN: (f64, f32) = (0.3, 6.0);
/// How long a finger stays still on what can be dragged for a long press, in seconds.
const LONG: f64 = 0.5;

/// How long a pause may be, in seconds, in the letters of one run of typing: longer than between the letters of a slow
/// typist. A person who waits for longer has a shortcut's key back.
const PAUSE: f64 = 0.75;
/// How long, in seconds after the last letter that a field took, those typed on without a pause are still meant for it. It
/// is the longest that a shortcut can be kept from a person who tries it again and again.
const ADRIFT: f64 = 3.0;

/// The letters that a person types in a run which began in a field, by when they came.
struct Run {
    /// The last that the field took.
    taken: f64,
    /// The last of all, one that was dropped among them.
    last: f64,
}

/// Controls, and lists.
type Reach<I> = (Vec<I>, Vec<&'static str>);

/// What outlives the frames: the focus, and what has been drawn and told.
///
/// The toolkit is the one owner of the focus, as the DOM is on the web. A program asks for it by
/// [`Effect::Focus`], and hears of it only by the command its page declares for a control as the focus lands there
/// ([`Page::on_focus`]); a press is routed from where it is. Nothing else keeps where it is.
pub struct Toolkit<I> {
    pub(crate) focus: Focus<I>,
    /// Where the program last heard the focus was, by its control's [`Page::on_focus`], with the generations of the
    /// regions around that.
    heard: Option<(I, Vec<(I, u64)>)>,
    /// Where it goes from the control that has it, should that go: as the page said in the last frame that had it.
    fallbacks: Vec<I>,
    /// The keyed regions around it then.
    keys: Vec<(I, u64)>,
    /// The layers that are open, each with what had the focus as it opened, and where that falls back to.
    layers: Vec<Layer<I>>,
    /// Where it stood among the stops, for when it's gone.
    place: usize,
    /// Whether the keyboard took it there, so that it's marked.
    pub(crate) is_marked: bool,
    /// Whether the last thing a person did was on the keyboard.
    is_by_keyboard: bool,
    /// Whether it has just gone somewhere that may be out of view, or was typed in there.
    pub(crate) has_gone: bool,
    /// What it last went to, by a person or the program, and from what.
    came: Option<(I, Left<I>)>,
    /// What was drawn last, the topmost last.
    pub(crate) drawn: Vec<Drawn<I>>,
    pressed: Option<Pressed<I>>,
    held: Option<Held<I>>,
    /// What a finger that stays still will select, where it went down, and when.
    long: Option<(I, Point, f64)>,
    /// What the frame's drags did, to which control.
    pub(crate) drags: Vec<(I, Drag)>,
    /// When and where the pointer last went down, and how often in a row.
    last: Option<(f64, Point, u32)>,
    /// What that was on, by its name then.
    named: Option<(I, String)>,
    /// The letter of the key that is down, where that was a command.
    spent: Option<char>,
    /// The run of typing that a person began in a field and hasn't ended.
    run: Option<Run>,
    /// The lists that a press or a turn of the wheel at the pointer is for, from the innermost out, or `None` where
    /// nothing is drawn.
    pub(crate) reached: Option<Vec<&'static str>>,
    /// How far each list could still be scrolled in the last frame, and in this one.
    pub(crate) room: (Vec<Room>, Vec<Room>),
    pub(crate) pointer: Option<Point>,
    /// What is under the pointer, with the regions around it, and the lists that it's in, or `None` where nothing
    /// is drawn. Something that is covered is nothing that a person can reach, so then both are empty.
    pub(crate) under: Option<Reach<I>>,
    /// The lists that are covered.
    pub(crate) covered: Vec<&'static str>,
    /// The lists that the last frame had no room for.
    pub(crate) cramped: Vec<&'static str>,
    pub(crate) budget: Budget,
    /// The frame's number, and how often a tool had asked for everything by the last.
    pub(crate) frame: u64,
    listener: Option<u64>,
    /// What the tool was last sent of each node.
    pub(crate) sent: HashMap<NodeId, Node>,
    /// What the frame's components told of themselves.
    pub(crate) nodes: Vec<(NodeId, Node)>,
    pub(crate) lists: HashSet<&'static str>,
    pub(crate) fields: HashSet<NodeId>,
    /// The fields of the last frame.
    pub(crate) known: HashSet<NodeId>,
    /// What the frame's fields say now, where a person has changed it.
    pub(crate) edits: Vec<(I, String)>,
    /// Whether what was typed moved the caret of the frame's field.
    pub(crate) has_caret_moved: bool,
    /// What an accessibility tool asked of nodes that aren't controls.
    pub(crate) asked: Vec<(Action, NodeId)>,
    /// What happened after something was typed, and waits until the field has it.
    later: Vec<Event>,
    /// The hints of the frame's controls, each with where its control stands, and the control that a person rests on.
    pub(crate) hints: Vec<(I, Rect, Hint)>,
    pub(crate) rested: Option<Rested<I>>,
    /// The controls whose hints Escape or a press has hidden, until the person leaves them.
    pub(crate) hushed: Vec<Hushed<I>>,
    /// How the open list looks, as the frame's component said.
    pub(crate) popup: Option<Popup<I>>,
    /// How far the keys turn lists in this frame, in order.
    pub(crate) turns: Vec<(&'static str, Turn)>,
    /// The frame's lists that have more than they show, each with how low a stop has to end for its reveal to show the
    /// list's end.
    pub(crate) ends: Vec<(&'static str, f32)>,
    /// The lists that show a region whose end Tab couldn't reach in the last frame, and which is a stop for that.
    pub(crate) unreached: Vec<&'static str>,
    /// Which of the frame's events the control with the focus got while it had it.
    pub(crate) own: usize,
    /// Whether Tab brought it the focus in this frame.
    pub(crate) is_tabbed: bool,
    /// The page's controls in this frame, but for those in lists, without their commands, and whether something
    /// covers them.
    pub(crate) controls: Vec<(I, Control<()>, bool)>,
}

impl<I> Default for Toolkit<I> {
    fn default() -> Self {
        Self {
            focus: Focus::default(),
            heard: None,
            fallbacks: Vec::new(),
            keys: Vec::new(),
            layers: Vec::new(),
            place: 0,
            is_marked: false,
            is_by_keyboard: false,
            has_gone: false,
            came: None,
            drawn: Vec::new(),
            pressed: None,
            held: None,
            long: None,
            drags: Vec::new(),
            last: None,
            named: None,
            spent: None,
            run: None,
            reached: None,
            room: (Vec::new(), Vec::new()),
            pointer: None,
            under: None,
            covered: Vec::new(),
            cramped: Vec::new(),
            budget: Budget::default(),
            frame: 0,
            listener: None,
            sent: HashMap::new(),
            nodes: Vec::new(),
            lists: HashSet::new(),
            fields: HashSet::new(),
            known: HashSet::new(),
            edits: Vec::new(),
            has_caret_moved: false,
            asked: Vec::new(),
            later: Vec::new(),
            hints: Vec::new(),
            rested: None,
            hushed: Vec::new(),
            popup: None,
            turns: Vec::new(),
            ends: Vec::new(),
            unreached: Vec::new(),
            own: 0,
            is_tabbed: false,
            controls: Vec::new(),
        }
    }
}

/// A layer that is open, and what to give the focus back to as it closes.
struct Layer<I> {
    id: I,
    key: u64,
    opener: Left<I>,
}

/// How often in a row the focus may move by what its control's command asked, before it stays where it is. What
/// the command of the last landing asks for then is dropped, not left for the next frame: a cycle of controls that
/// each ask for the next would otherwise move the focus in every frame without end, and a request would wait a frame,
/// which [`Effect::Focus`] says none does.
const HEARD: usize = 4;

/// What came of an event.
pub(crate) enum Outcome<I, C> {
    Nothing,
    Command(C),
    /// The focus goes somewhere, taken by the keyboard or not.
    Focus(I, bool),
}

/// The node that all others are in.
pub const ROOT: NodeId = NodeId(0);

impl<I> Toolkit<I> {
    /// Counts what each frame has for work that can wait by `budget`, from the next frame on.
    pub fn set_budget(&mut self, budget: Budget) {
        self.budget = budget;
    }
}

impl<I: Clone + PartialEq + Hash> Toolkit<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.focus.id()
    }

    /// The page as it is used: as `app` declares it, and with a stop at each region that scrolls and whose end no other
    /// stop reaches.
    fn page<'a, A: App<Id = I>>(&self, app: &'a A) -> Page<'a, I, A::Command> {
        let mut page = app.page();
        page.stop_at(&self.unreached);
        page
    }

    /// Finds the regions whose end no stop reaches, as the frame was drawn.
    fn find_unreached<A: App<Id = I>>(&mut self, app: &A, backend: &mut dyn Backend) {
        let ends = std::mem::take(&mut self.ends);
        let unreached = if ends.is_empty() {
            Vec::new()
        } else {
            let drawn = self.drawn.iter().map(|it| (&it.id, it.rect.bottom));
            app.page().unreached(&ends, drawn)
        };
        if unreached != self.unreached {
            self.unreached = unreached;
            backend.wake();
        }
    }

    /// Shows a frame of `app`: does what a person asked for, in order, and draws what came of it.
    ///
    /// A field takes what was typed while it's shown, so what comes after that and means something outside of
    /// it waits for the next frame, such as the Enter that sends the text.
    pub fn frame<A: App<Id = I>>(
        &mut self,
        app: &mut A,
        mut input: Input,
        backend: &mut dyn Backend,
    ) {
        input.events.splice(0..0, std::mem::take(&mut self.later));
        self.budget.start_frame();
        self.frame += 1;
        self.asked.clear();
        self.drags.clear();
        self.turns.clear();
        app.begin(&input, backend);
        self.keep_focus(app, backend);
        (self.own, self.is_tabbed) = (0, false);
        let mut is_typed = false;
        let mut dropped = Vec::new();
        // Each event finds the program as the one before left it.
        for (index, event) in input.events.iter().enumerate() {
            if is_typed && ends_typing(event) {
                self.later = input.events.split_off(index);
                backend.wake();
                break;
            }
            if matches!(event, Event::Tab { .. }) {
                // It chooses what is active in an open list, and goes on from there.
                let chosen = self.choose_active(&self.page(app));
                if let Some(command) = chosen {
                    app.run(command, backend);
                    self.keep_focus(app, backend);
                }
            }
            let page = self.page(app);
            let is_in_field = self.is_in_field(&page);
            let is_text = is_in_field && self.is_line_begun(event, &page);
            if self.is_spent(event) || self.is_adrift(event, input.time, (is_in_field, is_text)) {
                dropped.push(index);
                continue;
            }
            // One press hides the hint and does what it does without one, as in a browser.
            let escape = Press::from(Key::Escape);
            if matches!(event, Event::Key(press) if *press == escape) {
                self.hush();
            }
            if let Event::Key(press) = event
                && is_press(press)
                && let Some(id) = self.focus.id().cloned()
            {
                self.hush_at(id);
            }
            let before = self.focus.id().cloned();
            self.is_by_keyboard = match event {
                Event::Key(_) | Event::Tab { .. } | Event::Asked(..) => true,
                Event::Travel { by_key, .. } => *by_key,
                Event::Down { .. } => false,
                _ => self.is_by_keyboard,
            };
            if let Event::Key(press) = event {
                self.is_marked |= shows_focus(press);
            }
            let is_for_field = matches!(event, Event::Text(_) | Event::Own(_));
            is_typed |= is_for_field && is_in_field;
            let outcome = self.take(event, input.time, &page);
            drop(page);
            match outcome {
                Outcome::Nothing => continue,
                Outcome::Command(command) => {
                    self.spent = letter(event).or(self.spent);
                    app.run(command, backend);
                }
                Outcome::Focus(id, by_keyboard) => self.go(id, by_keyboard),
            }
            self.keep_focus(app, backend);
            if self.focus.id() != before.as_ref() {
                self.own = index + 1;
                self.is_tabbed = matches!(event, Event::Tab { .. });
            }
        }
        for index in dropped.into_iter().rev() {
            input.events.remove(index);
            self.own -= usize::from(index < self.own);
        }
        if !input.held && self.later.is_empty() {
            // It ended where we weren't told.
            self.let_go(None);
        }
        self.hold_long(input.time, backend);
        let page = self.page(app);
        if self.held.as_ref().is_some_and(|held| page.covers(&held.id)) {
            self.let_go(None);
        }
        self.covered = page.covered_lists();
        self.controls = page.plain();
        self.under = self.reach(&page);
        if input.wheel != Wheel::default() {
            let lists = self.under.as_ref().map(|(_, lists)| lists.clone());
            self.reached = lists.map(|lists| self.at_pointer(lists));
            if self.focus.list().is_some() {
                // As in a browser, the page keeps still beneath an open list, wherever the pointer is.
                self.reached
                    .get_or_insert_default()
                    .retain(|it| *it == select::LIST);
            }
        }
        self.settle_list(&page);
        drop(page);
        self.drawn.clear();
        self.cramped.clear();
        self.room.0 = std::mem::take(&mut self.room.1);
        let mut ui = Ui::new(self, &input, backend);
        app.show(&mut ui);
        ui.show_over();
        if self.close_unseen() {
            backend.wake();
        }
        self.has_gone = false;
        self.find_unreached(app, backend);
        // A tool is told of the page that was drawn, before what was typed is run, which may bring another: a dialog that an
        // answer closes there has its field drawn already, and nothing that the field would be in. What comes of it is
        // drawn and told in the next frame.
        let page = self.page(app);
        self.update(&page, &input, backend);
        drop(page);
        let edits = std::mem::take(&mut self.edits);
        let is_edited = !edits.is_empty();
        for (id, text) in edits {
            let write = app.page().write;
            if let Some(command) = write.and_then(|write| write(&id, text)) {
                app.run(command, backend);
            }
            // Others may look otherwise for it, and so does the field where the text wasn't taken.
            backend.wake();
        }
        if is_edited {
            // What was written may ask for the focus; it moves in the next frame, which the wake above brings.
            self.keep_focus(app, backend);
        }
        if std::mem::take(&mut self.has_caret_moved) || is_edited {
            // The field that is written in, or whose caret a key moves, comes into view in the next frame, as in a
            // browser, wherever it was scrolled to.
            self.has_gone = true;
            backend.wake();
        }
        let page = self.page(app);
        if self.reach(&page) != self.under {
            // Something else has come under the pointer, and shows it in the next frame.
            backend.wake();
        }
    }

    /// Whether an event is what a key types that has just been a command. The command may have moved the focus to a
    /// field, and the letter isn't for that, however long the key is held.
    fn is_spent(&mut self, event: &Event) -> bool {
        match event {
            Event::Text(text) => {
                let mut letters = text.chars();
                self.spent.is_some() && letters.next() == self.spent && letters.next().is_none()
            }
            // A backend's own key says nothing of what it types.
            Event::Own(_) => false,
            Event::Key(press) if press.repeated => false,
            _ => {
                self.spent = None;
                false
            }
        }
    }

    /// Whether an event is of a run of typing whose field has gone from under the person, as when an answer closes its
    /// dialog. It was meant for that field, so it is no shortcut, and presses nothing that has the focus now. Where the
    /// focus has come to another field, the letters are typed there.
    ///
    /// The run ends by a [`PAUSE`], by a press, and by any key that types nothing, and is over in any case once it has gone
    /// on [`ADRIFT`] of its field. It is timed by the frames that its letters come in.
    ///
    /// The Enter that sends what was written is its last, as it says that a person is done: where the field goes before
    /// they type anything more, the next key is what it is anywhere, a shortcut or a press, as in a browser. Only a letter
    /// that the field still took after that Enter begins another run. One that `is_text` there is as any letter.
    fn is_adrift(
        &mut self,
        event: &Event,
        time: f64,
        (is_in_field, is_text): (bool, bool),
    ) -> bool {
        let is_enter = matches!(event, Event::Key(press) if *press == Press::from(Key::Enter));
        let is_letter = is_text || matches!(event, Event::Text(_)) || letter(event).is_some();
        match event {
            Event::Text(_) | Event::Key(_) if is_letter || is_enter => {
                let run = self.run.take();
                let run = run.filter(|it| time - it.last <= PAUSE && time - it.taken <= ADRIFT);
                let taken = if is_in_field {
                    Some(time)
                } else {
                    run.as_ref().map(|it| it.taken)
                };
                let next = taken.map(|taken| Run { taken, last: time });
                self.run = next.filter(|_| is_letter);
                run.is_some() && !is_in_field
            }
            Event::Key(_)
            | Event::Tab { .. }
            | Event::Travel { .. }
            | Event::Down { .. }
            | Event::Asked(..) => {
                self.run = None;
                false
            }
            // A backend's own key says nothing of what it types, and where the pointer rests is another matter.
            _ => false,
        }
    }

    /// Whether there is room on the screen for a control. What is only scrolled out of view has some.
    fn has_room<C: Clone>(&self, page: &Page<'_, I, C>, id: &I) -> bool {
        let (_, lists) = page.reach(id);
        if lists.is_empty() {
            let mut own = self.drawn.iter().filter(|it| it.id == *id).peekable();
            let shows = |it: &Drawn<I>| it.shown.width() >= 1.0 && it.shown.height() >= 1.0;
            own.peek().is_none() || own.any(shows)
        } else {
            !lists.iter().any(|list| self.cramped.contains(list))
        }
    }

    /// Whether a press would do something to a control of which nothing shows where it scrolls, so that nobody could see what.
    /// A browser does it all the same. It holds until a frame has drawn the control, for a key held down as well. Not where
    /// the focus came in this very frame, as by the Tab before the press, which the person meant to go together;
    /// not in a field, which what is typed brings; and not for a control that has no room to show at all.
    fn is_unseen<C: Clone>(&self, page: &Page<'_, I, C>, id: &I, press: &Press) -> bool {
        let Some(control) = page.find(id).filter(|it| !it.kind.takes_text()) else {
            return false;
        };
        let first = Press {
            repeated: false,
            ..*press
        };
        let is_moving = control.kind.moves_on(press.key);
        // One whose list is open was shown as it opened, or the focus had just come to it.
        let is_select = matches!(control.kind, Kind::Select { .. }) && self.focus.list().is_none();
        let place = Place {
            kind: control.kind,
            leave: None,
            hears_shortcuts: false,
        };
        let shows =
            |it: &Drawn<I>| it.id == *id && it.shown.width() >= 1.0 && it.shown.height() >= 1.0;
        let has_come = self.has_gone && self.own > 0;
        !has_come
            && !is_moving
            && control.refused.is_none()
            && ((is_select && opens(&first)) || route(&first, &place, &[]).is_some())
            && !page.reach(id).1.is_empty()
            && self.has_room(page, id)
            && !self.drawn.iter().any(shows)
    }

    /// Where Tab goes from a control: to the next for which there is room.
    fn next<C: Clone>(&self, page: &Page<'_, I, C>, from: &I, back: bool) -> Option<I> {
        let mut next = page.next(from, back)?;
        for _ in 0..page.stops() {
            if self.has_room(page, &next) {
                return Some(next);
            }
            next = page.next(&next, back)?;
        }
        None
    }

    /// What the pointer reaches of what was drawn last.
    fn reach<C: Clone>(&self, page: &Page<'_, I, C>) -> Option<Reach<I>> {
        self.reach_at(self.pointer?, page)
    }

    fn reach_at<C: Clone>(&self, at: Point, page: &Page<'_, I, C>) -> Option<Reach<I>> {
        let hit = self.hit(at)?;
        if let Some(list) = self.list_at(hit) {
            return Some((Vec::new(), vec![list]));
        }
        if page.covers(&hit.id) {
            return Some(Reach::default());
        }
        let (mut around, lists) = page.reach(&hit.id);
        if !around.contains(&hit.id) {
            around.push(hit.id.clone());
        }
        Some((around, lists))
    }

    /// Those of `lists` that the pointer is over, as each was drawn last. One that wasn't yet is kept.
    fn at_pointer(&self, mut lists: Vec<&'static str>) -> Vec<&'static str> {
        lists.retain(|list| {
            let room = self.room.1.iter().find(|it| it.list == *list);
            room.is_none_or(|it| self.pointer.is_some_and(|at| it.rect.contains(at)))
        });
        lists
    }

    fn is_in_field<C: Clone>(&self, page: &Page<'_, I, C>) -> bool {
        let control = self.focus.id().and_then(|id| page.find(id));
        control.is_some_and(|control| control.kind.takes_text())
    }

    /// Whether an event is an Enter that is text to the field with the focus: it [begins a line](begins_line) there.
    fn is_line_begun<C: Clone>(&self, event: &Event, page: &Page<'_, I, C>) -> bool {
        let control = self.focus.id().and_then(|id| page.find(id));
        begins_line(event) && control.is_some_and(|it| matches!(it.kind, Kind::Lines))
    }

    pub(crate) fn go(&mut self, id: I, by_keyboard: bool) {
        self.leave_for(&id);
        self.set_focus(Some(id));
        self.is_marked = by_keyboard;
        self.has_gone = by_keyboard;
        self.keys.clear();
    }

    /// Every change of the focus goes this way, and takes an open list with it.
    fn set_focus(&mut self, id: Option<I>) {
        let closed = self.focus.go(id);
        self.undraw_list(closed);
    }

    /// What has the focus now, as it is left.
    fn left(&self) -> Left<I> {
        Left {
            id: self.focus.id().cloned(),
            keys: self.keys.clone(),
            fallbacks: self.fallbacks.clone(),
            place: self.place,
        }
    }

    /// Notes what has the focus as it goes to another control.
    fn leave_for(&mut self, id: &I) {
        if self.focus.id() != Some(id) {
            self.came = Some((id.clone(), self.left()));
        }
    }

    /// Gives the focus back to the very control that had it, and leaves everything where it is scrolled: nobody moved it.
    /// Where that control is gone, [`fall_back`](Self::fall_back) finds where it goes, as from any that is gone.
    fn give_back<C: Clone>(&mut self, page: &Page<'_, I, C>, left: Left<I>) {
        let is_there = |id: &I| page.place(id).is_some() && page.has_keys(&left.keys);
        if let Some(id) = left.id.filter(is_there) {
            self.send(id, true);
        } else {
            self.set_focus(None);
            self.fallbacks = left.fallbacks;
            self.place = left.place;
        }
    }

    /// Gives the focus back from the control that has it to what had it before, or else has it go `to` another.
    fn go_back<C: Clone>(&mut self, page: &Page<'_, I, C>, from: &I, to: I) {
        let came = self.came.take().filter(|(own, _)| own == from);
        let mut left = came.map_or_else(|| self.left(), |(_, left)| left);
        // Not to where it is, which it was asked to leave.
        left.id = left.id.filter(|own| own != from);
        let has_former = left.id.as_ref().is_some_and(|id| page.place(id).is_some());
        if has_former || page.place(&to).is_some() {
            left.fallbacks = vec![to];
            self.give_back(page, left);
        }
    }

    /// Moves the focus where the program or a layer sends it, which may be out of view. One that `is_back` is given back,
    /// and nobody moved it: it leaves everything where it was scrolled, as a browser does when it closes a dialog.
    fn send(&mut self, id: I, is_back: bool) {
        self.set_focus(Some(id));
        self.is_marked = self.is_by_keyboard;
        self.has_gone = !is_back;
        self.keys.clear();
    }

    /// Keeps the focus on what can have it: goes where a layer that opens or closes, or the program, sends it, and
    /// from a control that is gone or covered to its fallback, then tells the program where it landed by the command
    /// that control declares, which may send it on.
    fn keep_focus<A: App<Id = I>>(&mut self, app: &mut A, backend: &mut dyn Backend) {
        for _ in 0..HEARD {
            let asked = app.events();
            let page = self.page(app);
            self.follow_layers(&page);
            for effect in asked {
                let (id, is_back) = match effect {
                    Effect::Focus(id) => (id, false),
                    Effect::Restore(id) => (id, true),
                    Effect::Return { from, to } => {
                        if self.focus.id() == Some(&from) {
                            self.go_back(&page, &from, to);
                        }
                        continue;
                    }
                };
                // As the DOM's `focus()`, it does nothing on what has the focus already, nor brings it into view. One
                // in a region of a new generation is another control by the same name.
                let has_it = self.focus.id() == Some(&id) && page.has_keys(&self.keys);
                if !has_it && page.place(&id).is_some() {
                    self.leave_for(&id);
                    self.send(id, is_back);
                }
            }
            self.fall_back(&page);
            // One by the same name in a region of a new generation is another control, so the focus lands there anew.
            let at = self.focus.id().cloned().zip(Some(self.keys.clone()));
            let has_landed = self.heard != at;
            self.heard = at;
            let landed = self.focus.id().filter(|_| has_landed);
            let command = landed.and_then(|id| page.on_focus.and_then(|on| on(id)));
            drop(page);
            let Some(command) = command else {
                return;
            };
            app.landed(command, backend);
        }
        // What the last landing asked for is dropped, as `HEARD` says.
        app.events();
    }

    /// Takes the focus into each layer that has opened, and back out of each that has closed.
    fn follow_layers<C: Clone>(&mut self, page: &Page<'_, I, C>) {
        let kept = self.layers.iter().zip(&page.layers);
        let kept = kept
            .take_while(|(layer, (id, key, _))| layer.id == *id && layer.key == *key)
            .count();
        let mut closed = self.layers.split_off(kept).into_iter();
        let outermost = closed.next();
        let mut gives_back = outermost.map(|it| it.opener);
        for (id, key, first) in &page.layers[kept..] {
            // A layer that takes another's place gives the focus back where that one would have.
            let opener = gives_back.take().unwrap_or_else(|| self.left());
            self.layers.push(Layer {
                id: id.clone(),
                key: *key,
                opener,
            });
            if let Some(first) = first.as_ref().and_then(|first| page.resolve(first)) {
                // What had the focus is another control, even of the same id: it is under the layer, or gone with another.
                self.set_focus(None);
                self.send(first, false);
            }
        }
        let is_lost = self.focus.id().is_none_or(|id| page.place(id).is_none());
        if let Some(left) = gives_back.filter(|_| is_lost) {
            self.give_back(page, left);
        }
    }

    /// Moves the focus from a control that is gone or covered to its fallback, else to the first control of the
    /// top layer, else to the one that now stands where it did; and notes where it would fall back to from here.
    fn fall_back<C: Clone>(&mut self, page: &Page<'_, I, C>) {
        let is_kept = |id: &I| page.place(id).is_some() && page.has_keys(&self.keys);
        if !self.focus.id().is_some_and(is_kept) {
            let fallbacks = self.fallbacks.iter().find_map(|id| page.resolve(id));
            let first = || {
                let top = self.layers.last()?;
                let (.., first) = page
                    .layers
                    .iter()
                    .find(|(id, key, _)| *id == top.id && *key == top.key)?;
                page.resolve(first.as_ref()?)
            };
            let nearest = || page.stop(self.place.min(page.stops().saturating_sub(1)));
            let found = fallbacks.or_else(first).or_else(nearest);
            if found.is_some() {
                // Only a key goes looking for where the focus went: a tap that took its control away leaves the view.
                self.has_gone = self.is_by_keyboard;
                self.is_marked = self.is_by_keyboard;
            }
            // Another control, even of the same id: its region is of a new generation then.
            self.set_focus(None);
            self.set_focus(found);
        }
        self.keep_select(page);
        let Some(focus) = self.focus.id() else {
            return;
        };
        if let Some(place) = page.place(focus) {
            self.place = place;
        }
        self.fallbacks = page
            .fallback
            .map(|fallback| fallback(focus))
            .unwrap_or_default();
        self.keys = page.keys_of(focus);
    }

    fn take<C: Clone>(&mut self, event: &Event, now: f64, page: &Page<'_, I, C>) -> Outcome<I, C> {
        let found = match *event {
            Event::Key(press) => {
                let id = self.focus.id().cloned();
                if let Some(id) = id.as_ref().filter(|id| self.is_unseen(page, id, &press)) {
                    // As if the focus came there now: it comes into view, and the next press is for what the person sees.
                    return Outcome::Focus(id.clone(), true);
                }
                if let Some(own) = self.press_select(&press, now, page) {
                    return own;
                }
                let command = id.as_ref().and_then(|id| press_at(page, id, &press));
                if command.is_none() {
                    let turn = id.and_then(|id| turn_of(page, &id, &press));
                    self.turns.extend(turn);
                }
                command.map(Outcome::Command)
            }
            Event::Tab { back } => {
                let id = self.focus.id();
                let next = id.and_then(|id| self.next(page, id, back));
                next.map(|id| Outcome::Focus(id, true))
            }
            Event::Travel { back, .. } => {
                self.close_select();
                let command = if back { &page.back } else { &page.forward };
                command.clone().map(Outcome::Command)
            }
            Event::Moved(at) => {
                if self.pointer != Some(at) {
                    self.point_at_option(at, page);
                }
                self.pointer = Some(at);
                if let Some(held) = &mut self.held {
                    held.has_strayed |= away(at, held.from) > STRAY.1;
                    if held.has_strayed {
                        self.pressed = None;
                        self.drags.push((held.id.clone(), Drag::Moved(at)));
                    }
                }
                let strays = |it: &Pressed<I>| it.is_finger && away(at, it.at) > STRAY.0;
                self.pressed = self.pressed.take().filter(|it| !strays(it));
                None
            }
            Event::Left => {
                self.pointer = None;
                None
            }
            Event::Lost => {
                self.let_go(None);
                self.pressed = None;
                self.close_select();
                None
            }
            Event::Down { at, touch, shift } => self.press(at, (touch, shift), now, page),
            Event::Up(at) => {
                self.pointer = Some(at);
                self.let_go(Some(at));
                let pressed = self.pressed.take().filter(|pressed| {
                    let hit = self.hit(at);
                    hit.is_some_and(|hit| hit.id == pressed.id && hit.part == pressed.part)
                });
                let on = pressed.as_ref().and_then(|it| page.find(&it.id));
                if let (Some(Pressed { id, part, .. }), Some(control)) = (&pressed, &on)
                    && matches!(control.kind, Kind::Select { .. })
                {
                    let command = self.release_on_select(id, *part, control);
                    return command.map_or(Outcome::Nothing, Outcome::Command);
                }
                pressed
                    .and_then(|Pressed { id, part, .. }| match part {
                        Part::List => None,
                        Part::Whole => click(page.find(&id)?),
                        Part::Key(key) => press_at(page, &id, &Press::from(key)),
                        Part::Option(index) => {
                            let control = page.find(&id)?;
                            let picked = control.kind.pick(index);
                            picked.filter(|_| control.refused.is_none()).cloned()
                        }
                    })
                    .map(Outcome::Command)
            }
            Event::Asked(action, node) => self.ask(action, node, page),
            Event::Files(ref files) => {
                let on = files.at().map(|at| self.reach_at(at, page));
                let on = on.map(|on| on.unwrap_or_default().0);
                let take = page.files;
                take.and_then(|take| take(files, on.as_deref()))
                    .map(Outcome::Command)
            }
            // The field takes them when it's shown.
            Event::Text(_) | Event::Own(_) => None,
        };
        found.unwrap_or(Outcome::Nothing)
    }

    /// Decides all that a press is for: what is drawn on top there, and of what that is in, the control that
    /// follows a drag and the lists that scroll. What is drawn beneath and isn't around it gets nothing.
    fn press<C: Clone>(
        &mut self,
        at: Point,
        (is_finger, shift): (bool, bool),
        now: f64,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        self.pointer = Some(at);
        // The one before ended where we weren't told.
        self.let_go(None);
        self.pressed = None;
        let last = self
            .last
            .filter(|(then, before, _)| now - then <= AGAIN.0 && away(at, *before) <= AGAIN.1);
        let count = last.map_or(1, |(.., count)| count % 3 + 1);
        self.last = Some((now, at, count));
        let (around, lists) = self.reach(page).unzip();
        self.reached = lists.map(|lists| self.at_pointer(lists));
        let hit = self.hit(at).filter(|hit| !page.covers(&hit.id));
        let hit = hit.map(|hit| (hit.id.clone(), hit.part));
        if self.press_on_list(hit.as_ref().map(|(id, part)| (id, *part))) {
            let (id, part) = hit?;
            // On the select itself, it has closed the list, and doesn't open it again.
            self.pressed = matches!(part, Part::Option(_)).then(|| Pressed {
                id: id.clone(),
                part,
                at,
                is_finger,
            });
            return Some(Outcome::Focus(id, false));
        }
        let (id, part) = hit?;
        self.hush_at(id.clone());
        let around = around.unwrap_or_default();
        let under = |it: &&Drawn<I>| it.drags && it.shown.contains(at) && around.contains(&it.id);
        let mut drawn = self.drawn.iter().rev().filter(under);
        let drags = drawn.clone().find(|it| !is_finger || it.handle);
        // A finger that stays still on what isn't a handle selects there.
        let long = drawn.find(|_| is_finger && drags.is_none());
        self.long = long.map(|it| (it.id.clone(), at, now));
        // With Shift, and the second time in a row, it's a drag's alone.
        let mut is_click = drags.is_none() || !shift && count == 1;
        let control = page.find(&id);
        let was = self.named.take().filter(|(it, _)| count > 1 && *it == id);
        if let (Some((_, was)), Some(control)) = (&was, &control) {
            // The press before this one started that. Every other click is for what is under it then, the next one too: who
            // presses on has seen it.
            is_click &= !control.is_stop || *was == control.name;
        }
        self.named = control.map(|control| (id.clone(), control.name));
        self.held = drags.map(|it| Held {
            id: it.id.clone(),
            from: at,
            has_strayed: !is_click || it.id == id,
        });
        if let Some(held) = &self.held {
            let began = Drag::Began {
                at,
                shift,
                count,
                finger: is_finger,
            };
            self.drags.push((held.id.clone(), began));
        }
        self.pressed = is_click.then(|| Pressed {
            id: id.clone(),
            part,
            at,
            is_finger,
        });
        let takes_focus = page.find(&id).is_some_and(|it| it.takes_focus());
        takes_focus.then(|| Outcome::Focus(id, false))
    }

    /// Selects by a finger that has stayed still long enough where it went down, or wakes when it will have.
    fn hold_long(&mut self, now: f64, backend: &mut dyn Backend) {
        if self.pressed.as_ref().is_none_or(|it| !it.is_finger) {
            self.long = None;
        }
        let Some((id, at, since)) = self.long.take() else {
            return;
        };
        if now - since < LONG {
            backend.wake_after(Duration::from_secs_f64(LONG - (now - since)));
            self.long = Some((id, at, since));
            return;
        }
        // It's no tap any more.
        self.pressed = None;
        let began = Drag::Began {
            at,
            shift: false,
            count: 2,
            finger: true,
        };
        self.drags.push((id.clone(), began));
        self.drags.push((id, Drag::Ended(at)));
    }

    /// Whether a drag goes on, so that a finger doesn't scroll as well.
    pub(crate) fn is_dragged(&self) -> bool {
        self.held.is_some()
    }

    /// Ends a drag, at a place or where it was last.
    fn let_go(&mut self, at: Option<Point>) {
        if let Some(held) = self.held.take() {
            let at = at.or(self.pointer).filter(|_| held.has_strayed);
            let ended = Drag::Ended(at.unwrap_or(held.from));
            self.drags.push((held.id, ended));
        }
    }

    fn ask<C: Clone>(
        &mut self,
        action: Action,
        node: NodeId,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        if let Some(own) = self.ask_select(action, node, page) {
            return Some(own);
        }
        let key = match action {
            Action::Expand => Some(Key::Right),
            Action::Collapse => Some(Key::Left),
            _ => None,
        };
        if action == Action::Click
            && let Some(command) = page.picked(node)
        {
            return Some(Outcome::Command(command));
        }
        let id = page.named(node);
        if id.as_ref().is_some_and(|id| page.covers(id)) {
            return None;
        }
        match (action, id) {
            (Action::Focus, Some(id)) => Some(Outcome::Focus(id, true)),
            (Action::Click, Some(id)) => click(page.find(&id)?).map(Outcome::Command),
            (_, Some(id)) if key.is_some() => {
                press_at(page, &id, &Press::from(key?)).map(Outcome::Command)
            }
            _ => {
                self.asked.push((action, node));
                None
            }
        }
    }

    /// What is drawn at a place, on top.
    pub(crate) fn hit(&self, at: Point) -> Option<&Drawn<I>> {
        let mut drawn = self.drawn.iter().rev();
        drawn.find(|it| it.shown.contains(at))
    }

    /// Whether an accessibility tool is listening, and whether it knows nothing yet.
    pub(crate) fn listener(&self, input: &Input) -> Option<bool> {
        input.listener.map(|_| input.listener != self.listener)
    }

    /// Sends an accessibility tool the tree update: every control, drawn or not, and the nodes the components
    /// described, where they have changed since it was last sent them.
    ///
    /// A tool tells of a live region as that comes or changes, and of nothing that is in the first tree it is given. So, as
    /// ARIA has a page do it, the first tree has each live region empty, and the frame after it what is said there.
    fn update<C: Clone>(
        &mut self,
        page: &Page<'_, I, C>,
        input: &Input,
        backend: &mut dyn Backend,
    ) {
        let is_new = self.listener(input);
        self.listener = input.listener;
        let mut nodes = std::mem::take(&mut self.nodes);
        let lists = std::mem::take(&mut self.lists);
        let fields = std::mem::take(&mut self.fields);
        self.known.clone_from(&fields);
        let Some(is_new) = is_new else {
            return;
        };
        if is_new {
            self.sent.clear();
        }
        // A tool's library ends the program over a node in two places, and names may come from a service.
        let mut seen = HashSet::from([ROOT]);
        let mut window = Node::new(Role::Window);
        if !page.title.is_empty() {
            window.label = Some(page.title.clone());
        }
        let mut open = vec![(ROOT, window, Vec::new(), true)];
        // Whether each open node, or one around it, is hidden: only the outermost is marked.
        let mut hiding = vec![false];
        let mut there = HashSet::new();
        let mut has_more = false;
        let mut add = |id, mut node: Node| {
            there.insert(id);
            if is_new && node.role.live().is_some() && node.label.take().is_some() {
                has_more = true;
            }
            if self.sent.get(&id) != Some(&node) {
                self.sent.insert(id, node.clone());
                nodes.push((id, node));
            }
        };
        // Ends the region that began last: it is told with what is in it, where it was first told here; otherwise
        // what is in it goes to the region around it.
        let shut = |open: &mut Vec<(NodeId, Node, Vec<NodeId>, bool)>,
                    add: &mut dyn FnMut(NodeId, Node)| {
            let Some((id, mut node, children, is_first)) = open.pop() else {
                return;
            };
            // The backend tells of a field itself, with the text in it, even where the field is a region.
            if is_first && !fields.contains(&id) {
                node.children = children;
                add(id, node);
            } else if let Some((_, _, around, _)) = open.last_mut() {
                around.extend(children);
            }
        };
        let mut focus = None;
        for entry in page.entries() {
            let Some((_, _, around, _)) = open.last_mut() else {
                break;
            };
            let is_hidden = hiding.last().copied().unwrap_or_default();
            match entry {
                Entry::Open(id, control) => {
                    let is_first = seen.insert(node_id(id));
                    if is_first {
                        around.push(node_id(id));
                    }
                    let mut node = node_of(&self.drawn, id, control);
                    beneath(page, id, &mut node, is_hidden);
                    hiding.push(is_hidden || node.hidden);
                    open.push((node_id(id), node, Vec::new(), is_first));
                }
                Entry::One(id, _) if !seen.insert(node_id(id)) => {}
                Entry::One(id, control) => {
                    around.push(node_id(id));
                    let mut node = node_of(&self.drawn, id, control);
                    beneath(page, id, &mut node, is_hidden);
                    let mut inside = Vec::new();
                    for (option, node) in options(&self.drawn, id, control) {
                        inside.push(option);
                        add(option, node);
                    }
                    let is_open = self.focus.list_of(id).is_some();
                    if is_open {
                        node.expanded = Some(true);
                        node.actions.retain(|it| *it != Action::Expand);
                        node.actions.push(Action::Collapse);
                    }
                    let list = select::told(&self.drawn, id, control, is_open);
                    inside.extend(list.first().map(|(list, _)| *list));
                    for (part, node) in list {
                        add(part, node);
                    }
                    // A control alone is a region with only its options in it, so that one place tells it.
                    open.push((node_id(id), node, inside, true));
                    shut(&mut open, &mut add);
                }
                Entry::List(list, many) => {
                    if lists.contains(list) {
                        around.push(content_id(list));
                        // The rows at a tree's top are a set too, whose size a tool reads from the tree.
                        let top =
                            (many.nests() && many.count() > 0).then(|| many.control(0).branch);
                        if let Some((_, node, ..)) = open.last_mut()
                            && node.role == Role::Tree
                            && let Some(Some(first)) = top
                        {
                            node.size = Some(first.siblings);
                        }
                    } else if self.focus.id().is_some_and(|id| many.index(id).is_some()) {
                        // It isn't there to be read.
                        focus = Some(ROOT);
                    }
                }
                Entry::Close => {
                    if open.len() > 1 {
                        hiding.pop();
                        shut(&mut open, &mut add);
                    }
                }
            }
        }
        while !open.is_empty() {
            shut(&mut open, &mut add);
        }
        if has_more {
            backend.wake();
        }
        // What is gone is told anew if it comes back, since a tool has forgotten it.
        self.sent.retain(|id, _| there.contains(id));
        let focused = self.focus.id();
        let focused = focused.map(|id| focus_node(id, page.find(id).as_ref()));
        let active = self.active_option();
        let focused = active.map_or(focused, |(id, active)| Some(option_id(id, active)));
        let focus = focus.or(focused).unwrap_or(ROOT);
        backend.update(Update::new(nodes, focus));
    }
}

/// Hides from a tool what a modal dialog or drawer covers, as HTML's `inert` does beneath a modal dialog, so that a tool
/// reads the dialog alone, as nothing beneath it can be reached by Tab, a key, or a click. What is in it is hidden with
/// it, so only the outermost is marked, whatever is around it: a node marked anew is told anew, and a dialog that opens
/// tells of the few regions it covers, and not of everything in them.
fn beneath<I: Clone + PartialEq + Hash, C: Clone>(
    page: &Page<'_, I, C>,
    id: &I,
    node: &mut Node,
    is_around_hidden: bool,
) {
    if !is_around_hidden && page.covers(id) {
        node.hidden = true;
    }
}

/// The letter that a key types.
fn letter(event: &Event) -> Option<char> {
    match event {
        Event::Key(Press {
            key: Key::Char(letter),
            modifiers,
            ..
        }) if !modifiers.control && !modifiers.alt && !modifiers.meta => Some(*letter),
        Event::Key(Press {
            key: Key::Space, ..
        }) => Some(' '),
        _ => None,
    }
}

fn away(at: Point, from: Point) -> f32 {
    (at.x - from.x).hypot(at.y - from.y)
}

/// What a press means to the control with the focus, then to the regions around it, then to the page, and last to what
/// [`Page::hear_last`] said.
fn press_at<I, C>(page: &Page<'_, I, C>, id: &I, press: &Press) -> Option<C>
where
    I: Clone + PartialEq + Hash,
    C: Clone,
{
    let control = page.find(id)?;
    let is_text = control.kind.takes_text();
    let mut place = Place {
        kind: control.kind,
        leave: None,
        hears_shortcuts: false,
    };
    let first = Press {
        repeated: false,
        ..*press
    };
    if route(&first, &place, &[]).is_some() {
        // A key that is the control's own means nothing else, also while it's held or can't be used.
        return route(press, &place, &[]).filter(|_| control.refused.is_none());
    }
    if !press.composed
        && !(is_text && is_for_text(press))
        && let Some(command) = page.heard(id, press)
    {
        return Some(command);
    }
    place.leave.clone_from(&page.leave);
    place.hears_shortcuts = true;
    let last = || page.heard_last(id, press).filter(|_| !press.composed);
    route(press, &place, &page.shortcuts).or_else(last)
}

/// How a press that nothing hears turns the innermost scrolling region around the control with the focus, as in a
/// browser: the arrows by lines, the page keys and Space by pages, Home and End all the way.
fn turn_of<I, C>(page: &Page<'_, I, C>, id: &I, press: &Press) -> Option<(&'static str, Turn)>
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

/// Whether an event is the Enter that begins a line where [nothing is sent](Kind::Lines): alone, and not the one that an
/// input method used.
pub(crate) fn begins_line(event: &Event) -> bool {
    let is_it =
        |it: &Press| it.key == Key::Enter && it.modifiers == Modifiers::NONE && !it.composed;
    matches!(event, Event::Key(press) if is_it(press))
}

/// Whether a person who presses this uses the keyboard to get about, and has to see where the focus is. Escape and
/// what types a letter or is held with another key are for wherever it is.
fn shows_focus(press: &Press) -> bool {
    let modifiers = press.modifiers;
    let is_held = modifiers.control || modifiers.alt || modifiers.meta;
    !is_held && !matches!(press.key, Key::Char(_) | Key::Escape)
}

/// Whether a key presses the control that has the focus.
fn is_press(press: &Press) -> bool {
    press.modifiers == Modifiers::NONE && matches!(press.key, Key::Enter | Key::Space)
}

/// Whether an event can mean something outside of the field that has the focus.
fn ends_typing(event: &Event) -> bool {
    match event {
        Event::Key(press) => {
            let (modifiers, key) = (press.modifiers, press.key);
            let is_held = modifiers.control || modifiers.alt || modifiers.meta;
            is_held || matches!(key, Key::Enter | Key::Escape)
        }
        Event::Tab { .. }
        | Event::Travel { .. }
        | Event::Down { .. }
        | Event::Files(_)
        | Event::Asked(..) => true,
        _ => false,
    }
}

/// Whether a field uses a press itself.
fn is_for_text(press: &Press) -> bool {
    press.key != Key::Escape
}

fn click<C: Clone>(control: Control<C>) -> Option<C> {
    let is_usable = control.refused.is_none();
    control.kind.click().filter(|_| is_usable).cloned()
}

/// The options of a choice, as an accessibility tool reads them.
fn options<I: PartialEq + Hash, C>(
    drawn: &[Drawn<I>],
    id: &I,
    control: &Control<C>,
) -> Vec<(NodeId, Node)> {
    let Kind::Choice {
        chosen, options, ..
    } = &control.kind
    else {
        return Vec::new();
    };
    let options = options.iter().enumerate().map(|(index, (name, _))| {
        let mut node = Node::new(Role::Radio);
        node.label = Some(name.clone());
        node.checked = Some(*chosen == Some(index));
        // Counted from 1, as ARIA counts. The size is the group's.
        node.position = Some(index + 1);
        if control.refused.is_some() {
            node.disabled = true;
        } else {
            node.actions.push(Action::Click);
            if control.stop != Stop::Never {
                node.actions.push(Action::Focus);
            }
        }
        let mut drawn = drawn.iter();
        if let Some(own) = drawn.find(|it| it.id == *id && it.part == Part::Option(index)) {
            node.bounds = Some(Bounds::from(own.rect));
        }
        (option_id(id, index), node)
    });
    options.collect()
}

fn node_of<I: PartialEq, C>(drawn: &[Drawn<I>], id: &I, control: &Control<C>) -> Node {
    let mut node = control.node();
    let mut own = drawn.iter().filter(|it| it.part == Part::Whole);
    if let Some(own) = own.find(|it| it.id == *id) {
        node.bounds = Some(Bounds::from(own.rect));
    }
    node
}
