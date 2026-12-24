//! What a person writes to an agent: one text for each place they write in. A closed module of the state.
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
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns the drafts, what came back to each, and how often each text was sent. Nothing outside it writes them. It is
//! handed the session's thread, where that is read, and the turns, which the state that holds it counts for all that it
//! asks.
//!
//! # Its interface (C15)
//!
//! - **Queries:** [`Model::text`], [`Model::returned`], and what a session has of them.
//! - **Commands:** `write`; `take`, which a message goes with, and `note_sent`, which says how it can be recognised;
//!   `come_back`, for one that didn't arrive; and `go_along`, for what was written before a session was made.
//! - **Requests:** the time in which a person can have seen what came back, by [`Model::waits`] and [`Model::seen`].
//! - **Events:** each operation that ends a doubt returns what the state that holds it has to do.

use std::time::Duration;

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::id::{ContextId, SessionId, SubagentId};

use crate::command::{Address, Refusal};
use crate::kit::turns::Turns;
use crate::request::{Pace, Request, Trouble, Wait};

/// Where a text that a person writes goes.
pub(crate) type Draft = (Address, Option<SubagentId>);

/// How long after a message came back a person can have seen that it did. It is longer than a double click, which
/// systems let take half a second, with the time to look on top.
pub(crate) const SEEN: Duration = Duration::from_secs(1);

/// What became of what came back to a draft, for the state that holds them.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// The person goes on from this draft, so what was told of it holds no more.
    Forgotten(Draft),
    /// The message in doubt there did arrive.
    Arrived {
        /// The draft.
        to: Draft,
        /// Whether its words have left the draft. Where the person had changed them, theirs stay.
        is_whole: bool,
    },
}

/// A message that came back to its draft.
#[derive(Debug, Clone, PartialEq)]
struct Returned {
    to: Draft,
    message: NewMessage,
    /// Why it did.
    trouble: Trouble,
    /// The most often that its agent can have been told the same words before, where that was known.
    known: Option<usize>,
    /// What the draft held when the person cleared it, while it is empty.
    cleared: Option<String>,
    /// While nobody can have seen it yet: what the draft held then, and the turn of the wait for [`SEEN`].
    unseen: Option<(String, u64)>,
}

/// The same words, sent from one draft. It is kept for as long as the client runs, since a message can show late. There
/// is one for each distinct text that a person sends from a draft, so what a person writes bounds them, and they are
/// walked only at a send and at a refusal.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    from: Draft,
    text: String,
    /// The most often that the agent can have been told them, or nothing where its turns hadn't all been read.
    most: Option<usize>,
}

/// The drafts, and what came back to them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Model {
    drafts: Vec<(Draft, String)>,
    /// One for each draft at the most.
    returned: Vec<Returned>,
    said: Vec<Said>,
}

/// What shows.
impl Model {
    /// What is written there.
    pub(crate) fn text(&self, to: Draft) -> &str {
        let found = self.drafts.iter().find(|(known, _)| *known == to);
        found.map_or("", |(_, text)| text.as_str())
    }

    /// Why the message that was last sent from there came back. It is told for as long as the draft holds something that
    /// could be sent again.
    pub(crate) fn returned(&self, to: Draft) -> Option<&Trouble> {
        let mut returned = self.returned.iter().filter(|_| !self.text(to).is_empty());
        returned.find(|it| it.to == to).map(|it| &it.trouble)
    }

    /// The contexts that have a draft.
    pub(crate) fn contexts(&self) -> impl Iterator<Item = ContextId> {
        self.drafts.iter().map(|((to, _), _)| to.context())
    }

    /// Whether a message that came back is in a draft of this session, and whether one of those is in doubt.
    pub(crate) fn has_returned(&self, session: SessionId) -> bool {
        self.returned.iter().any(|it| is_in(it.to, session))
    }

    /// See [`has_returned`](Self::has_returned).
    pub(crate) fn is_in_doubt(&self, session: SessionId) -> bool {
        self.doubts(session).next().is_some()
    }

    fn doubts(&self, session: SessionId) -> impl Iterator<Item = &Returned> {
        let returned = self.returned.iter();
        returned.filter(move |it| is_in(it.to, session) && it.trouble.may_be_done())
    }
}

