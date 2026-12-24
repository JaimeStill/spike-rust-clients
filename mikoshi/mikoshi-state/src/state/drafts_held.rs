//! The drafts as the state holds them: which one the view writes in, what the drafts' events mean for the shell, and what
//! a delete does to them.

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};

use super::State;
use crate::command::{Address, NoticeKey, Refusal};
use crate::drafts::{Draft, Event, Unsent, UnsentId};
use crate::focus::{Focus, InView};
use crate::removal::Unsent as Fate;
use crate::request::Trouble;
use crate::view::{SessionView, View};

/// What shows.
impl State {
    /// The message being written where the client is.
    pub fn draft(&self) -> &str {
        self.here().map_or("", |here| self.drafts.text(here))
    }

    /// Why the message that is in the draft again came back. It is told for as long as the draft
    /// holds something that could be sent again.
    pub fn returned(&self) -> Option<&Trouble> {
        self.drafts.returned(self.here()?)
    }

    /// The messages from where the client is that weren't sent and lie beside the draft, in the order they were sent.
    pub fn unsent(&self) -> impl Iterator<Item = &Unsent> {
        let here = self.here().into_iter();
        here.flat_map(|here| self.drafts.apart(here))
    }

    /// Whether the view has words of a person's that would be out of sight with it: written there, or sent from there
    /// and not arrived, or on their way, which come back there when they don't arrive. A session has its conversation as well.
    pub(super) fn holds_words(&self) -> bool {
        self.here().is_some_and(|(address, _)| match address {
            Address::Session(..) => true,
            Address::New(_) => {
                let has_unsent = self.unsent().next().is_some();
                !self.draft().is_empty() || has_unsent || self.sent_to(address).is_some()
            }
        })
    }

    /// Whether the context that shows is known to be gone while the view stays for its words, so that they can go nowhere
    /// from here.
    pub fn is_cut_off(&self) -> bool {
        self.here().is_some() && self.path.error().is_some_and(Error::is_gone)
    }

    /// Where what a person writes in the view goes, where they can: the one place that says which views those are.
    pub(crate) fn here(&self) -> Option<Draft> {
        match &self.view {
            View::Sessions(_) => Some((Address::New(self.selected), None)),
            View::Session(SessionView { session, agent }) => {
                Some((Address::Session(self.selected, *session), *agent))
            }
            _ => None,
        }
    }

    /// What deleting a context does to the messages that were written in a chat and not sent.
    pub(super) fn unsent_in(&self, gone: ContextId) -> Fate {
        let path = self.path.shown().map_or(&[][..], Path::contexts);
        let on_path = |id| path.iter().position(|it| it.id() == id);
        let of = |at: ContextId| {
            let is_under = on_path(gone).is_some_and(|gone| on_path(at) > Some(gone));
            if at == gone || is_under || self.tree.is_below(at, gone) {
                Fate::Goes
            } else if at == ContextId::ROOT
                || on_path(at).is_some()
                || self.tree.names(at).is_some()
            {
                Fate::Stays
            } else {
                Fate::MayGo
            }
        };
        self.drafts.contexts().map(of).max().unwrap_or_default()
    }
}

/// What a person does.
impl State {
    pub(super) fn check_message(&self) -> Result<(), Refusal> {
        self.here().map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn write_message(&mut self, text: String) {
        if let Some(here) = self.here() {
            let event = self.drafts.write(here, text);
            self.take_draft_events(event);
        }
    }

    /// One of those that [show](Self::unsent), as it goes again.
    fn again(&self, id: UnsentId) -> Result<(Address, NewMessage), Refusal> {
        let unsent = self.unsent().find(|it| it.id() == id);
        unsent.and_then(Unsent::again).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_send_again(&self, id: UnsentId) -> Result<(), Refusal> {
        let (address, message) = self.again(id)?;
        self.check_say(address, &message)
    }

    /// Sends a message that wasn't sent once more, alone. What is written beside it stays as it is.
    pub(super) fn send_again(&mut self, id: UnsentId) -> Result<(), Refusal> {
        let (address, message) = self.again(id)?;
        let event = self.drafts.take_apart(id);
        self.take_draft_events(event);
        self.send_message(address, message);
        Ok(())
    }

    pub(super) fn check_unsent(&self, id: UnsentId) -> Result<(), Refusal> {
        self.again(id).map(|_| ())
    }

    /// Its text can go into the draft where that shows, which that of a session does once it is read.
    pub(super) fn check_edit_unsent(&self, id: UnsentId) -> Result<(), Refusal> {
        self.check_unsent(id)?;
        let is_read = match self.here() {
            Some((Address::Session(_, session), _)) => {
                let chat = self.chat(session);
                chat.is_some_and(|chat| chat.thread.shown().is_some())
            }
            _ => true,
        };
        is_read.then_some(()).ok_or(Refusal::NotRead)
    }

    pub(super) fn edit_unsent(&mut self, id: UnsentId) {
        let event = self.drafts.edit(id);
        self.take_draft_events(event);
        self.request_focus(Focus::View(InView::Message));
    }

    pub(super) fn discard_unsent(&mut self, id: UnsentId) {
        let event = self.drafts.take_apart(id);
        self.take_draft_events(event);
    }

    /// Leaves a notice of a message in doubt where the client is, since the person goes elsewhere.
    pub(super) fn leave_doubt(&mut self) {
        if let Some(here) = self.here() {
            self.note_doubt(here);
        }
    }

    fn note_doubt(&mut self, to: Draft) {
        let (Address::Session(_, session), agent) = to else {
            return;
        };
        if let Some(what) = self.drafts.doubt(to).map(|it| it.of_message().to_string()) {
            self.set_wrong((session, agent), NoticeKey::Unsent(session, agent), &what);
        }
    }
}

/// What comes of it.
impl State {
    /// Takes the messages in doubt that a session shows to have arrived out of their drafts again.
    pub(super) fn settle_doubts(&mut self, session: SessionId) {
        let mut chats = self.chats.iter();
        let chat = chats.find(|chat| chat.id == session);
        if let Some(thread) = chat.and_then(|chat| chat.thread.shown()) {
            let events = self.drafts.settle(session, thread);
            self.take_draft_events(events);
        }
    }

    /// Does what the drafts' events say: the notice that a message came back goes, and one that arrived is told.
    pub(super) fn take_draft_events(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            let (Event::Forgotten((address, agent))
            | Event::Arrived {
                to: (address, agent),
                ..
            }) = event;
            let Address::Session(_, session) = address else {
                continue;
            };
            self.notices.clear(&NoticeKey::Unsent(session, agent));
            if self.here() != Some((address, agent)) {
                // Another there may be in doubt still.
                self.note_doubt((address, agent));
            }
            // The last that was told is that no answer came, and that is over.
            match event {
                Event::Forgotten(_) => {}
                Event::Arrived { is_changed, .. } if is_changed => {
                    self.tell_of(session, &Trouble::Arrived.to_string());
                }
                Event::Arrived { .. } => self.tell_of(session, "Your message did arrive."),
            }
        }
    }
}
