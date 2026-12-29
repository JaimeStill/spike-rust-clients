//! Chat: the sessions a person has open, and reading them.
//!
//! What a session holds outlives the view that shows it, for as long as something is under way in it or it waits
//! for the person. `posts` sends to it, and [`crate::drafts`] keeps what is written.

use std::collections::BTreeSet;

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::{NewMessage, Session, SubagentTranscript, Transcript};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{SessionId, SubagentId};
use native_core::page::{Page, PageRequest};

use super::fresh::Topic;
use super::{Event, State};
use crate::agents;
use crate::chat::{Chat, Standing};
use crate::command::{Address, NoticeKey, Refusal};
use crate::doubt::Aim;
use crate::kit::load::Load;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::removal::Target;
use crate::request::Request;
use crate::view::{SessionView, View};

/// What shows.
impl State {
    /// A session that is held: the one that shows, one where something is under way, one that waits for the person, and
    /// those that a few steps back or forward show.
    pub fn chat(&self, session: SessionId) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.id == session)
    }

    /// The session that shows.
    pub fn shown_chat(&self) -> Option<&Chat> {
        let (_, view) = self.session_shown()?;
        self.chat(view.session)
    }

    /// How a session stands.
    pub fn standing(&self, session: SessionId) -> Standing {
        let mut posts = self.posts.iter().filter(|post| post.is_in(session));
        let chat = self.chat(session);
        let thread = chat.and_then(|chat| chat.thread.shown());
        if posts.clone().any(|post| post.has_started) {
            Standing::Answering
        } else if posts.next().is_some() {
            Standing::Sending
        } else if thread.is_some_and(|thread| thread.asks().next().is_some()) {
            Standing::Waits
        } else {
            match chat.and_then(|chat| chat.ending.as_ref()) {
                Some(Ending::Failed { .. } | Ending::Cut(_)) => Standing::Stopped,
                _ if thread.is_some_and(Thread::ended_silent) => Standing::Silent,
                _ => Standing::Quiet,
            }
        }
    }

    /// The message that was sent to `address` and hasn't been taken or queued yet, to show as such.
    pub fn sent_to(&self, address: Address) -> Option<&NewMessage> {
        let mut posts = self.posts.iter().filter(|post| !post.has_started);
        posts.find(|post| post.address == address)?.message()
    }

    pub(super) fn chat_mut(&mut self, session: SessionId) -> Option<&mut Chat> {
        self.chats.iter_mut().find(|chat| chat.id == session)
    }

    pub(super) fn shows(&self, session: SessionId) -> bool {
        let shown = self.session_shown();
        shown.is_some_and(|(_, view)| view.session == session)
    }

    /// Whether what this agent of a session said and did shows.
    fn shows_side(&self, session: SessionId, agent: Option<SubagentId>) -> bool {
        let shown = self.session_shown();
        shown.is_some_and(|(_, view)| view == SessionView { session, agent })
    }

    pub(super) fn is_busy_in(&self, session: SessionId) -> bool {
        self.posts.iter().any(|post| post.is_in(session))
    }
}

/// Coming, going, and reading.
impl State {
    /// Readies the session that a person has just gone to. What is held of it shows at once, and is read again.
    pub(super) fn open_chat(&mut self) {
        if let Some((context, SessionView { session, agent })) = self.session_shown() {
            if self.chat(session).is_none() {
                let chat = Chat::new(context, session, Load::Reading(None));
                self.chats.push(chat);
            }
            let is_busy = self.is_busy_in(session);
            if let Some(chat) = self.chat_mut(session) {
                let thread = chat.thread.shown();
                let lane = agent.and_then(|agent| thread?.lane(Some(agent)));
                let is_whole = lane.is_some_and(|lane| lane.is_whole());
                chat.side = agent.map(|agent| {
                    let mut side = if is_whole {
                        Load::Ready(())
                    } else {
                        Load::Reading(None)
                    };
                    if !is_busy {
                        side.again();
                    }
                    (agent, side)
                });
                if !is_busy {
                    chat.thread.again();
                }
            }
            self.notices.clear(&NoticeKey::Broke(session));
            self.notices.clear(&NoticeKey::Unsent(session, agent));
            if agent.is_none() {
                self.clear_passed_on(session, |_| false);
            }
            if self.drafts.has_homeless(session) {
                // It shows whichever side the place names.
                self.notices.clear(&NoticeKey::Unsent(session, None));
            }
        }
        self.drop_chats();
    }

