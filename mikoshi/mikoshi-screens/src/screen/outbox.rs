//! What the state hands on each frame, its outbox: what a person is told, where it asks the focus to go, and what it asks
//! of the system: its clipboard, and its dialog for files or for a place.

use super::names::{name, offered};
use super::{Command, Id, Screen};
use crate::Feed;
use mikoshi_domain::id::SessionId;
use mikoshi_domain::items::Item;
use mikoshi_state::command::{Command as Asked, Pick, Refusal};
use mikoshi_state::focus::{Focus, InHeader, InView, Offer};
use mikoshi_state::state::{Event as Happened, State};
use native_frame::Effect;
use native_surface::{Backend, Dialog, Event, Input};
use std::cell::Cell;
use std::time::Duration;

/// What the system's dialog for files is titled.
const PICK: &str = "Choose files to upload";
/// What the one that asks where to save a file is titled.
const PLACE: &str = "Save the file";
/// What is said where such a dialog is open already.
const IS_OPEN: &str = "The system's dialog for files is open already.";

/// How long what happened stays told, in seconds: a tool has long heard it by then, as it comes.
const TOLD: f64 = 10.0;

/// What the system is asked: its dialog for files or for a place, and its clipboard.
#[derive(Clone, PartialEq)]
pub(super) enum Ask {
    /// To open, where none is open.
    Open,
    /// To open, where none is open, for the place to save this to.
    Place(Box<Item>),
    /// To close the one for files, where it is open.
    Close,
    /// To take this text.
    Copy(String),
}

/// What a view says of what failed, and of how it stands.
pub(super) type InPlace = (Option<String>, String);

/// The last of something told, and which it is of all that were told: each is another node, since a tool tells a
/// live node when it comes or its name changes, and the same told again would change nothing.
#[derive(Default)]
pub(super) struct Told {
    last: Option<(u64, String)>,
    /// How many were told, also of those that have ended.
    count: u64,
    /// Since when, in the window's seconds, a frame's tree has held the last: it does once that frame is drawn. Until
    /// then, more is joined onto it, so that two told within one frame are both heard.
    since: Option<f64>,
    /// Whether that is [long enough](native_view::Pressing::left_since) ago, as this frame begins: a person has seen it.
    has_stood: bool,
}

impl Told {
    /// Tells `text` anew.
    pub(super) fn tell(&mut self, text: String) {
        self.count += 1;
        self.last = Some((self.count, text));
        self.since = None;
        self.has_stood = false;
    }

    /// Tells `text` with what no frame's tree has held yet.
    pub(super) fn add(&mut self, text: &str) {
        match &mut self.last {
            Some((_, last)) if self.since.is_none() => {
                last.push(' ');
                last.push_str(text);
            }
            _ => self.tell(text.to_owned()),
        }
    }

    /// Ends telling: nothing is said now.
    pub(super) fn clear(&mut self) {
        self.last = None;
    }

    /// Notes that the frame drawn at `now` shows what is told now, and says since when one did.
    pub(super) fn stand(&mut self, now: f64) -> Option<f64> {
        self.last.as_ref()?;
        Some(*self.since.get_or_insert(now))
    }

    /// Notes that the tree of the frame drawn at `now` holds what is told now, and ends that after [`TOLD`]: it is what
    /// happened, which needn't be so any more, and a tool that a person reads the page with would find it there for good.
    /// Returns how long it is told still.
    pub(super) fn was_told(&mut self, now: f64) -> Option<Duration> {
        let left = self.stand(now)? + TOLD - now;
        if left <= 0.0 {
            self.clear();
            return None;
        }
        Some(Duration::from_secs_f64(left))
    }

    /// What is told now, by its id.
    pub(super) fn paged(&self) -> Option<(u64, &str)> {
        let (number, said) = self.last.as_ref()?;
        Some((*number, said))
    }
}

/// Why something couldn't be done, and what that was.
pub(super) struct Refused {
    why: Refusal,
    /// The command, or none for what a control or a key offers and can't do.
    command: Option<Asked>,
}

impl Refused {
    /// Whether `state` refuses it still, for the same reason.
    fn holds(&self, state: &State) -> bool {
        let is_it = |offer: Option<Refusal>| offer.as_ref() == Some(&self.why);
        if let Some(command) = &self.command {
            return is_it(state.check(command).err());
        }
        let is_offered = |at: &Focus| {
            let found = Cell::new(false);
            if let Some(control) = state.control(at) {
                control.kind.map(|offer| {
                    found.set(found.get() || is_it(offer.err()));
                });
            }
            found.get()
        };
        let mut shortcuts = state.shortcuts().into_iter();
        let mut ways = [Asked::Back, Asked::Forward].into_iter();
        ways.any(|way| is_it(state.check(&way).err()))
            || shortcuts.any(|it| is_it(it.command.err()))
            || state.order().iter().any(is_offered)
    }
}

impl<F: Feed> Screen<F> {
    /// Tells why something can't be done: `command`, or without one what a control offers. What is asked again is told
    /// again, and what is typed on isn't: each letter asks for the same, and it is told once for as long as it holds.
    pub(super) fn tell_refused(&mut self, why: Refusal, command: Option<Asked>) {
        let known = self.refused.as_ref().filter(|it| it.why == why);
        let is_told = match (known.map(|it| &it.command), &command) {
            (Some(Some(Asked::Write(told, _))), Some(Asked::Write(field, _))) => told == field,
            _ => false,
        };
        if !is_told {
            self.refusal.tell(why.to_string());
        }
        let refused = Refused { why, command };
        // What only this attempt could show has no end to wait for.
        self.refused = Some(refused).filter(|it| it.holds(self.feed.state()));
    }

