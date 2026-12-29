//! What happens between a person and a page: the rules of where they are, and of what an event means.
//!
//! [`Interaction`] is where a person is: what has the focus, where the pointer is, what they are typing, and what they have
//! seen. It does nothing by itself, as a protocol's state machine that does no input or output: whoever drives it hands it
//! what happened and the page there is, and does what it says. It calls neither the program nor the backend, shows nothing,
//! and reads no clock: the time is told to it, with what happened.
//!
//! One frame is a [`Round`] of it, and the types keep its order: each step takes the one before and gives the next, so none
//! can be left out, done twice, or done too early.
//!
//! | The round | What it takes on | What that gives |
//! |---|---|---|
//! | | [`Interaction::begin`], with what happened | `Changed<Acting>` |
//! | [`Changed<Acting>`](Acting) | [`Round::next`], with the page | The same again, with a command or without, or [`Rested`] |
//! | [`Rested`] | [`Round::show`], with what shows it by what it [lends](Lent) and says it to the [`Scene`] | [`Seen`] |
//! | [`Seen`] | [`Round::tell`], with the page and what hands a tool what it is told | When another frame is wanted, or `Changed<Told>` with what was written in the fields |
//! | [`Changed<Told>`](Told) | [`Round::finish`], with the page | The same again, with a command, or when another frame is wanted |
//!
//! Each step takes the page once, and all that it does is on that one, since the program does nothing meanwhile.
//!
//! A round that is dropped halfway leaves everything as it was by then, and the next begins as any does. What a person did
//! in it and wasn't gone through is lost, and where that is before [`Rested`], so is what had waited for it from the frame
//! before.
//!
//! # A press is for what it began on
//!
//! What stands under a press may be another by the time that it counts. Each place answers one question of that:
//!
//! - **Does it do something else?** Its [meaning](native_interface::Control::meaning), which the program says.
//! - **Is it another by the same name,** as after a navigation? The [generation](Page::generation) of a region around it. Both are asked
//!   by `is_as_shown`, for the pointer, a key and a tool alike, however the focus came there. It says that nothing changed since it
//!   was shown, so it is true of a control that the last page lacked too. The next two hold a press on that one.
//! - **Has a frame shown it there?** To the pointer, what was shown last; to a key, `Focus`, for which a
//!   person knows where they took it themselves, by a Tab before the same frame. Before that no key scrolls either.
//! - **Has it stood there for long enough?** `Standing`, of what [can't be taken back](native_interface::Control::is_final). It asks
//!   none of the others again. What a person scrolled to by the wheel, a finger or the bar has stood there, since they watched it
//!   come. What a key brought into view hasn't: Tab, a page's key and an arrow jump, so its time begins then. Where half of it or
//!   more was in view already, it keeps its time as the rest comes.
//!
//! A key also asks whether the control shows: any of it, or all of what can't be taken back. Else the key brings it into view.
//!
//! [`Which`](native_interface::Which) keeps the first two. Two limits stand, as an event has no time of its own: a click made while a
//! question was still being drawn is for the question, and so is the second press of a double click, unless that can't be taken back.
//! And the list of a select that is open stays so where its select comes to mean something else, which none does today.
//!
//! # Before a change here is pushed
//!
//! Run the tests of `mikoshi-preview` too, which `check:fast -- --own` leaves out: they hold every screen to the contract, and find
//! what no crate beneath them shows.

mod again;
mod alternates;
mod ends;
mod event;
mod fields;
mod focus;
mod hint;
mod lent;
mod outcome;
mod places;
mod pointer;
mod pressing;
mod rooms;
mod scene;
mod scroll;
mod select;
mod slide;
mod standing;
mod telling;
#[cfg(test)]
mod tests;
mod typed;

pub use focus::{Effect, Landing};
pub use lent::{InField, Lent, Opened, Over};
pub use places::{Drawn, Part, RING};
pub use pressing::Pressing;
pub use rooms::Room;
pub use scene::Scene;
pub use scroll::{Stroke, Turn};
pub use select::{GONE, LIST, Offer};
pub use slide::Track;
pub use telling::{ToldIn, content_id};

use again::Again;
use alternates::Alternates;
use ends::Ends;
use event::Came;
use focus::{Before, Focus};
use hint::Hints;
use native_interface::aria::{Node, NodeId};
use native_interface::{Control, Entry, Key, Press};
use native_surface::{Event, Files, Input, Wheel};
use places::Layers;
use pointer::Pointer;
use scroll::Scroll;
use select::Select;
use slide::Slide;
use standing::Standing;
use std::hash::Hash;
use std::time::Duration;
use telling::{Shown, Telling};
use typed::Typed;