    /// Forgets the sessions that nothing keeps.
    pub(super) fn drop_chats(&mut self) {
        let chats = std::mem::take(&mut self.chats).into_iter();
        let kept =
            chats.filter(|chat| self.concerns_anyone(chat) || self.may_come_back_to(chat.id));
        self.chats = kept.collect();
    }

    /// Whether a session shows, or has something under way or for the person. One held only for coming back to isn't
    /// read again until then, when it is anyway.
    pub(super) fn concerns_anyone(&self, chat: &Chat) -> bool {
        let thread = chat.thread.shown();
        self.shows(chat.id)
            || self.is_busy_in(chat.id)
            || thread.is_some_and(|thread| thread.asks().next().is_some())
            || chat.trouble.is_some()
            || chat.to_send.is_some()
            || self.doubts.of(&Aim::Decide(chat.id)).is_some()
            || self.drafts.has_returned(chat.id)
    }

    /// What the held sessions wait for. A session isn't read while something is under way in it, since what
    /// streams and what is read would tell the same thing twice. The end asks for it.
    pub(super) fn chat_reads(&self) -> Vec<Request> {
        let chats = self.chats.iter();
        chats.filter_map(|chat| self.chat_read(chat)).collect()
    }

    pub(super) fn chat_read(&self, chat: &Chat) -> Option<Request> {
        if chat.thread.is_reading() && self.concerns_anyone(chat) {
            return Some(Request::Session(chat.context, chat.id));
        }
        let is_busy = self.is_busy_in(chat.id);
        let side = chat.side.as_ref().and_then(|(agent, side)| {
            let worker = chat.thread.shown()?.worker(*agent)?;
            let is_still = !is_busy || worker.subagent().status.is_ended();
            let is_wanted = is_still && side.is_reading() && self.shows(chat.id);
            is_wanted.then_some(*agent)
        });
        let mut askers = chat.askers.iter().filter(|(_, it)| it.is_reading());
        let asker = askers.next().filter(|_| !is_busy).map(|(agent, _)| *agent);
        let agent = side.or(asker)?;
        Some(Request::Subagent(chat.context, chat.id, agent))
    }

    pub(super) fn awaited_chat(&self, session: SessionId) -> Option<Request> {
        self.chat_read(self.chat(session)?)
    }

    /// Reads a session again, unless something is under way in it, whose end does that.
    pub(super) fn read_chat_again(&mut self, session: SessionId) {
        if self.is_busy_in(session) {
            return;
        }
        if let Some(chat) = self.chat_mut(session) {
            chat.thread.again();
            if let Some((_, side)) = &mut chat.side {
                side.again();
            }
        }
    }

    pub(super) fn take_sessions(
        &mut self,
        page: &PageRequest,
        sessions: Result<Page<Entry<Session, SessionId>>, Error>,
    ) {
        if let View::Sessions(view) = self.listing_mut() {
            view.sessions.settle(page, sessions);
            view.sessions.keep_first(|entry| match entry {
                Ok(session) => Some(session.id),
                Err(unreadable) => unreadable.id,
            });
        }
    }