    /// Ends showing it once the pointer or a finger goes down anywhere: a person has seen it, and goes on. One that came as a
    /// press was on its way, sooner than a second press follows a first, stays. What it was goes on being known, so that a
    /// letter that asks for the same doesn't tell it again.
    pub(super) fn press_on(&mut self, input: &Input) {
        let since = self.refusal.since;
        self.refusal.has_stood =
            since.is_some_and(|since| self.pressing.left_since(since).is_none());
        let mut events = input.events.iter();
        if self.refusal.has_stood && events.any(|it| matches!(it, Event::Down { .. })) {
            self.refusal.clear();
        }
    }

    /// What Escape does where the state has this for it: it takes what is on top and came last, so what is told goes first, once
    /// it has stood, and also where there is nothing else.
    pub(super) fn leaves(&self, own: Option<Offer>) -> Option<Command> {
        let end = self.refusal.paged().map(|_| Command::EndRefusal);
        match own {
            Some(own) if end.is_none() || !self.refusal.has_stood => Some(offered(own)),
            _ => end,
        }
    }

    /// Ends telling it once it holds no more, as when the message before has been sent.
    pub(super) fn end_refusal(&mut self) {
        let state = self.feed.state();
        if self.refused.take_if(|it| !it.holds(state)).is_some() {
            self.refusal.clear();
        }
    }

    /// Passes on, in order, what the state asked of the clipboard and of the system's dialog for files. The backend alone
    /// knows whether that is open, which the person may have closed, and answers each ask once.
    pub(super) fn ask_system(&mut self, backend: &mut dyn Backend) {
        // An ask that was taken back waits until a frame hears so, and another may be made by then.
        let mut was_closed = false;
        for ask in std::mem::take(&mut self.asks) {
            let is_open = backend.is_picking() && !was_closed;
            match ask {
                Ask::Copy(text) => backend.copy(text),
                // The dialog for a place is no part of the one that wanted files, so it stands when that goes.
                Ask::Close if backend.is_placing() => {}
                Ask::Close => {
                    backend.pick(None);
                    was_closed = true;
                }
                Ask::Open | Ask::Place(_) if is_open => self.tell_once(IS_OPEN),
                Ask::Open => {
                    backend.pick(Some(Dialog::files(PICK)));
                    was_closed = false;
                }
                Ask::Place(item) => {
                    backend.pick(Some(Dialog::place(PLACE, item.file_name())));
                    self.placing = Some(item);
                    was_closed = false;
                }
            }
        }
    }

    /// Takes the state's outbox: what a person is told is told, and where the state asks the focus to go is the
    /// toolkit's, which owns it, as is giving a place that has come back its focus.
    pub(super) fn take_events(&mut self) -> Vec<Effect<Id>> {
        let mut told = Vec::new();
        let mut asked = Vec::new();
        for event in self.feed.events() {
            match event {
                Happened::FocusRequested(at) => {
                    if at == Focus::Header(InHeader::Search) {
                        self.begin_search();
                    }
                    asked.extend(name(&at).map(Effect::Focus));
                }
                Happened::FocusReturned { from, to } => {
                    let ends = name(&from).zip(name(&to));
                    asked.extend(ends.map(|(from, to)| Effect::Return { from, to }));
                }
                Happened::Reported(_) | Happened::Told(_) => {
                    let in_dialog = self.feed.state().trouble();
                    let said = event.told();
                    // The open dialog says it already, as an alert, and shows it.
                    if said.is_some() && said == in_dialog {
                        self.has_trouble_come = true;
                    } else {
                        told.extend(said);
                    }
                }
                Happened::ToldOf {
                    session,
                    what,
                    text,
                } => {
                    if !self.says_in_place(session, &what) {
                        told.push(text);
                    }
                }
                Happened::PickWanted(Pick::Files(_)) => self.asks.push(Ask::Open),
                Happened::PickOver => {
                    self.asks.push(Ask::Close);
                    // It came to the dialog that has gone.
                    self.came = None;
                }
                Happened::CopyWanted(text) => self.asks.push(Ask::Copy(text)),
                Happened::FilesCame(came) => self.came = Some(came),
                Happened::PickWanted(Pick::Place(item)) => self.asks.push(Ask::Place(item)),
            }
        }
        if !told.is_empty() {
            self.said.add(&told.join(" "));
        }
        asked.extend(self.goes_to.take());
        asked.extend(self.returned.take().map(Effect::Restore));
        asked
    }

    /// Whether the session shows and comes to say this where it says how it stands or what failed. Those are live, so they tell
    /// of it themselves; under a dialog or the drawer they don't, nor where they said the same before.
    fn says_in_place(&self, session: SessionId, what: &str) -> bool {
        let state = self.feed.state();
        let shows = state.shown_chat().is_some_and(|it| it.id() == session);
        let says = |(failed, stands): &InPlace| failed.as_deref() == Some(what) || stands == what;
        shows
            && !state.covers(&Focus::View(InView::Top))
            && says(&self.in_place())
            && !says(&self.was_in_place)
    }

    /// What the view says now of what failed, and of how it stands.
    pub(super) fn in_place(&self) -> InPlace {
        (self.fails_now(), self.stands_now())
    }

    /// What happened last that a person is to hear of, for tests.
    #[cfg(feature = "testing")]
    pub fn said(&self) -> Option<&str> {
        self.said.paged().map(|(_, said)| said)
    }
}