/// What a person writes and sends.
impl Model {
    /// Puts `text` in place of what is written there.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn write(&mut self, to: Draft, text: String) -> Option<Event> {
        let mut event = None;
        // A draft that was cleared may be filled again, by undoing that or by pasting, and then what came back there is
        // still what it was. Other words are another message.
        let held = Some(self.text(to)).filter(|held| !held.is_empty());
        let held = held.map(str::to_owned);
        if let Some(returned) = self.returned.iter_mut().find(|it| it.to == to) {
            if text.is_empty() {
                returned.cleared = held.or(returned.cleared.take());
            } else if let Some(cleared) = returned.cleared.take()
                && !text.starts_with(&cleared)
            {
                event = Some(self.forget(to));
            }
        }
        self.set(to, text);
        event
    }

    /// Refuses to send words that have only just come back there.
    pub(crate) fn check_seen(&self, from: Draft, message: &NewMessage) -> Result<(), Refusal> {
        let mut returned = self.returned.iter().filter(|it| it.to == from);
        let is_unseen = returned.any(|it| {
            let mut unseen = it.unseen.iter();
            unseen.any(|(text, _)| text == message.text())
        });
        (!is_unseen).then_some(()).ok_or(Refusal::CameBack)
    }

    /// Takes the words of a message that goes out of its draft, and ends what is told of that, since the person goes on
    /// from there.
    pub(crate) fn take(&mut self, from: Draft, message: &NewMessage) -> Event {
        self.take_away(from, message.text());
        self.forget(from)
    }

    /// Notes a message that goes to a session, and says how often its agent can have been told its words before, by the
    /// session's `thread`.
    pub(crate) fn note_sent(
        &mut self,
        from: Draft,
        message: &NewMessage,
        thread: Option<&Thread>,
    ) -> Option<usize> {
        let before = self.most_said(from, message, thread);
        self.set_said(from, message.text(), before.map(|before| before + 1));
        before
    }

    /// What was written in the list goes along into the session that was made from there.
    pub(crate) fn go_along(&mut self, from: Draft, to: Draft) {
        let since = self.text(from).to_owned();
        self.set(from, String::new());
        self.set(to, since);
    }

    /// Puts a message back where it was written, before whatever was written there since, with why it came back. `known`
    /// is what [`note_sent`](Self::note_sent) said of it.
    pub(crate) fn come_back(
        &mut self,
        to: Draft,
        message: NewMessage,
        (trouble, known): (Trouble, Option<usize>),
        turns: &mut Turns,
    ) {
        let text = match self.text(to) {
            "" => message.text().to_owned(),
            since => joined(message.text(), since),
        };
        self.set(to, text.clone());
        if matches!(to.0, Address::Session(..)) && !trouble.may_be_done() {
            // It is known not to have arrived. Nothing else is sent to a session while one is on its way, so no later one
            // was counted.
            self.set_said(to, message.text(), known);
        }
        self.returned.retain(|it| it.to != to);
        self.returned.push(Returned {
            to,
            message,
            trouble,
            known,
            cleared: None,
            unseen: Some((text, turns.take())),
        });
    }
}

/// What is heard, and time.
impl Model {
    /// The waits for the time in which a person can have seen what came back.
    pub(crate) fn waits(&self) -> impl Iterator<Item = Wait> {
        let unseen = self.returned.iter().filter_map(|it| it.unseen.as_ref());
        unseen.map(|(_, turn)| Wait {
            turn: *turn,
            request: Request::Pause(SEEN),
            pace: Pace::Now,
        })
    }

    /// That time has gone by.
    pub(crate) fn seen(&mut self, turn: u64) {
        for returned in &mut self.returned {
            returned.unseen.take_if(|(_, own)| *own == turn);
        }
    }

    /// Takes the messages in doubt that a session's `thread` shows to have arrived out of their drafts again.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn settle(&mut self, session: SessionId, thread: &Thread) -> Vec<Event> {
        let has_arrived = |it: &&Returned| {
            let now = thread.told(&it.message).sure;
            it.known.is_some_and(|known| now > known)
        };
        let arrived = self.doubts(session).filter(has_arrived);
        let arrived: Vec<Draft> = arrived.map(|it| it.to).collect();
        let events = arrived.into_iter().filter_map(|to| self.arrived(to));
        events.collect()
    }

    fn arrived(&mut self, to: Draft) -> Option<Event> {
        let place = self.returned.iter().position(|it| it.to == to)?;
        let mut returned = self.returned.remove(place);
        let is_whole = self.take_away(to, returned.message.text());
        if !is_whole {
            returned.trouble = Trouble::Arrived;
            self.returned.push(returned);
        }
        Some(Event::Arrived { to, is_whole })
    }
}

impl Model {
    fn forget(&mut self, to: Draft) -> Event {
        self.returned.retain(|it| it.to != to);
        Event::Forgotten(to)
    }

    fn most_said(
        &self,
        from: Draft,
        message: &NewMessage,
        thread: Option<&Thread>,
    ) -> Option<usize> {
        let mut said = self.said.iter();
        let said = said.find(|it| it.from == from && it.text == message.text());
        let sent = said.map_or(Some(0), |it| it.most)?;
        let told = thread?.told(message);
        told.is_all.then(|| sent.max(told.sure + told.unclear))
    }

    fn set_said(&mut self, from: Draft, text: &str, most: Option<usize>) {
        self.said.retain(|it| it.from != from || it.text != text);
        let text = text.to_owned();
        self.said.push(Said { from, text, most });
    }

    fn set(&mut self, to: Draft, text: String) {
        self.drafts.retain(|(known, _)| *known != to);
        if !text.is_empty() {
            self.drafts.push((to, text));
        }
    }

    /// Takes a text out of the draft that starts with it, and says whether it did. One that was changed since is
    /// what the person wrote, and stays.
    fn take_away(&mut self, to: Draft, text: &str) -> bool {
        let draft = self.text(to);
        let rest = if draft == text {
            Some("")
        } else {
            draft.strip_prefix(&joined(text, ""))
        };
        let rest = rest.map(str::to_owned);
        let is_there = rest.is_some();
        if let Some(rest) = rest {
            self.set(to, rest);
        }
        is_there
    }
}

fn is_in((address, _): Draft, session: SessionId) -> bool {
    matches!(address, Address::Session(_, id) if id == session)
}

fn joined(first: &str, then: &str) -> String {
    format!("{first}\n\n{then}")
}