/// The controls of a window: a [page](native_interface::Page) that takes [`Files`] from outside.
pub type Page<'a, I, C> = native_interface::Page<'a, I, C, Files>;
/// The same as a person uses it: see [`native_interface::Used`].
pub type Used<'a, I, C> = native_interface::Used<'a, I, C, Files>;
/// Makes the command for [`Files`] from outside, or none where they mean nothing now: see [`native_interface::Take`].
pub type Take<I, C> = native_interface::Take<I, C, Files>;

/// Where a person is in a window, and what they saw there last.
///
/// It owns what an event means and the order in which its parts hear of a frame. All else its parts own, each one
/// matter; and none of them asks one that asks it. Of its own it keeps what is a frame's and no part's: what happened, the
/// page's controls, the number of the frame, and the generations of the page as it was last shown and told, by which what is
/// pressed, and what a tool asks for, is told from another of its name.
pub struct Interaction<I> {
    focus: Focus<I>,
    select: Select<I>,
    pointer: Pointer<I>,
    pressing: Pressing,
    alternates: Alternates<I>,
    slide: Slide<I>,
    standing: Standing<I>,
    typed: Typed,
    scroll: Scroll,
    ends: Ends,
    hints: Hints<I>,
    telling: Telling,
    /// The last frame, as it was shown.
    last: Scene<I>,
    input: Input,
    /// The page's controls in this frame, but for those in lists, in its order.
    controls: Vec<Declared<I>>,
    /// The generations of the page's regions as it was last shown and told: a control in one of another is one that nobody
    /// has seen, whatever its name.
    generations: Vec<(I, u64)>,
    /// Whether letters [stood for arrows](native_interface::Page::steered) on what has the focus, on that page.
    steers: bool,
    /// The frame's number.
    frame: u64,
}

impl<I> Default for Interaction<I> {
    fn default() -> Self {
        Self {
            focus: Focus::default(),
            select: Select::default(),
            pointer: Pointer::default(),
            pressing: Pressing::default(),
            alternates: Alternates::default(),
            slide: Slide::default(),
            standing: Standing::default(),
            typed: Typed::default(),
            scroll: Scroll::default(),
            ends: Ends::default(),
            hints: Hints::default(),
            telling: Telling::default(),
            last: Scene::new(),
            input: Input::default(),
            controls: Vec::new(),
            generations: Vec::new(),
            steers: false,
            frame: 0,
        }
    }
}

/// A control as the page declared it, or a part of a text.
struct Declared<I> {
    id: I,
    /// Without its commands.
    control: Control<()>,
    is_covered: bool,
    /// How many of those after it are in it, where it is a region.
    inside: usize,
}

/// One frame of an [`Interaction`], as far as it has come. The [module](self) says what follows what.
#[must_use = "a frame goes on from here"]
pub struct Round<'a, I, Step> {
    own: &'a mut Interaction<I>,
    step: Step,
}

/// The program may have changed the page, so the focus follows it before anything else.
pub struct Changed<Then> {
    /// How often the program may still be told where the focus landed.
    left: usize,
    then: Then,
}

/// What a person did is gone through.
pub struct Acting {
    /// Which of the events is next.
    next: usize,
    /// How the focus was as the last of them came, until all that came of that is over. It goes with the step: once the
    /// person is settled, and in the next frame, whatever moves the focus isn't by that event.
    before: Option<Before>,
}

impl Acting {
    /// Takes in that a person goes somewhere by the last event, and so means what the focus lands on by it.
    fn goes(&mut self) {
        if let Some(before) = &mut self.before {
            before.goes();
        }
    }
}

/// All of that is done, and where the person is by it is settled.
pub struct Rested(Again);

/// It is shown.
pub struct Seen(Again);

/// What a tool is to be told of it is said.
pub struct Told(Again);

