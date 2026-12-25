//! What happens between a person and a page.
//!
//! [`Interaction`] is where a person is: what has the focus, where the pointer is, what they are typing, and what they have
//! seen. It does nothing by itself, as a protocol's state machine that does no input or output: whoever drives it hands it
//! what happened and the page there is, and does what it says. It never calls the program, and gets the backend only to
//! show, to tell a tool, and to ask for another frame.
//!
//! One frame is a [`Round`] of it, and the types keep its order: each step takes the one before and gives the next, so none
//! can be left out, done twice, or done too early.
//!
//! | The round | What it takes on | What that gives |
//! |---|---|---|
//! | | [`Interaction::begin`], with what happened | `Changed<Acting>` |
//! | [`Changed`], whatever is after it | [`Round::follow`], with the page | The same again, with a command for the program, or what is after it |
//! | [`Acting`] | [`Round::next`], with the page | `Changed<Acting>`, with a command or without, or [`Rested`] |
//! | [`Rested`] | [`Round::show`], with the backend | [`Seen`] |
//! | [`Seen`] | [`Round::tell`], with the page | [`Told`], or `Changed<Told>` with what was written in the fields |
//! | [`Told`] | [`Round::end`], with the page | The frame is over |
//!
//! A round that is dropped halfway leaves everything as it was by then, and the next begins as any does. What a person did
//! in it and wasn't gone through is lost, and where that is before [`Rested`], so is what had waited for it from the frame
//! before.

pub mod ends;
mod event;
pub mod fields;
pub mod focus;
pub mod hint;
pub mod outcome;
pub mod places;
pub mod pointer;
pub mod rooms;
pub mod scene;
pub mod scroll;
pub mod select;
pub mod telling;
pub mod typed;

use crate::interaction::ends::Ends;
use crate::interaction::focus::{Before, Effect, Focus};
use crate::interaction::hint::Hints;
use crate::interaction::places::Layers;
use crate::interaction::pointer::Pointer;
use crate::interaction::scene::Scene;
use crate::interaction::scroll::Scroll;
use crate::interaction::select::Select;
use crate::interaction::telling::{Shown, Telling};
use crate::interaction::typed::Typed;
use crate::view::ui::{Facts, Given};
use crate::{Backend, Budget, Control, Input, Page, Ui, Wheel};
use event::Came;
use native_interface::Entry;
use std::hash::Hash;

/// Where a person is in a window, and what they saw there last.
///
/// It owns what an [event means](event) and the order in which its parts hear of a frame. All else its parts own, each one
/// matter; and none of them asks one that asks it. Of its own it keeps what is a frame's and no part's: what happened, the
/// page's controls, and the number of the frame.
pub(crate) struct Interaction<I> {
    focus: Focus<I>,
    select: Select<I>,
    pointer: Pointer<I>,
    typed: Typed,
    scroll: Scroll,
    ends: Ends,
    hints: Hints<I>,
    telling: Telling,
    /// The last frame, as it was shown.
    last: Scene<I>,
    input: Input,
    /// The page's controls in this frame, but for those in lists, without their commands, and whether something
    /// covers them.
    controls: Vec<(I, Control<()>, bool)>,
    /// The frame's number.
    frame: u64,
}

impl<I> Default for Interaction<I> {
    fn default() -> Self {
        Self {
            focus: Focus::default(),
            select: Select::default(),
            pointer: Pointer::default(),
            typed: Typed::default(),
            scroll: Scroll::default(),
            ends: Ends::default(),
            hints: Hints::default(),
            telling: Telling::default(),
            last: Scene::default(),
            input: Input::default(),
            controls: Vec::new(),
            frame: 0,
        }
    }
}

/// One frame of an [`Interaction`], as far as it has come. The [module](self) says what follows what.
#[must_use = "a frame goes on from here"]
pub(crate) struct Round<'a, I, Step> {
    own: &'a mut Interaction<I>,
    step: Step,
}

/// The program may have changed the page, so the focus [follows](Round::follow) it before anything else.
pub(crate) struct Changed<Then> {
    /// How often the program may still be told where the focus landed.
    left: usize,
    then: Then,
}

/// What a person did is gone through.
pub(crate) struct Acting {
    /// Which of the events is next.
    next: usize,
    /// How the focus was as the last of them came, until all that came of that is over. It goes with the step: once the
    /// person is settled, and in the next frame, whatever moves the focus isn't by that event.
    before: Option<Before>,
}

