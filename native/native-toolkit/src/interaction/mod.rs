//! What happens between a person and a page.
//!
//! [`Interaction`] is where a person is: what has the focus, where the pointer is, what they are typing, and what they have
//! seen. It does nothing by itself, as a protocol's state machine that does no input or output: whoever drives it hands it
//! what happened and the page there is, and does what it says. It never calls the program, and gets the backend only to
//! show, to tell a tool, and to ask for another frame.
//!
//! One frame is a [`Round`] of it, and the types keep its order: each step takes the one before, so none can be left out,
//! done twice, or done too early. A round that is dropped halfway leaves everything as it was by then, and the next begins
//! as any does; what a person did in it that wasn't asked for is lost.
//!
//! | Step | What it does | What can be asked of it |
//! |---|---|---|
//! | [`Interaction::begin`] | Takes in what happened | [`Round::next`], as often as it says something |
//! | [`Round::rest`] | Settles where a person is, on the page that came of that | |
//! | [`Round::show`] | Has the frame shown, and takes it in | |
//! | [`Round::tell`] | Tells an accessibility tool of it, and hands out what was written in it | |
//! | [`Round::end`] | Asks for another frame, where one is wanted | |
//!
//! Before the third step and after the fourth, [`Round::follow`] keeps the focus on a page that has changed.

mod event;

use crate::ends::Ends;
use crate::focus::{Effect, Focus};
use crate::hint::Hints;
use crate::places::Layers;
use crate::pointer::Pointer;
use crate::scene::Scene;
use crate::scroll::Scroll;
use crate::select::{self, Select};
use crate::telling::{Shown, Telling};
use crate::typed::Typed;
use crate::ui::{Facts, Given};
use crate::{Backend, Budget, Control, Input, Page, Ui, Wheel};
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

/// What a person did is being done.
pub(crate) struct Acting {
    /// Which of the events is next.
    next: usize,
}

/// All of that is done, and nothing is shown of it yet.
pub(crate) struct Done;

/// It is shown.
pub(crate) struct Seen;

/// A tool was told of it.
pub(crate) struct Told;

/// The steps at which the program may have changed the page, which the focus then follows.
pub(crate) trait Changes {}
impl Changes for Acting {}
impl Changes for Told {}

/// What came of what a person did.
pub(crate) enum Next<C> {
    /// The program is asked for this.
    Command(C),
    /// The focus went elsewhere.
    Focus,
}

impl<I: Clone + PartialEq + Hash> Interaction<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.focus.id()
    }

    /// Begins a frame with what happened since the last, after what waited for this one.
    pub fn begin(&mut self, input: Input) -> Round<'_, I, Acting> {
        self.input = input;
        self.typed.start_frame(&mut self.input.events);
        self.telling.start_frame();
        self.pointer.start_frame();
        self.scroll.start_frame();
        self.focus.start_frame();
        self.frame += 1;
        let step = Acting { next: 0 };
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

impl<I: Clone + PartialEq + Hash, Step: Changes> Round<'_, I, Step> {
    /// Keeps the focus on what can have it, as the page is now: goes where a layer that opens or closes, or the program,
    /// sends it, and from a control that is gone or covered to its fallback. Says what the control where it landed declares
    /// for that, once for each landing. The program may send it on by that, so this is asked again after it.
    pub fn follow<C: Clone>(&mut self, page: Page<'_, I, C>, asked: Vec<Effect<I>>) -> Option<C> {
        let own = &mut *self.own;
        let page = own.used(page);
        let landed = own.focus.follow(&page, asked);
        let command = landed.and_then(|id| page.on_focus.and_then(|on| on(id)));
        own.select.follow(&own.focus, &page);
        command
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Acting> {
    /// What happened, with what waited.
    pub fn input(&self) -> &Input {
        &self.own.input
    }

    /// Goes through what a person did, in order, until something comes of it, on the page as it is now.
    ///
    /// It ends, whatever the program does meanwhile: the events were all there as the frame began, and each time it says
    /// something it has taken one of them, or closed a list that only another event can open again.
    pub fn next<C: Clone>(&mut self, page: Page<'_, I, C>) -> Option<Next<C>> {
        let page = self.own.used(page);
        let events = std::mem::take(&mut self.own.input.events);
        let next = self.own.go_through(&events, &mut self.step.next, &page);
        self.own.input.events = events;
        next
    }

    /// Settles where a person is on the page that came of what they did, for it to be shown. What wasn't gone through waits
    /// for the next frame: a field takes what was typed while it's shown, so what comes after that and means something
    /// outside of it comes later, such as the Enter that sends the text.
    pub fn rest<C: Clone>(self, page: Page<'_, I, C>) -> Round<'a, I, Done> {
        let own = &mut *self.own;
        let page = own.used(page);
        own.end_event();
        own.typed.keep(own.input.events.split_off(self.step.next));
        if !own.input.held && !own.typed.is_kept() {
            // It ended where we weren't told.
            own.pointer.let_go(None);
        }
        own.pointer.follow(&page);
        own.pointer.rest_on(own.reach(&page));
        own.aim_wheel();
        own.scroll.follow(&page);
        own.select.settle(&own.focus, &page);
        own.controls = page.plain();
        self.on(Done)
    }
}

impl<'a, I: Clone + PartialEq + Hash> Round<'a, I, Done> {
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
    /// Tells an accessibility tool of the page that was shown, and hands out what was written in its fields, for the program:
    /// each field with what it says now.
    ///
    /// The tool is told first, for what was written may bring another page: a dialog that an answer closes there has its
    /// field drawn already, and nothing that the field would be in. What comes of it is drawn and told in the next frame.
    pub fn tell<C: Clone>(
        self,
        page: Page<'_, I, C>,
        backend: &mut dyn Backend,
    ) -> (Round<'a, I, Told>, Vec<(I, String)>) {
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
        (self.on(Told), edits)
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
