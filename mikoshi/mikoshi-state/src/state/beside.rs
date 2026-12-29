//! The chats beside the view, in a layout that shows both [areas](crate::area) at once.
//!
//! With room for one, [the view](State::view) is all that is open, whichever area it is in. With room for both, the chats have
//! a place of their own beside it, always: the list of all, a new one, or a chat. A chat is then never the view. Whoever asks
//! which chat a person sees asks [`talk`](State::talk), wherever that stands.

use mikoshi_domain::id::ContextId;

use super::State;
use crate::area::{Area, Areas, Talk};
use crate::command::Address;
use crate::focus::{Focus, InView};
use crate::location::Location;
use crate::view::{SessionView, View};

/// What shows of the chats beside the view. Its context is its own: another one may be selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Beside {
    pub(super) talk: Talk,
    /// Whether a person opened it last, and not the view: neither an answer nor an event says so. It is what shows once there is room for one, where they are in neither.
    pub(super) is_last: bool,
}

/// What shows.
impl State {
    /// What shows of the chats beside the view, in a layout that has both.
    pub fn beside(&self) -> Option<Location> {
        self.beside.map(|it| it.talk.location())
    }

    /// The one place of the chats that shows, beside the view or as the view.
    pub(crate) fn talk(&self) -> Option<Talk> {
        let beside = self.beside.map(|it| it.talk);
        beside.or_else(|| Talk::read(&self.view_place()))
    }

    /// The session that shows, and its context.
    pub(crate) fn session_shown(&self) -> Option<(ContextId, SessionView)> {
        match self.talk()? {
            Talk::One(context, view) => Some((context, view)),
            Talk::All | Talk::New(_) => None,
        }
    }

    /// Where the view is, whatever is beside it.
    pub fn view_place(&self) -> Location {
        self.view.location(self.selected)
    }

    /// A control of the chats that show, where these stand.
    pub(super) fn in_chat(&self, control: InView) -> Focus {
        match self.beside {
            Some(_) => Focus::Chat(control),
            None => Focus::View(control),
        }
    }
}

/// Coming and going.
impl State {
    /// What has the focus in a chat has it in the chat's new place too, so that a person who is typing there types on.
    pub(super) fn set_areas(&mut self, areas: Areas, focus: Focus) {
        if areas == self.areas {
            return;
        }
        self.areas = areas;
        let was = focus.clone();
        // First there is one part, as in a layout that has room for no more, and then those that this one has.
        let focus = self.part_from_opened(focus);
        let focus = self.part_from_beside(focus);
        self.fit_list();
        let mut focus = self.part_from_list(focus);
        self.open_again();
        if areas == Areas::Both {
            self.unfold_chats();
            let was_chat = self.talk().is_some();
            self.show_both();
            focus = match focus {
                Focus::View(control) if was_chat => Focus::Chat(control),
                focus => focus,
            };
        }
        if focus != was {
            self.request_focus(focus);
        }
    }

    /// Has one of the two stand alone, where both did, and says where the focus is then.
    fn part_from_beside(&mut self, focus: Focus) -> Focus {
        let Some(beside) = self.beside else {
            return focus;
        };
        match focus {
            Focus::Chat(control) => {
                self.show_the_chat(beside.talk);
                return Focus::View(control);
            }
            Focus::View(_) => self.show_the_view(beside.talk),
            _ if beside.is_last => self.show_the_chat(beside.talk),
            _ => self.show_the_view(beside.talk),
        }
        focus
    }

    /// Has the chats stand beside the view from now on. What shows stays, and the other area shows what a person was at last
    /// in it.
    fn show_both(&mut self) {
        let Some(talk) = self.talk() else {
            let left = self.left.at(Area::Chats).and_then(Talk::read);
            let talk = left.unwrap_or(Talk::All);
            let is_last = false;
            self.beside = Some(Beside { talk, is_last });
            self.open_chat();
            return;
        };
        let is_last = true;
        self.beside = Some(Beside { talk, is_last });
        let left = self.left.at(Area::Files).cloned();
        let left = left.unwrap_or(Location::Context(self.selected));
        self.visits += 1;
        match self.kept_at(&left) {
            // As it was, and where it was scrolled to.
            Some((number, view)) => {
                self.turn_to(left.context(), view, None);
                self.view.ask_again();
                self.step = number;
            }
            None => {
                self.turn_to(left.context(), View::at(left), None);
                self.step = self.visits;
            }
        }
        self.begin_stages();
    }

    /// Has what stood beside the view stand alone from now on. The view is where the person left it.
    fn show_the_chat(&mut self, talk: Talk) {
        self.left.note(self.view_place());
        self.beside = None;
        let place = talk.location();
        self.turn_to(place.context(), View::at(place), None);
        self.visits += 1;
        self.step = self.visits;
    }

    /// Has the view stand alone from now on. What stood beside it is where the person left it.
    fn show_the_view(&mut self, talk: Talk) {
        self.leave_talk();
        self.left.note(talk.location());
        self.beside = None;
        self.drafts.forget_discarded();
        self.drop_chats();
    }

    /// Has these chats show beside the view, read again where they showed already, and leaves the view as it is. An answer does
    /// that too, so it says nothing of where the person is, and closes nothing.
    pub(super) fn turn_beside(&mut self, talk: Talk) {
        let Some(beside) = self.beside else {
            return;
        };
        if beside.talk != talk {
            self.leave_talk();
        }
        let before = self.address_here();
        self.beside = Some(Beside { talk, ..beside });
        if self.address_here() != before {
            self.drafts.forget_discarded();
        }
        self.open_chat();
    }

    /// Where a person's words go that they write here.
    pub(super) fn address_here(&self) -> Option<Address> {
        self.here().map(|(address, _)| address)
    }

    /// Opens what a person asked for beside the view, as a new step of the history. The focus goes to it from wherever that
    /// was, but not where they only turned to another agent of the same session, whose choice they may be at.
    pub(super) fn open_beside(&mut self, talk: Talk) {
        let before = self.talk();
        if before == Some(Talk::All) && talk == Talk::All {
            self.conversations.ask_anew();
        }
        let session = |talk: Talk| talk.session().map(|it| (it.session, it.agent));
        let sides = before.and_then(session).zip(session(talk));
        let is_side = sides.is_some_and(|(one, other)| one.0 == other.0 && one.1 != other.1);
        self.lead(talk.location());
        if let Some(beside) = &mut self.beside {
            beside.is_last = true;
        }
        self.uncover();
        if !is_side {
            self.request_focus(Focus::Chat(InView::Top));
        }
    }
}