/// What comes of what a person did.
pub enum Next<'a, I, C> {
    /// The focus landed on a control that declares this for it, which the program is told.
    Landed(C, Round<'a, I, Changed<Acting>>),
    /// The program is asked for this.
    Command(C, Round<'a, I, Changed<Acting>>),
    /// The focus went elsewhere.
    Focus(Round<'a, I, Changed<Acting>>),
    /// Nothing more does.
    Rest(Round<'a, I, Rested>),
}

/// What a person wrote in the frame that was shown.
#[must_use = "nothing else asks for another frame"]
pub enum Wrote<'a, I> {
    /// Each field that they changed, with what it says now.
    Fields(Vec<(I, String)>, Round<'a, I, Changed<Told>>),
    /// Nothing, so the frame has ended on the page that was told. Another is wanted in this time, if one is.
    Nothing(Option<Duration>),
}

/// What comes of the program's answer to what was written.
#[must_use = "nothing else asks for another frame"]
pub enum End<'a, I, C> {
    /// The focus landed on a control that declares this for it, which the program is told.
    Landed(C, Round<'a, I, Changed<Told>>),
    /// The frame has ended. Another is wanted in this time, if one is.
    Rest(Option<Duration>),
}

/// How often in a row the focus may move by what its control's command asked, before it stays where it is. What
/// the command of the last landing asks for then is dropped, not left for the next frame: a cycle of controls that
/// each ask for the next would otherwise move the focus in every frame without end, and a request would wait a frame,
/// which [`Effect::Focus`] says none does.
const HEARD: usize = 4;

/// What a page declares but for what is in lists, in its order.
fn declared<I: Clone + PartialEq + Hash, C: Clone>(page: &Used<'_, I, C>) -> Vec<Declared<I>> {
    let mut all: Vec<Declared<I>> = Vec::new();
    let mut open = Vec::new();
    for (entry, cover) in page.entries() {
        match entry {
            Entry::Open(id, control) | Entry::One(id, control) | Entry::Part(id, control) => {
                if matches!(entry, Entry::Open(..)) {
                    open.push(all.len());
                }
                all.push(Declared {
                    id: id.clone(),
                    control: control.plain(),
                    is_covered: cover.is_some(),
                    inside: 0,
                });
            }
            Entry::Close => {
                if let Some(at) = open.pop() {
                    all[at].inside = all.len() - at - 1;
                }
            }
            Entry::List(..) | Entry::Scrolls(_) => {}
        }
    }
    // One that nothing closes goes on to the end.
    for at in open {
        all[at].inside = all.len() - at - 1;
    }
    all
}

/// The page may have changed, and this is next once the focus has followed it.
fn changed<Then>(then: Then) -> Changed<Then> {
    Changed { left: HEARD, then }
}

impl<I: Clone + PartialEq + Hash> Interaction<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.focus.id()
    }

    /// The control whose hint the last frame showed, over everything else.
    #[cfg(feature = "contract")]
    pub fn hinted(&self) -> Option<&I> {
        self.hints.shown_in(self.frame)
    }

    /// Begins a frame with what happened since the last, after what waited for this one.
    pub fn begin(&mut self, input: Input) -> Round<'_, I, Changed<Acting>> {
        self.input = input;
        self.typed.start_frame(&mut self.input.events);
        self.pressing.note(&self.input, self.steers);
        self.telling.start_frame(self.input.listener);
        self.pointer.start_frame();
        self.scroll.start_frame();
        self.focus.start_frame();
        self.frame += 1;
        let step = changed(Acting {
            next: 0,
            before: None,
        });
        Round { own: self, step }
    }

    /// What was drawn last.
    fn drawn(&self) -> Layers<'_, I> {
        Layers::new(&self.last.places, self.select.places(&self.focus))
    }

    /// The page as it is used: as the program declares it, and with a stop at each region that scrolls and whose end no
    /// other stop reaches.
    pub fn used<'p, C: Clone>(&self, page: Page<'p, I, C>) -> Used<'p, I, C> {
        self.ends.used(page)
    }

    /// Settles where a person is on the page that came of what they did. Says when another frame is wanted for it.
    fn settle<C: Clone>(&mut self, page: &Used<'_, I, C>) -> Again {
        if !self.input.held && !self.typed.is_kept() {
            // It ended where we weren't told.
            self.pointer.let_go(None);
        }
        if self.slide.follow(page) {
            // The hand is still down, and holds nothing.
            self.pointer.let_go(None);
        }
        self.pointer.follow(page);
        if !self.pointer.is_dragged() {
            self.slide.lose();
        }
        self.pointer.rest_on(self.reach(page));
        self.aim_wheel();
        self.scroll.follow(page);
        self.select.settle(&self.focus, page);
        let drawn = Layers::new(&self.last.places, None);
        let was_seen = |id: &I| drawn.shows(id);
        self.alternates.follow(page, was_seen, self.input.time);
        self.standing.follow(page, self.input.time);
        let letter = Press::from(Key::Char('j'));
        let on = self.focus.id();
        self.steers = on.is_some_and(|id| page.steered(id, letter) != letter);
        let before = std::mem::replace(&mut self.controls, declared(page));
        self.alternates
            .turn(&before, &self.controls, self.input.time);
        if !self.select.is_open(&self.focus) {
            self.hints.follow(&self.pointer, &self.focus);
        }
        let mut again = Again::default();
        if self.typed.is_kept() {
            again.now();
        }
        if let Some(left) = self.pointer.hold(self.input.time) {
            again.after(left);
        }
        again
    }

    /// Has the wheel turn what the pointer rests on.
    fn aim_wheel(&mut self) {
        let is_zoom = |it: &Event| matches!(it, Event::Zoom { .. });
        let turns = [self.input.wheel, self.input.across];
        if turns == [Wheel::default(); 2] && !self.input.events.iter().any(is_zoom) {
            return;
        }
        let lists = self.pointer.lists().map(<[_]>::to_vec);
        let (at, rooms) = (self.pointer.at(), &self.last.rooms);
        self.scroll.aim(lists, at, rooms);
        for list in at.into_iter().flat_map(|at| rooms.lent_to(at)) {
            self.scroll.lend(list);
        }
        if self.select.is_open(&self.focus) {
            // As in a browser, the page keeps still beneath an open list, wherever the pointer is.
            self.scroll.keep_to(LIST);
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash, Step> Round<'a, I, Step> {
    fn on<Next>(self, step: Next) -> Round<'a, I, Next> {
        Round {
            own: self.own,
            step,
        }
    }
}