/// All of that is done, and where the person is by it is settled.
pub(crate) struct Rested;

/// It is shown.
pub(crate) struct Seen;

/// A tool was told of it.
pub(crate) struct Told;

/// What came of the focus following the page.
pub(crate) enum Followed<'a, I, C, Then> {
    /// It landed on a control that declares this for it, which the program is told.
    Landed(C, Round<'a, I, Changed<Then>>),
    /// It stays where it is.
    Stays(Round<'a, I, Then>),
}

/// What comes of what a person did.
pub(crate) enum Next<'a, I, C> {
    /// The program is asked for this.
    Command(C, Round<'a, I, Changed<Acting>>),
    /// The focus went elsewhere.
    Focus(Round<'a, I, Changed<Acting>>),
    /// Nothing more does.
    Rest(Round<'a, I, Rested>),
}

/// What a person wrote in the frame that was shown.
pub(crate) enum Wrote<'a, I> {
    /// Each field that they changed, with what it says now.
    Fields(Vec<(I, String)>, Round<'a, I, Changed<Told>>),
    /// Nothing.
    Nothing(Round<'a, I, Told>),
}

/// How often in a row the focus may move by what its control's command asked, before it stays where it is. What
/// the command of the last landing asks for then is dropped, not left for the next frame: a cycle of controls that
/// each ask for the next would otherwise move the focus in every frame without end, and a request would wait a frame,
/// which [`Effect::Focus`] says none does.
const HEARD: usize = 4;

/// The page may have changed, and this is next once the focus has followed it.
fn changed<Then>(then: Then) -> Changed<Then> {
    Changed { left: HEARD, then }
}

impl<I: Clone + PartialEq + Hash> Interaction<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.focus.id()
    }

    /// Begins a frame with what happened since the last, after what waited for this one.
    pub fn begin(&mut self, input: Input) -> Round<'_, I, Changed<Acting>> {
        self.input = input;
        self.typed.start_frame(&mut self.input.events);
        self.telling.start_frame();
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
    fn used<'p, C: Clone>(&self, mut page: Page<'p, I, C>) -> Page<'p, I, C> {
        self.ends.add_to(&mut page);
        page
    }

    /// Settles where a person is on the page that came of what they did.
    fn settle<C: Clone>(&mut self, page: &Page<'_, I, C>) {
        if !self.input.held && !self.typed.is_kept() {
            // It ended where we weren't told.
            self.pointer.let_go(None);
        }
        self.pointer.follow(page);
        self.pointer.rest_on(self.reach(page));
        self.aim_wheel();
        self.scroll.follow(page);
        self.select.settle(&self.focus, page);
        let singles = page.entries().filter_map(|(entry, cover)| match entry {
            Entry::Open(id, control) | Entry::One(id, control) => {
                Some((id.clone(), control.plain(), cover.is_some()))
            }
            _ => None,
        });
        self.controls = singles.collect();
    }

    /// Has the wheel turn what the pointer rests on.
    fn aim_wheel(&mut self) {
        if self.input.wheel == Wheel::default() {
            return;
        }
        let lists = self.pointer.lists().map(<[_]>::to_vec);
        self.scroll.aim(lists, self.pointer.at(), &self.last.rooms);
        if self.select.is_open(&self.focus) {
            // As in a browser, the page keeps still beneath an open list, wherever the pointer is.
            self.scroll.keep_to(select::LIST);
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
}

impl<'a, I: Clone + PartialEq + Hash, Then> Round<'a, I, Changed<Then>> {
    /// Keeps the focus on what can have it, as the page is now: goes where a layer that opens or closes, or the program by
    /// what it `asked`, sends it, and from a control that is gone or covered to its fallback. Says what the control where it
    /// landed declares for that, once for each landing. The program may send it on by that, [`HEARD`] times at most.
    pub fn follow<C: Clone>(
        self,
        page: Page<'_, I, C>,
        asked: Vec<Effect<I>>,
    ) -> Followed<'a, I, C, Then> {
        let Self { own, step } = self;
        let Changed { left, then } = step;
        let Some(left) = left.checked_sub(1) else {
            return Followed::Stays(Round { own, step: then });
        };
        let page = own.used(page);
        let landed = own.focus.follow(&page, asked);
        let command = landed.and_then(|id| page.on_focus.and_then(|on| on(id)));
        own.select.follow(&own.focus, &page);
        match command {
            Some(command) => {
                let step = Changed { left, then };
                Followed::Landed(command, Round { own, step })
            }
            None => Followed::Stays(Round { own, step: then }),
        }
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Acting> {
    /// Goes through what a person did, in order, until something comes of it, on the page as it is now. Where nothing more
    /// does, it settles where they are on that page, for it to be shown.
    ///
    /// A field takes what was typed while it's shown, so what comes after that and means something outside of it waits for the
    /// next frame, such as the Enter that sends the text.
    ///
    /// It comes to rest, whatever the program does meanwhile: the events were all there as the frame began, and each time it
    /// says something it has taken one of them, or closed a list that only another event can open again.
    pub fn next<C: Clone>(mut self, page: Page<'_, I, C>) -> Next<'a, I, C> {
        let own = &mut *self.own;
        let page = own.used(page);
        let events = std::mem::take(&mut own.input.events);
        let came = own.go_through(&events, &mut self.step, &page);
        own.input.events = events;
        match came {
            Some(Came::Command(command)) => Next::Command(command, self.change()),
            Some(Came::Focus) => Next::Focus(self.change()),
            None => {
                let later = own.input.events.split_off(self.step.next);
                own.typed.keep(later);
                own.settle(&page);
                Next::Rest(self.on(Rested))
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
    /// Has the frame shown by `show`, and what lies over all of it after that, and takes in what a person sees now.
    pub fn show(
        self,
        budget: &mut Budget,
        backend: &mut dyn Backend,
        show: impl FnOnce(&mut Ui<'_, I>),
    ) -> Round<'a, I, Seen> {
        let own = &mut *self.own;
        if own.typed.is_kept() {
            backend.wake();
        }
        if let Some(left) = own.pointer.hold(own.input.time) {
            backend.wake_after(left);
        }
        own.select.start_showing();
        let mut scene = Scene::default();
        let given = Given {
            input: &own.input,
            budget,
            facts: Facts {
                focus: &own.focus,
                pointer: &own.pointer,
                typed: &own.typed,
                scroll: &own.scroll,
                telling: &own.telling,
                #[cfg(feature = "contract")]
                ends: &own.ends,
                controls: &own.controls,
                last: &own.last,
                frame: own.frame,
            },
            scene: &mut scene,
            select: &mut own.select,
            hints: &mut own.hints,
        };
        let mut ui = Ui::new(given, backend);
        show(&mut ui);
        ui.show_over();
        own.last = scene;
        own.focus.shown();
        if own.select.close_unseen(&own.focus) {
            backend.wake();
        }
        self.on(Seen)
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Seen> {
    /// Tells an accessibility tool of the page that was shown, and hands out what was written in its fields, for the program.
    ///
    /// The tool is told first, for what was written may bring another page: a dialog that an answer closes there has its
    /// field drawn already, and nothing that the field would be in. What comes of it is drawn and told in the next frame.
    pub fn tell<C: Clone>(self, page: Page<'_, I, C>, backend: &mut dyn Backend) -> Wrote<'a, I> {
        let own = &mut *self.own;
        let drawn = Layers::new(&own.last.places, own.select.places(&own.focus));
        if own.ends.find(&page, &own.last.rooms, &drawn) {
            backend.wake();
        }
        let page = own.used(page);
        let described = std::mem::take(&mut own.last.described);
        let shown = Shown {
            focus: &own.focus,
            select: &own.select,
            places: &own.last.places,
            fields: &own.last.fields,
        };
        let listener = own.input.listener;
        own.telling
            .tell(&page, described, &shown, listener, backend);
        let edits = own.last.fields.take_edits();
        if edits.is_empty() {
            Wrote::Nothing(self.on(Told))
        } else {
            Wrote::Fields(edits, self.on(changed(Told)))
        }
    }
}

impl<I: Clone + PartialEq + Hash> Round<'_, I, Told> {
    /// Ends the frame, on the page as it is now. Asks for another where a person has to see something that this didn't show.
    pub fn end<C: Clone>(self, page: Page<'_, I, C>, backend: &mut dyn Backend) {
        let own = self.own;
        if own.last.fields.is_used() {
            // The field that is written in, or whose caret a key moves, comes into view in the next frame, as in a
            // browser, wherever it was scrolled to.
            own.focus.bring();
            backend.wake();
        }
        if !own.pointer.rests_on(own.reach(&own.used(page)).as_ref()) {
            // Something else has come under the pointer, and shows it in the next frame.
            backend.wake();
        }
    }
}
