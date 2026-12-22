//! What a person writes to an agent: one text for each place they write in.
//!
//! A draft goes with its message when that is sent, and comes back when the message doesn't arrive.
//!
//! # A message that nobody knows of
//!
//! The service gives a message no id that this client could ask about, and takes the same words twice. So one whose
//! send got no answer goes back to its draft and is in doubt there. The doubt is the draft's: what is sent from
//! another draft doesn't touch it. It ends in one of three ways:
//!
//! - A read shows that the agent it was for was told its words more often than before the send. Then it arrived, and
//!   the draft gives it up. Where the person has changed its words since, theirs stay, and they are told.
//! - The person sends from that draft, knowing of the doubt.
//! - The person clears the draft and writes something else.
//!
//! What stays in doubt until one of the last two:
//!
//! - a message to an agent whose turns weren't all read when it was sent, since nobody knows how often they held it;
//! - one that waits at the service while the same words to another agent of the session are in doubt too, until an
//!   agent takes it, since the service's queue doesn't say for whom a message is.
//!
//! The same words sent from another window can't be told from one's own, and end the doubt.

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::id::{SessionId, SubagentId};

use super::State;
use crate::command::{Address, NoticeKey, Refusal};
use crate::request::Trouble;
use crate::view::{SessionView, View};

/// Where a text that a person writes goes.
pub(super) type Draft = (Address, Option<SubagentId>);

/// A message that came back to its draft.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Returned {
    pub(super) message: NewMessage,
    /// Why it did.
    pub(super) trouble: Trouble,
    /// How often its agent had been told the same words before, where that was known.
    pub(super) known: Option<usize>,
    /// What the draft held when the person cleared it, while it is empty.
    pub(super) cleared: Option<String>,
}

impl Returned {
    fn is_in_doubt(&self) -> bool {
        self.trouble.may_be_done() && self.trouble != Trouble::Arrived
    }
}

impl State {
    /// Why the message that was last sent from where the client is came back. It is told for as long as the draft
    /// holds something that could be sent again.
    pub fn returned(&self) -> Option<&Trouble> {
        let here = self.here().filter(|_| !self.draft().is_empty())?;
        let mut returned = self.returned.iter();
        let found = returned.find(|(to, _)| *to == here);
        found.map(|(_, it)| &it.trouble)
    }

    /// Notes why a message came back to `to`.
    pub(super) fn note_returned(&mut self, to: Draft, returned: Returned) {
        self.returned.retain(|(known, _)| *known != to);
        self.returned.push((to, returned));
    }

    /// Whether a message that came back is in a draft of this session, and whether one of those is in doubt.
    pub(super) fn has_returned(&self, session: SessionId) -> bool {
        self.returned.iter().any(|(to, _)| is_in(*to, session))
    }

    pub(super) fn is_in_doubt(&self, session: SessionId) -> bool {
        self.doubts(session).next().is_some()
    }

    fn doubts(&self, session: SessionId) -> impl Iterator<Item = &(Draft, Returned)> {
        let returned = self.returned.iter();
        returned.filter(move |(to, it)| is_in(*to, session) && it.is_in_doubt())
    }

    /// Ends what is told of a draft, since the person goes on from there. What was in doubt may still arrive, and
    /// then it is no sign of the same words from another draft.
    pub(super) fn forget_returned(&mut self, to: Draft) {
        let Some(place) = self.returned.iter().position(|(known, _)| *known == to) else {
            return;
        };
        let (_, ended) = self.returned.remove(place);
        self.clear_unsent(to);
        if ended.is_in_doubt() {
            for (_, other) in self.returned.iter_mut().filter(|(it, _)| it.0 == to.0) {
                if other.message.text() == ended.message.text() {
                    other.known = other.known.map(|known| known + 1);
                }
            }
        }
    }

    fn clear_unsent(&mut self, (address, agent): Draft) {
        if let Address::Session(_, session) = address {
            self.notices.clear(&NoticeKey::Unsent(session, agent));
        }
    }

