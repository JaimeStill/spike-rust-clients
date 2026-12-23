//! What a person writes to an agent: one text for each place they write in.
//!
//! A draft goes with its message when that is sent, and comes back when the message doesn't arrive.
//!
//! # A message that nobody knows of
//!
//! The service gives a message no id that this client could ask about, and takes the same words twice. So one whose
//! send got no answer goes back to its draft and is in doubt there. Words leave their draft only when it is certain that
//! they arrived. The doubt ends in one of three ways:
//!
//! - The very agent that the message was for is seen to have been told its words more often than it can have been
//!   without it. Where the person has changed its words since, theirs stay, and they are told.
//! - The person sends from that draft, knowing of the doubt.
//! - The person clears the draft and writes something else.
//!
//! What is certain is what an agent's turns hold, and what waits for it: the service's queue doesn't say for whom a
//! message is, so one there counts only where this client sent it and heard so, or where the session has no sub-agent.
//! Any other ends no doubt until an agent takes it.
//!
//! What an agent can have been told is counted the other way, at each send, as the most it can be: what it was seen to
//! be told, every message that waits for nobody known, and every one sent to it from here before, seen or not and given
//! up or not ([`Said`]). So whichever of them shows later, or is taken later, was counted, and is no sign of this one.
//!
//! The price is that a doubt can stay though the message arrived, until the person sends or clears:
//!
//! - where the agent's turns weren't all read when it was sent, or when the same words were sent to it before;
//! - where the same words were sent to it before and never arrived, as after a second try;
//! - where the same words waited for nobody known when it was sent, and another agent took those.
//!
//! # A press that was meant for the send before
//!
//! A connection can break at once, and then the words are back before the second press of a double click, which would send
//! them again unread. So for [`SEEN`] after they came back the state refuses to send them, whoever asks. Words that the
//! person has changed since are theirs, and go.
//!
//! The same words sent from another window can't be told from one's own, and end the doubt.

use std::time::Duration;

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::id::{SessionId, SubagentId};

use super::State;
use crate::command::{Address, NoticeKey, Refusal};
use crate::removal::Unsent;
use crate::request::{Pace, Request, Trouble, Wait};
use crate::view::{SessionView, View};

/// Where a text that a person writes goes.
pub(crate) type Draft = (Address, Option<SubagentId>);

/// How long after a message came back a person can have seen that it did. It is longer than a double click, which
/// systems let take half a second, with the time to look on top.
pub(super) const SEEN: Duration = Duration::from_secs(1);

/// A message that came back to its draft.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Returned {
    pub(super) message: NewMessage,
    /// Why it did.
    pub(super) trouble: Trouble,
    /// The most often that its agent can have been told the same words before, where that was known.
    pub(super) known: Option<usize>,
    /// What the draft held when the person cleared it, while it is empty.
    pub(super) cleared: Option<String>,
    /// While nobody can have seen it yet: what the draft held then, and the turn of the wait for [`SEEN`].
    pub(super) unseen: Option<(String, u64)>,
}

/// The same words, sent from one draft. It is kept for as long as the client runs, since a message can show late. There
/// is one for each distinct text that a person sends from a draft, so what a person writes bounds them, and they are
/// walked only at a send and at a refusal.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Said {
    from: Draft,
    text: String,
    /// The most often that the agent can have been told them, or nothing where its turns hadn't all been read.
    most: Option<usize>,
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

    /// The waits for the time in which a person can have seen what came back.
    pub(super) fn unseen(&self) -> impl Iterator<Item = Wait> {
        let unseen = self
            .returned
            .iter()
            .filter_map(|(_, it)| it.unseen.as_ref());
        unseen.map(|(_, turn)| Wait {
            turn: *turn,
            request: Request::Pause(SEEN),
            pace: Pace::Now,
        })
    }

    pub(super) fn end_unseen(&mut self, turn: u64) {
        for (_, returned) in &mut self.returned {
            returned.unseen.take_if(|(_, own)| *own == turn);
        }
    }

    /// Refuses to send words that have only just come back there.
    pub(super) fn check_seen(&self, from: Draft, message: &NewMessage) -> Result<(), Refusal> {
        let mut returned = self.returned.iter().filter(|(to, _)| *to == from);
        let is_unseen = returned.any(|(_, it)| {
            let mut unseen = it.unseen.iter();
            unseen.any(|(text, _)| text == message.text())
        });
        (!is_unseen).then_some(()).ok_or(Refusal::CameBack)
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
        returned.filter(move |(to, it)| is_in(*to, session) && it.trouble.may_be_done())
    }

    /// Ends what is told of a draft, since the person goes on from there.
    pub(super) fn forget_returned(&mut self, to: Draft) {
        self.returned.retain(|(known, _)| *known != to);
        self.clear_unsent(to);
    }

    /// Notes a message that goes to a session, and says how often its agent can have been told its words before.
    pub(super) fn note_said(&mut self, from: Draft, message: &NewMessage) -> Option<usize> {
        let before = self.most_said(from, message);
        self.set_said(from, message.text(), before.map(|before| before + 1));
        before
    }

    /// Notes that a message is known not to have arrived, `before` being what [`note_said`](Self::note_said) said of it.
    /// Nothing else is sent to a session while one is on its way, so no later one was counted.
    pub(super) fn note_unsaid(&mut self, from: Draft, message: &NewMessage, before: Option<usize>) {
        self.set_said(from, message.text(), before);
    }

    fn most_said(&self, from: Draft, message: &NewMessage) -> Option<usize> {
        let mut said = self.said.iter();
        let said = said.find(|it| it.from == from && it.text == message.text());
        let sent = said.map_or(Some(0), |it| it.most)?;
        let (Address::Session(_, session), _) = from else {
            return None;
        };
        let told = self.chat(session)?.thread.shown()?.told(message);
        told.is_all.then(|| sent.max(told.sure + told.unclear))
    }

    fn set_said(&mut self, from: Draft, text: &str, most: Option<usize>) {
        self.said.retain(|it| it.from != from || it.text != text);
        let text = text.to_owned();
        self.said.push(Said { from, text, most });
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
        let has_arrived = |(_, it): &&(Draft, Returned)| {
            let now = thread.told(&it.message).sure;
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
        let is_whole = self.take_away(to, returned.message.text());
        if let Address::Session(_, session) = to.0 {
            // The last that was told is that no answer came, and that is over.
            let told = if is_whole {
                "Your message did arrive.".to_owned()
            } else {
                Trouble::Arrived.to_string()
            };
            self.tell_of(session, &told);
        }
        if !is_whole {
            returned.trouble = Trouble::Arrived;
            self.returned.push((to, returned));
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

    /// The message being written where the client is.
    pub fn draft(&self) -> &str {
        let draft = self.here().and_then(|here| self.draft_for(here));
        draft.unwrap_or_default()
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
        let all = self.drafts.iter().map(|((to, _), _)| of(to.context()));
        all.max().unwrap_or_default()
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
