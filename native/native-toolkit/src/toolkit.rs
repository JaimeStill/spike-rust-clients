//! A window's frame: what a person did, what the program makes of it, and what it shows.

use crate::fields::{Fields, Written};
use crate::focus::Focus;
use crate::hint::Hints;
use crate::places::Places;
pub(crate) use crate::places::{Drawn, Part};
use crate::pointer::{Pointer, Reach};
use crate::scroll::{Scroll, turn_of};
use crate::select::{self, Select};
use crate::telling::{Shown, Telling};
use crate::typed::{At, Typed, begins_line};
use crate::{Backend, Budget, Control, Event, Input, Page, Point, Ui, Wheel};
use native_controls::aria::{Action, NodeId};
use native_controls::{Key, Kind, Modifiers, Place, Press, opens, route};
use std::hash::Hash;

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

/// What outlives the frames of a window: its closed types, each the owner of one matter, and the order of a frame, in which
/// they are told what happened and asked what holds.
///
/// It is the one owner of the focus, as the DOM is on the web. A program asks for it by [`Effect::Focus`], and hears of it
/// only by the command its page declares for a control as the focus lands there ([`Page::on_focus`]); a press is routed
/// from where it is. Nothing else keeps where it is.
///
/// Of its own it holds what is a frame's and no matter's: the number of the frame, its time, and the page's controls.
pub struct Toolkit<I> {
    pub(crate) focus: Focus<I>,
    pub(crate) select: Select<I>,
    pub(crate) places: Places<I>,
    pub(crate) pointer: Pointer<I>,
    pub(crate) typed: Typed,
    pub(crate) fields: Fields<I>,
    pub(crate) scroll: Scroll,
    pub(crate) hints: Hints<I>,
    pub(crate) telling: Telling,
    pub(crate) budget: Budget,
    /// The frame's number.
    pub(crate) frame: u64,
    /// The page's controls in this frame, but for those in lists, without their commands, and whether something
    /// covers them.
    pub(crate) controls: Vec<(I, Control<()>, bool)>,
}