    /// Takes the messages in doubt that a session shows to have arrived out of their drafts again.
    pub(super) fn settle_doubts(&mut self, session: SessionId) {
        let thread = self.chat(session).and_then(|chat| chat.thread.shown());
        let Some(thread) = thread else {
            return;
        };
        let has_arrived = |(to, it): &&(Draft, Returned)| {
            let mut others = self.doubts(session).filter(|(other, _)| other != to);
            let has_rival = others.any(|(_, other)| other.message.text() == it.message.text());
            let told = thread.told(&it.message);
            let now = told.sure + if has_rival { 0 } else { told.unclear };
            it.known.is_some_and(|known| now > known)
        };
        let arrived = self.doubts(session).filter(has_arrived);
        let arrived: Vec<Draft> = arrived.map(|(to, _)| *to).collect();
        for to in arrived {
            self.note_arrived(to);
        }
    }

    fn note_arrived(&mut self, to: Draft) {
        let Some(place) = self.returned.iter().position(|(known, _)| *known == to) else {
            return;
        };
        let (_, mut returned) = self.returned.remove(place);
        self.clear_unsent(to);
        if !self.take_away(to, returned.message.text()) {
            returned.trouble = Trouble::Arrived;
            self.returned.push((to, returned));
        }
    }

    /// The message being written where the client is.
    pub fn draft(&self) -> &str {
        let draft = self.here().and_then(|here| self.draft_for(here));
        draft.unwrap_or_default()
    }

    pub(super) fn here(&self) -> Option<Draft> {
        match &self.view {
            View::Sessions(_) => Some((Address::New(self.selected), None)),
            View::Session(SessionView { session, agent }) => {
                Some((Address::Session(self.selected, *session), *agent))
            }
            _ => None,
        }
    }

    pub(super) fn draft_for(&self, to: Draft) -> Option<&str> {
        let found = self.drafts.iter().find(|(known, _)| *known == to);
        found.map(|(_, text)| text.as_str())
    }

    pub(super) fn set_draft(&mut self, to: Draft, text: String) {
        self.drafts.retain(|(known, _)| *known != to);
        if !text.is_empty() {
            self.drafts.push((to, text));
        }
    }

    /// Puts a text back where it was written, before whatever was written there since.
    pub(super) fn give_back(&mut self, to: Draft, text: &str) {
        let text = match self.draft_for(to) {
            None => text.to_owned(),
            Some(since) => joined(text, since),
        };
        self.set_draft(to, text);
    }

    /// Takes a text out of the draft that starts with it, and says whether it did. One that was changed since is
    /// what the person wrote, and stays.
    pub(super) fn take_away(&mut self, to: Draft, text: &str) -> bool {
        let rest = match self.draft_for(to) {
            Some(draft) if draft == text => String::new(),
            Some(draft) => match draft.strip_prefix(&joined(text, "")) {
                Some(rest) => rest.to_owned(),
                None => return false,
            },
            None => return false,
        };
        self.set_draft(to, rest);
        true
    }

    pub(super) fn check_message(&self) -> Result<(), Refusal> {
        self.here().map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn write_message(&mut self, text: String) {
        let Some(here) = self.here() else {
            return;
        };
        // A draft that was cleared may be filled again, by undoing that or by pasting, and then what came back there is
        // still what it was. Other words are another message.
        let held = self.draft_for(here).map(str::to_owned);
        let mut returned = self.returned.iter_mut();
        if let Some((_, returned)) = returned.find(|(to, _)| *to == here) {
            if text.is_empty() {
                returned.cleared = held.or(returned.cleared.take());
            } else if let Some(cleared) = returned.cleared.take()
                && !text.starts_with(&cleared)
            {
                self.forget_returned(here);
            }
        }
        self.set_draft(here, text);
    }
}

fn is_in((address, _): Draft, session: SessionId) -> bool {
    matches!(address, Address::Session(_, id) if id == session)
}

fn joined(first: &str, then: &str) -> String {
    format!("{first}\n\n{then}")
}