    pub(super) fn check_read_older(&self) -> Result<(), Refusal> {
        let has_more = matches!(self.listing(), View::Sessions(view) if view.sessions.has_more());
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn read_older(&mut self) {
        if let View::Sessions(view) = self.listing_mut() {
            view.sessions.read_on();
        }
    }

    pub(super) fn take_session(&mut self, session: SessionId, read: Result<Transcript, Error>) {
        let context = self.chat(session).map(|chat| chat.context);
        if let (Some(context), Err(error)) = (context, &read)
            && error.is_gone()
            && self.is_gone_now(Target::Chat(context, session))
        {
            return;
        }
        let origin = self.next_turn();
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        chat.slow_read = chat.slow_read.filter(|_| read.is_ok());
        // What was written to a sub-agent is to say so once nothing else does.
        let names = chat.names();
        let read = read.map(|read| match chat.thread.shown() {
            Some(thread) => {
                let mut thread = thread.clone();
                thread.renew(read);
                thread
            }
            None => {
                chat.origin = origin;
                Thread::new(read)
            }
        });
        chat.thread.settle_again(read);
        if chat.thread.error().is_some_and(Error::is_gone) {
            self.strand(session, &names);
            self.conversations.take_out(session);
        }
        if let Some(chat) = self.chat_mut(session) {
            let to_read = chat.thread.shown().map(Thread::askers_to_read);
            let to_read = to_read.unwrap_or_default().into_iter();
            chat.askers = to_read.map(|it| (it, Load::Reading(None))).collect();
        }
        let is_undecided = self.settle_decisions(session);
        self.settle_doubts(session);
        let is_in_doubt = self.drafts.is_in_doubt(session);
        let looks_again = self.chat_mut(session).is_some_and(|chat| {
            let is_unsettled = chat.thread.shown().is_some_and(Thread::is_unsettled);
            let looks_again = (is_unsettled || is_in_doubt || is_undecided) && chat.looks > 0;
            chat.looks -= u8::from(looks_again);
            looks_again
        });
        self.note_waiting(session);
        self.tell_agents(session);
        self.drop_chats();
        if looks_again {
            self.touch(&[Topic::Chat(session)]);
        }
    }

    pub(super) fn take_subagent(
        &mut self,
        session: SessionId,
        agent: SubagentId,
        read: Result<SubagentTranscript, Error>,
    ) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        let read = read.map(|read| {
            if let Some(thread) = chat.thread.shown_mut() {
                thread.fill(read);
            }
        });
        if let Some(asker) = chat.askers.get_mut(&agent) {
            asker.settle(read.clone());
        }
        if let Some((shown, side)) = &mut chat.side
            && *shown == agent
        {
            side.settle(read);
        }
        self.settle_doubts(session);
        self.tell_agents(session);
        self.note_waiting(session);
    }

    /// Tells how the sub-agents of the session that shows stand, each once as that changes. How they stood as it was first
    /// read is no news, and of a session that doesn't show only what waits for the person is told.
    pub(super) fn tell_agents(&mut self, session: SessionId) {
        let is_shown = self.shows(session);
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        let Some(stand) = chat.stand() else {
            return;
        };
        let Some(stood) = chat.stood.replace(stand.clone()) else {
            return;
        };
        let changed = stand
            .iter()
            .filter(|it| is_shown && !stood.contains(it))
            .filter_map(|(agent, _)| {
                let name = agents::name(chat.thread.shown()?, *agent)?;
                let stands = agents::stands(chat, Some(*agent));
                Some(format!("{name}: {stands}."))
            });
        for told in changed.collect::<Vec<_>>() {
            self.tell(told);
        }
    }

    /// Says that a message to a sub-agent went to the main agent, since the sub-agent had ended before it was taken, and
    /// leads there.
    pub(super) fn note_passed_on(&mut self, session: SessionId, agent: SubagentId) {
        let thread = self.chat(session).and_then(|chat| chat.thread.shown());
        let name = thread.and_then(|thread| agents::name(thread, agent));
        let who = name.map_or("A sub-agent".to_owned(), |it| it.to_string());
        let what = format!("{who} had ended, so the main agent took the message to it");
        let is_there = self.shows_side(session, None);
        let key = NoticeKey::PassedOn(session, agent);
        self.note_wrong((session, None), key, &what, !is_there);
    }

    /// Takes away the notices that the main agent took a message, but for the sub-agents whose `stays`.
    fn clear_passed_on(&mut self, session: SessionId, stays: impl Fn(SubagentId) -> bool) {
        let keys = self.notices.iter().map(|(key, _)| key);
        let gone = keys.filter(|it| match it {
            NoticeKey::PassedOn(of, agent) => *of == session && !stays(*agent),
            _ => false,
        });
        for key in gone.cloned().collect::<Vec<_>>() {
            self.notices.clear(&key);
        }
    }