impl<I: Clone + PartialEq + Hash> Round<'_, I, Changed<Acting>> {
    /// What happened, with what waited, for the program to look at as the frame begins.
    pub fn input(&self) -> &Input {
        &self.own.input
    }

    /// How a press stands by then.
    pub fn pressing(&self) -> Pressing {
        self.own.pressing
    }
}

impl<'a, I: Clone + PartialEq + Hash, Then> Round<'a, I, Changed<Then>> {
    /// Keeps the focus on what can have it, as the page is now: goes where a layer that opens or closes, or the program by
    /// what it `asked`, sends it, and from a control that is gone or covered to its fallback. Gives the page as a person uses it,
    /// and what the control where it landed declares for that, once for each landing. The program may send it on by that, `HEARD`
    /// times at most.
    fn follow<'p, C: Clone>(
        &mut self,
        page: Page<'p, I, C>,
        asked: Vec<Effect<I>>,
    ) -> (Used<'p, I, C>, Option<C>) {
        let own = &mut *self.own;
        let page = own.used(page);
        let Some(left) = self.step.left.checked_sub(1) else {
            return (page, None);
        };
        self.step.left = left;
        let landed = own.focus.follow(&page, asked);
        let command = landed.and_then(|(id, from)| page.on_focus?(id, from.as_ref()));
        own.select.follow(&own.focus, &page);
        (page, command)
    }

    /// The focus stays where it is.
    fn stays(self) -> Round<'a, I, Then> {
        Round {
            own: self.own,
            step: self.step.then,
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Changed<Acting>> {
    /// Has the focus follow the page as it is now and what the program `asked`, and once it stays, goes through what a person
    /// did, in order, until something comes of it. Where nothing more does, it settles where they are on that page, for it to be
    /// shown.
    ///
    /// The program runs nothing between those, so they are on one page. Whatever it runs, it is asked for its page again.
    ///
    /// A field takes what was typed while it's shown, so what comes after that and means something outside of it waits for the
    /// next frame, such as the Enter that sends the text.
    ///
    /// It comes to rest, whatever the program does meanwhile: the events were all there as the frame began, and each time it
    /// says something it has taken one of them, or closed a list that only another event can open again.
    pub fn next<C: Clone>(mut self, page: Page<'_, I, C>, asked: Vec<Effect<I>>) -> Next<'a, I, C> {
        let (page, landed) = self.follow(page, asked);
        match landed {
            Some(command) => Next::Landed(command, self),
            None => self.stays().act(&page),
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Acting> {
    fn act<C: Clone>(mut self, page: &Used<'_, I, C>) -> Next<'a, I, C> {
        let own = &mut *self.own;
        let events = std::mem::take(&mut own.input.events);
        let came = own.go_through(&events, &mut self.step, page);
        own.input.events = events;
        match came {
            Some(Came::Command(command)) => Next::Command(command, self.change()),
            Some(Came::Focus) => Next::Focus(self.change()),
            None => {
                let later = own.input.events.split_off(self.step.next);
                own.typed.keep(later);
                let again = own.settle(page);
                Next::Rest(self.on(Rested(again)))
            }
        }
    }

    fn change(self) -> Round<'a, I, Changed<Acting>> {
        let Self { own, step } = self;
        let step = changed(step);
        Round { own, step }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Rested> {
    /// Has the frame shown by `show`, which asks what it is lent and says what it shows to the [`Scene`]. That is what a
    /// person sees from then on.
    pub fn show(self, show: impl FnOnce(Lent<'_, I>, &mut Scene<I>)) -> Round<'a, I, Seen> {
        let Self { own, step } = self;
        let mut scene = Scene::new();
        show(Lent::new(own), &mut scene);
        let Rested(mut again) = step;
        if let Some(due) = scene.due.take()
            && let Some(left) = own.hints.shown(due)
        {
            again.after(left);
        }
        let list = std::mem::take(&mut scene.list);
        if own.select.shown(&own.focus, list) {
            again.now();
        }
        own.focus.shown();
        own.last = scene;
        let drawn = Layers::new(&own.last.places, own.select.places(&own.focus));
        let by_hand = |lists: &[&'static str]| own.last.rooms.by_hand(lists);
        if let Some(left) = own
            .standing
            .shown(&drawn, (&own.last.told, by_hand), own.input.time)
        {
            again.after(left);
        }
        let step = Seen(again);
        Round { own, step }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Seen> {
    /// Has `hand` tell an accessibility tool of the page that was shown, if one listens: of the nodes that have changed since it
    /// was told last, and the one with the focus. Gives what was written in the page's fields, for the program, and ends the
    /// frame on that page where nothing was.
    ///
    /// The tool is told of the page before that: what was written may bring another, and a dialog that an answer closes
    /// there has its field drawn already, and nothing that the field would be in. What comes of it is drawn and told in the
    /// next frame.
    pub fn tell<C: Clone>(
        self,
        page: Page<'_, I, C>,
        hand: impl FnOnce(Vec<(NodeId, Node)>, NodeId),
    ) -> Wrote<'a, I> {
        let Self { own, step } = self;
        let Seen(mut again) = step;
        let drawn = Layers::new(&own.last.places, own.select.places(&own.focus));
        let (page, is_other) = own.ends.find(page, &own.last.rooms, &drawn);
        if is_other {
            again.now();
        }
        let described = std::mem::take(&mut own.last.described);
        let shown = Shown {
            focus: &own.focus,
            select: &own.select,
            places: &own.last.places,
            fields: &own.last.fields,
            moved: own.slide.take_moved(),
        };
        let listener = own.input.listener;
        if own.telling.tell(&page, described, &shown, listener, hand) {
            again.now();
        }
        own.generations.clear();
        own.generations.extend_from_slice(page.generations());
        let edits = own.last.fields.take_edits();
        let round = Round {
            own,
            step: Told(again),
        };
        if edits.is_empty() {
            Wrote::Nothing(round.end(&page))
        } else {
            let Round { own, step } = round;
            let step = changed(step);
            Wrote::Fields(edits, Round { own, step })
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Changed<Told>> {
    /// Has the focus follow the page that came of what was written and what the program `asked`, and once it stays, ends the
    /// frame on that page.
    pub fn finish<C: Clone>(
        mut self,
        page: Page<'_, I, C>,
        asked: Vec<Effect<I>>,
    ) -> End<'a, I, C> {
        let (page, landed) = self.follow(page, asked);
        match landed {
            Some(command) => End::Landed(command, self),
            None => End::Rest(self.stays().end(&page)),
        }
    }
}

impl<I: Clone + PartialEq + Hash> Round<'_, I, Told> {
    /// Ends the frame on this page. Says in what time another is wanted, if one is: where a person has to see something that this
    /// didn't show.
    fn end<C: Clone>(self, page: &Used<'_, I, C>) -> Option<Duration> {
        let Self { own, step } = self;
        let Told(mut again) = step;
        if own.last.fields.is_used() {
            // The field that is written in, or whose caret a key moves, comes into view in the next frame, as in a
            // browser, wherever it was scrolled to. What was written there may show elsewhere too.
            own.focus.bring();
            again.now();
        }
        if !own.pointer.rests_on(own.reach(page).as_ref()) {
            // Something else has come under the pointer, and shows it in the next frame.
            again.now();
        }
        again.time()
    }
}