impl<I> Default for Toolkit<I> {
    fn default() -> Self {
        Self {
            focus: Focus::default(),
            select: Select::default(),
            places: Places::default(),
            pointer: Pointer::default(),
            typed: Typed::default(),
            scroll: Scroll::default(),
            budget: Budget::default(),
            frame: 0,
            telling: Telling::default(),
            fields: Fields::default(),
            hints: Hints::default(),
            controls: Vec::new(),
        }
    }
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
        page.stop_at(self.scroll.unreached());
        page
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
        self.typed.start_frame(&mut input.events);
        self.budget.start_frame();
        self.frame += 1;
        self.telling.start_frame();
        self.pointer.start_frame();
        self.scroll.start_frame();
        app.begin(&input, backend);
        self.keep_focus(app, backend);
        self.focus.start_frame();
        // Each event finds the program as the one before left it.
        for (index, event) in input.events.iter().enumerate() {
            if self.typed.waits(event) {
                self.typed.keep(input.events.split_off(index));
                backend.wake();
                break;
            }
            if matches!(event, Event::Tab { .. }) {
                // It chooses what is active in an open list, and goes on from there.
                let chosen = {
                    let page = app.page();
                    self.select.choose_active(&self.focus, &page)
                };
                if let Some(command) = chosen {
                    app.run(command, backend);
                    self.keep_focus(app, backend);
                }
            }
            let page = self.page(app);
            let at = self.at(event, &page);
            if !self.typed.take(index, event, input.time, at) {
                continue;
            }
            // One press hides the hint and does what it does without one, as in a browser.
            let escape = Press::from(Key::Escape);
            if matches!(event, Event::Key(press) if *press == escape)
                && let Some(id) = self.hints.take_shown(self.frame)
            {
                self.hush_at(id);
            }
            if let Event::Key(press) = event
                && is_press(press)
                && let Some(id) = self.focus.id().cloned()
            {
                self.hush_at(id);
            }
            let before = self.focus.id().cloned();
            self.focus.hear(event);
            let outcome = self.take(event, input.time, &page);
            drop(page);
            match outcome {
                Outcome::Nothing => continue,
                Outcome::Command(command) => {
                    self.typed.spend(event);
                    app.run(command, backend);
                }
                Outcome::Focus(id, by_keyboard) => self.focus.go(id, by_keyboard),
            }
            self.keep_focus(app, backend);
            if self.focus.end_event(event, before.as_ref()) {
                self.typed.turn(index);
            }
        }
        self.typed.end_events(&mut input.events);
        if !input.held && !self.typed.is_kept() {
            // It ended where we weren't told.
            self.pointer.let_go(None);
        }
        if let Some(left) = self.pointer.hold(input.time) {
            backend.wake_after(left);
        }
        let page = self.page(app);
        self.pointer.follow(&page);
        self.controls = page.plain();
        self.pointer.rest_on(self.reach(&page));
        if input.wheel != Wheel::default() {
            let lists = self.pointer.lists().map(<[_]>::to_vec);
            self.scroll.aim(lists, self.pointer.at());
            if self.select.is_open(&self.focus) {
                // As in a browser, the page keeps still beneath an open list, wherever the pointer is.
                self.scroll.keep_to(select::LIST);
            }
        }
        self.select.settle(&self.focus, &page);
        self.scroll.start_showing(&page);
        drop(page);
        self.places.clear();
        self.select.start_showing();
        let mut ui = Ui::new(self, &input, backend);
        app.show(&mut ui);
        ui.show_over();
        if self.select.close_unseen(&self.focus) {
            backend.wake();
        }
        self.focus.shown();
        self.fields.end_showing();
        let drawn = drawn(&self.places, &self.select, &self.focus);
        if self.scroll.end_showing(|| app.page(), drawn) {
            backend.wake();
        }
        // A tool is told of the page that was drawn, before what was typed is run, which may bring another: a dialog that an
        // answer closes there has its field drawn already, and nothing that the field would be in. What comes of it is
        // drawn and told in the next frame.
        let page = self.page(app);
        let shown = Shown {
            focus: &self.focus,
            select: &self.select,
            places: &self.places,
            fields: &self.fields,
        };
        self.telling.tell(&page, &shown, input.listener, backend);
        drop(page);
        let Written {
            edits,
            has_caret_moved,
        } = self.fields.take();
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
        if has_caret_moved || is_edited {
            // The field that is written in, or whose caret a key moves, comes into view in the next frame, as in a
            // browser, wherever it was scrolled to.
            self.focus.bring();
            backend.wake();
        }
        let page = self.page(app);
        if !self.pointer.rests_on(self.reach(&page).as_ref()) {
            // Something else has come under the pointer, and shows it in the next frame.
            backend.wake();
        }
    }

    /// Hides the hint of a control, as when it is pressed.
    fn hush_at(&mut self, id: I) {
        let own = self.drawn().find(|it| it.id == id);
        let place = own.map(|it| it.shown).unwrap_or_default();
        self.hints.hush(id, place);
    }

    /// Whether there is room on the screen for a control. What is only scrolled out of view has some.
    fn has_room<C: Clone>(&self, page: &Page<'_, I, C>, id: &I) -> bool {
        let (_, lists) = page.reach(id);
        if lists.is_empty() {
            let mut own = self.drawn().filter(|it| it.id == *id).peekable();
            own.peek().is_none() || own.any(Drawn::is_seen)
        } else {
            !self.scroll.is_cramped(&lists)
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
        let is_select =
            matches!(control.kind, Kind::Select { .. }) && !self.select.is_open(&self.focus);
        let place = Place {
            kind: control.kind,
            leave: None,
            hears_shortcuts: false,
        };
        !self.focus.has_just_come()
            && !is_moving
            && control.refused.is_none()
            && ((is_select && opens(&first)) || route(&first, &place, &[]).is_some())
            && !page.reach(id).1.is_empty()
            && self.has_room(page, id)
            && !self.drawn().any(|it| it.id == *id && it.is_seen())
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
        self.reach_at(self.pointer.at()?, page)
    }

    fn reach_at<C: Clone>(&self, at: Point, page: &Page<'_, I, C>) -> Option<Reach<I>> {
        let list = self.select.places(&self.focus);
        if list.is_some_and(|it| it.hit(at).is_some()) {
            return Some(Reach {
                lists: vec![select::LIST],
                ..Reach::default()
            });
        }
        let hit = self.places.hit(at)?;
        if page.covers(&hit.id) {
            return Some(Reach::default());
        }
        let (mut around, lists) = page.reach(&hit.id);
        if !around.contains(&hit.id) {
            around.push(hit.id.clone());
        }
        Some(Reach { around, lists })
    }

    /// What an event finds that has the focus.
    fn at<C: Clone>(&self, event: &Event, page: &Page<'_, I, C>) -> At {
        let control = self.focus.id().and_then(|id| page.find(id));
        control.map_or_else(At::default, |control| At {
            is_field: control.kind.takes_text(),
            is_text: matches!(control.kind, Kind::Lines) && begins_line(event),
        })
    }

    /// Keeps the focus on what can have it: goes where a layer that opens or closes, or the program, sends it, and
    /// from a control that is gone or covered to its fallback, then tells the program where it landed by the command
    /// that control declares, which may send it on.
    fn keep_focus<A: App<Id = I>>(&mut self, app: &mut A, backend: &mut dyn Backend) {
        for _ in 0..HEARD {
            let asked = app.events();
            let page = self.page(app);
            let landed = self.focus.follow(&page, asked);
            let command = landed.and_then(|id| page.on_focus.and_then(|on| on(id)));
            self.select.follow(&self.focus, &page);
            drop(page);
            let Some(command) = command else {
                return;
            };
            app.landed(command, backend);
        }
        // What the last landing asked for is dropped, as `HEARD` says.
        app.events();
    }

    fn take<C: Clone>(&mut self, event: &Event, now: f64, page: &Page<'_, I, C>) -> Outcome<I, C> {
        let found = match *event {
            Event::Key(press) => {
                let id = self.focus.id().cloned();
                if let Some(id) = id.as_ref().filter(|id| self.is_unseen(page, id, &press)) {
                    // As if the focus came there now: it comes into view, and the next press is for what the person sees.
                    return Outcome::Focus(id.clone(), true);
                }
                if let Some(own) = self.select.press(&mut self.focus, &press, now, page) {
                    return own;
                }
                let command = id.as_ref().and_then(|id| press_at(page, id, &press));
                if command.is_none() {
                    let turn = id.and_then(|id| turn_of(page, &id, &press));
                    if let Some((list, turn)) = turn {
                        self.scroll.turn(list, turn);
                    }
                }
                command.map(Outcome::Command)
            }
            Event::Tab { back } => {
                let id = self.focus.id();
                let next = id.and_then(|id| self.next(page, id, back));
                next.map(|id| Outcome::Focus(id, true))
            }
            Event::Travel { back, .. } => {
                self.select.close();
                let command = if back { &page.back } else { &page.forward };
                command.clone().map(Outcome::Command)
            }
            Event::Moved(at) => {
                if self.pointer.at() != Some(at) {
                    self.select.point_at(&self.focus, at, page);
                }
                self.pointer.go(at);
                None
            }
            Event::Left => {
                self.pointer.leave();
                None
            }
            Event::Lost => {
                self.pointer.lose();
                self.select.close();
                None
            }
            Event::Down { at, touch, shift } => self.press(at, (touch, shift), now, page),
            Event::Up(at) => {
                let hit = hit(&self.places, &self.select, &self.focus, at);
                let pressed = self.pointer.up(at, hit.map(|it| (&it.id, it.part)));
                let on = pressed.as_ref().and_then(|(id, _)| page.find(id));
                if let (Some((id, part)), Some(control)) = (&pressed, &on)
                    && matches!(control.kind, Kind::Select { .. })
                {
                    let command = self.select.release_on(&self.focus, (id, *part), control);
                    return command.map_or(Outcome::Nothing, Outcome::Command);
                }
                pressed
                    .and_then(|(id, part)| match part {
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
                let on = on.map(|on| on.unwrap_or_default().around);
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
        let down = self.pointer.down(at, (is_finger, shift), now);
        let (around, lists) = self.reach(page).map(|it| (it.around, it.lists)).unzip();
        self.scroll.aim(lists, Some(at));
        let hit = self.hit(at).filter(|hit| !page.covers(&hit.id));
        let hit = hit.map(|hit| (hit.id.clone(), hit.part));
        let own = hit.as_ref().map(|(id, part)| (id, *part));
        if self.select.press_on(&self.focus, own) {
            let (id, part) = hit?;
            // On the select itself, it has closed the list, and doesn't open it again.
            if matches!(part, Part::Option(_)) {
                self.pointer.press_part(&down, id.clone(), part);
            }
            return Some(Outcome::Focus(id, false));
        }
        let (id, part) = hit?;
        self.hush_at(id.clone());
        let control = page.find(&id);
        let takes_focus = control.as_ref().is_some_and(Control::takes_focus);
        let around = (&self.places, &*around.unwrap_or_default());
        self.pointer
            .press(&down, (id.clone(), part), control, around);
        takes_focus.then(|| Outcome::Focus(id, false))
    }

    fn ask<C: Clone>(
        &mut self,
        action: Action,
        node: NodeId,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        if let Some(own) = self.select.ask(&mut self.focus, action, node, page) {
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
                self.telling.ask(action, node);
                None
            }
        }
    }

    /// All that was drawn last, the topmost last.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = &Drawn<I>> + Clone {
        drawn(&self.places, &self.select, &self.focus)
    }

    /// What is drawn at a place, on top.
    fn hit(&self, at: Point) -> Option<&Drawn<I>> {
        hit(&self.places, &self.select, &self.focus, at)
    }

    /// The option that a tool is told has the focus.
    pub(crate) fn active_option(&self) -> Option<(&I, usize)> {
        self.select.active(&self.focus)
    }
}

/// All that was drawn last, the topmost last.
fn drawn<'a, I: Clone + PartialEq + Hash>(
    places: &'a Places<I>,
    select: &'a Select<I>,
    focus: &'a Focus<I>,
) -> impl Iterator<Item = &'a Drawn<I>> + Clone {
    let list = select.places(focus);
    places.all().chain(list.into_iter().flat_map(Places::all))
}

/// What is drawn at a place, on top: the list that is open lies over all else.
fn hit<'a, I: Clone + PartialEq + Hash>(
    places: &'a Places<I>,
    select: &'a Select<I>,
    focus: &'a Focus<I>,
    at: Point,
) -> Option<&'a Drawn<I>> {
    let list = select.places(focus);
    list.and_then(|it| it.hit(at)).or_else(|| places.hit(at))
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

/// Whether a key presses the control that has the focus.
fn is_press(press: &Press) -> bool {
    press.modifiers == Modifiers::NONE && matches!(press.key, Key::Enter | Key::Space)
}

/// Whether a field uses a press itself.
fn is_for_text(press: &Press) -> bool {
    press.key != Key::Escape
}

fn click<C: Clone>(control: Control<C>) -> Option<C> {
    let is_usable = control.refused.is_none();
    control.kind.click().filter(|_| is_usable).cloned()
}