    /// Takes away those whose message the main agent has in no turn: the answer that took it was cut off before one was kept,
    /// and it waits again.
    pub(super) fn settle_passed_on(&mut self, session: SessionId) {
        let thread = self.chat(session).and_then(|chat| chat.thread.shown());
        let Some(thread) = thread else {
            return;
        };
        let kept = thread.passed_on();
        self.clear_passed_on(session, |agent| kept.contains(&agent));
    }

    /// Has each call that waits by a number of its own.
    pub(super) fn number_calls(&mut self) {
        for chat in &mut self.chats {
            chat.number_calls(&mut self.turns);
        }
    }

    /// Sets the notice of a session that waits for decisions, or takes it away once it doesn't. One that a
    /// person took away stays away until the session waits for something else. A call that wasn't told of yet is told, also
    /// where it took the place of others and is called as they were.
    pub(super) fn note_waiting(&mut self, session: SessionId) {
        self.number_calls();
        let key = NoticeKey::Waits(session);
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        if chat.askers.values().any(Load::is_reading) {
            // It is told once, with whose they are.
            return;
        }
        let is_said = std::mem::take(&mut chat.is_said_to_wait);
        let Some((text, agent)) = chat.waiting() else {
            chat.told.clear();
            self.notices.clear(&key);
            return;
        };
        let calls = chat.waiting_calls().into_iter();
        let now: BTreeSet<_> = calls.filter_map(|it| chat.number(it)).collect();
        let before = std::mem::replace(&mut chat.told, now.clone());
        let to = Location::Session {
            context: chat.context,
            session,
            agent,
        };
        // The same calls are no news, whatever is known of them since. A notice that was taken away stays so.
        if now == before && self.notices.get(&key).is_none() {
            return;
        }
        let told = text.clone();
        let is_back = self.notices.set(key, Notice { text, to });
        if !is_said && (is_back || !now.is_subset(&before)) {
            self.tell(told);
        }
    }

    /// Tells of what went wrong with a session's answer or decisions, and leaves a notice while something else shows.
    pub(super) fn note_broken(&mut self, session: SessionId, what: &str) {
        let leaves_notice = !self.shows(session);
        self.note_wrong(
            (session, None),
            NoticeKey::Broke(session),
            what,
            leaves_notice,
        );
    }

    /// Tells that a message to an agent came back, and leaves a notice while something else shows than its draft.
    pub(super) fn note_unsent(
        &mut self,
        session: SessionId,
        agent: Option<SubagentId>,
        what: &str,
    ) {
        let key = NoticeKey::Unsent(session, agent);
        let is_here = self.shows_side(session, agent);
        self.note_wrong((session, agent), key, what, !is_here);
    }

    fn note_wrong(
        &mut self,
        (session, agent): (SessionId, Option<SubagentId>),
        key: NoticeKey,
        what: &str,
        leaves_notice: bool,
    ) {
        self.tell_of(session, what);
        if leaves_notice {
            self.set_wrong((session, agent), key, what);
        }
    }

    /// Tells of something in a session, with which it was.
    pub(super) fn tell_of(&mut self, session: SessionId, what: &str) {
        if let Some(chat) = self.chat(session) {
            let text = chat.said_of(what);
            let what = what.to_owned();
            let told = Event::ToldOf {
                session,
                what,
                text,
            };
            self.outbox.push(told);
        }
    }

    /// Leaves a notice of something in a session.
    pub(super) fn set_wrong(
        &mut self,
        (session, agent): (SessionId, Option<SubagentId>),
        key: NoticeKey,
        what: &str,
    ) {
        let Some(chat) = self.chat(session) else {
            return;
        };
        let to = Location::Session {
            context: chat.context,
            session,
            agent,
        };
        let text = chat.said_of(what);
        self.notices.set(key, Notice { text, to });
    }
}
