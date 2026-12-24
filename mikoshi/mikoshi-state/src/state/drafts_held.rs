//! The drafts as the state holds them: which one the view writes in, what the drafts' events mean for the shell, and what
//! a delete does to them.

use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};

use super::State;
use crate::command::{Address, NoticeKey, Refusal};
use crate::drafts::{Draft, Event};
use crate::removal::Unsent;
use crate::request::Trouble;
use crate::view::{SessionView, View};

/// What shows.
impl State {
    /// The message being written where the client is.
    pub fn draft(&self) -> &str {
        self.here().map_or("", |here| self.drafts.text(here))
    }

    /// Why the message that was last sent from where the client is came back. It is told for as long as the draft
    /// holds something that could be sent again.
    pub fn returned(&self) -> Option<&Trouble> {
        self.drafts.returned(self.here()?)
    }

    /// Whether the view has words of a person's that would be out of sight with it: written there, or sent from there
    /// and on their way, which come back there when they don't arrive. A session has its conversation as well.
    pub(super) fn holds_words(&self) -> bool {
        self.here().is_some_and(|(address, _)| match address {
            Address::Session(..) => true,
            Address::New(_) => !self.draft().is_empty() || self.sent_to(address).is_some(),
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
    pub(super) fn unsent_in(&self, gone: ContextId) -> Unsent {
        let path = self.path.shown().map_or(&[][..], Path::contexts);
        let on_path = |id| path.iter().position(|it| it.id() == id);
        let of = |at: ContextId| {
            let is_under = on_path(gone).is_some_and(|gone| on_path(at) > Some(gone));
            if at == gone || is_under || self.tree.is_below(at, gone) {
                Unsent::Goes
            } else if at == ContextId::ROOT
                || on_path(at).is_some()
                || self.tree.names(at).is_some()
            {
                Unsent::Stays
            } else {
                Unsent::MayGo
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

    /// Leaves a notice of the message in doubt in the draft that shows, since the person goes elsewhere.
    pub(super) fn leave_doubt(&mut self) {
        let Some((Address::Session(_, session), agent)) = self.here() else {
            return;
        };
        let doubt = self.returned().filter(|trouble| trouble.may_be_done());
        if let Some(what) = doubt.map(|trouble| trouble.of_message().to_string()) {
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
            // The last that was told is that no answer came, and that is over.
            match event {
                Event::Forgotten(_) => {}
                Event::Arrived { is_whole: true, .. } => {
                    self.tell_of(session, "Your message did arrive.");
                }
                Event::Arrived { .. } => self.tell_of(session, &Trouble::Arrived.to_string()),
            }
        }
    }
}
