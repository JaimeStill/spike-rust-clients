//! Chat: the sessions a person has open, and reading them.
//!
//! What a session holds outlives the view that shows it, for as long as something is under way in it or it waits
//! for the person. `posts` sends to it, and `drafts` keeps what is written.

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::turn::Turn;
use mikoshi_domain::chat::{NewMessage, Session, SubagentTranscript, Transcript};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ItemId, SessionId, SubagentId};
use native_sdk::page::{Page, PageRequest};

use super::State;
use super::fresh::Topic;
use crate::chat::{Chat, Standing, Unsure};
use crate::command::{Address, NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::kit::load::Load;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::{Request, Trouble};
use crate::view::{SessionView, View};

/// What shows.
impl State {
    /// A session that is held: the one that shows, one where something is under way, and one that waits for the
    /// person.
    pub fn chat(&self, session: SessionId) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.id == session)
    }

    /// The session that shows.
    pub fn shown_chat(&self) -> Option<&Chat> {
        match &self.view {
            View::Session(view) => self.chat(view.session),
            _ => None,
        }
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
                _ => Standing::Quiet,
            }
        }
    }

    /// The message that was sent to `address` and hasn't been taken or queued yet, to show as such.
    pub fn sent_to(&self, address: Address) -> Option<&NewMessage> {
        let mut posts = self.posts.iter().filter(|post| !post.has_started);
        posts.find(|post| post.address == address)?.message()
    }

    /// Why the last message sent from the list of sessions wasn't.
    pub fn new_trouble(&self) -> Option<&Trouble> {
        let context = self.selected;
        let mut troubles = self.new_troubles.iter();
        let found = troubles.find(|(in_context, _)| *in_context == context);
        found.map(|(_, trouble)| trouble)
    }

    /// What was told since this was last asked, to be announced, such as that a session waits for a decision.
    pub fn take_news(&mut self) -> Vec<String> {
        std::mem::take(&mut self.news)
    }

    pub(super) fn chat_mut(&mut self, session: SessionId) -> Option<&mut Chat> {
        self.chats.iter_mut().find(|chat| chat.id == session)
    }

    pub(super) fn shows(&self, session: SessionId) -> bool {
        matches!(&self.view, View::Session(view) if view.session == session)
    }

    pub(super) fn is_busy_in(&self, session: SessionId) -> bool {
        self.posts.iter().any(|post| post.is_in(session))
    }
}

/// Coming, going, and reading.
impl State {
    /// Readies the session that the view has just gone to. What is held of it shows at once, and is read again.
    pub(super) fn open_chat(&mut self) {
        if let View::Session(SessionView { session, agent }) = self.view {
            let context = self.selected;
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
                    let side = if is_whole {
                        Load::Ready(())
                    } else {
                        Load::Reading(None)
                    };
                    (agent, side)
                });
                if !is_busy {
                    chat.thread.again();
                }
            }
            self.notices.clear(&NoticeKey::Broke(session));
        }
        self.drop_chats();
    }

    /// Forgets the sessions that nothing keeps.
    pub(super) fn drop_chats(&mut self) {
        let chats = std::mem::take(&mut self.chats).into_iter();
        let kept = chats.filter(|chat| {
            let thread = chat.thread.shown();
            self.shows(chat.id)
                || self.is_busy_in(chat.id)
                || thread.is_some_and(|thread| thread.asks().next().is_some())
                || chat.trouble.is_some()
        });
        self.chats = kept.collect();
    }

    /// What the held sessions wait for. A session isn't read while something is under way in it, since what
    /// streams and what is read would tell the same thing twice. The end asks for it.
    pub(super) fn chat_reads(&self) -> Vec<Request> {
        let chats = self.chats.iter();
        chats.filter_map(|chat| self.chat_read(chat)).collect()
    }

    pub(super) fn chat_read(&self, chat: &Chat) -> Option<Request> {
        if chat.thread.is_reading() {
            return Some(Request::Session(chat.context, chat.id));
        }
        let (agent, side) = chat.side.as_ref()?;
        let worker = chat.thread.shown()?.worker(*agent)?;
        let is_still = !self.is_busy_in(chat.id) || worker.subagent().status.is_ended();
        let is_wanted = is_still && side.is_reading() && self.shows(chat.id);
        is_wanted.then_some(Request::Subagent(chat.context, chat.id, *agent))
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
        if let View::Sessions(view) = &mut self.view {
            view.sessions.settle(page, sessions);
        }
    }

    pub(super) fn check_read_older(&self) -> Result<(), Refusal> {
        let has_more = matches!(&self.view, View::Sessions(view) if view.sessions.has_more());
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn read_older(&mut self) {
        if let View::Sessions(view) = &mut self.view {
            view.sessions.read_on();
        }
    }

    pub(super) fn take_session(&mut self, session: SessionId, read: Result<Transcript, Error>) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        match (read, &mut chat.thread) {
            (Ok(read), Load::Reading(Some(thread))) => {
                thread.renew(read);
                chat.thread = Load::Ready(thread.clone());
                chat.stale = None;
            }
            (Ok(read), thread) => {
                *thread = Load::Ready(Thread::new(read));
                chat.stale = None;
            }
            (Err(error), Load::Reading(Some(thread))) if !error.is_gone() => {
                chat.thread = Load::Ready(thread.clone());
                chat.stale = Some(error);
            }
            (Err(error), thread) => *thread = Load::Failed(error),
        }
        chat.keep_choices();
        self.find_unsure(session);
        let looks_again = self.chat_mut(session).is_some_and(|chat| {
            let is_unsettled = chat.thread.shown().is_some_and(Thread::is_unsettled);
            let looks_again = (is_unsettled || chat.unsure.is_some()) && chat.looks > 0;
            chat.looks -= u8::from(looks_again);
            looks_again
        });
        self.note_waiting(session);
        self.drop_chats();
        if looks_again {
            self.touch(&[Topic::Chat(session)]);
        }
    }

    /// Takes a message whose send had no answer out of its draft again, once the session shows that it arrived.
    pub(super) fn find_unsure(&mut self, session: SessionId) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        let thread = chat.thread.shown();
        let arrived = chat.unsure.take_if(|unsure| {
            thread.is_some_and(|thread| thread.holds(&unsure.message) > unsure.known)
        });
        if let Some(Unsure { message, .. }) = arrived {
            chat.trouble = None;
            let to = (Address::Session(chat.context, session), message.agent());
            self.take_away(to, message.text());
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
        if let Some((shown, side)) = &mut chat.side
            && *shown == agent
        {
            side.settle(read);
        }
    }

    /// Sets the notice of a session that waits for decisions, or takes it away once it doesn't. One that a
    /// person took away stays away until the session waits for something else.
    pub(super) fn note_waiting(&mut self, session: SessionId) {
        let key = NoticeKey::Waits(session);
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        let Some((text, agent)) = chat.waiting() else {
            chat.told = None;
            self.notices.clear(&key);
            return;
        };
        if chat.told.as_ref() == Some(&text) {
            return;
        }
        chat.told = Some(text.clone());
        let to = Location::Session {
            context: chat.context,
            session,
            agent,
        };
        let told = text.clone();
        if self.notices.set(key, Notice { text, to }) {
            self.news.push(told);
        }
    }

    /// Tells of what went wrong in a session, and leaves a notice while something else shows.
    pub(super) fn note_broken(&mut self, session: SessionId, what: &str) {
        let Some(chat) = self.chat(session) else {
            return;
        };
        let what = what.trim_end_matches('.');
        let text = format!("{what}{}.", chat.place());
        let to = Location::Session {
            context: chat.context,
            session,
            agent: None,
        };
        self.news.push(text.clone());
        if !self.shows(session) {
            let notice = Notice { text, to };
            self.notices.set(NoticeKey::Broke(session), notice);
        }
    }
}

/// Saving a session, and an answer.
impl State {
    pub(super) fn check_begin_save(&self, seq: u32) -> Result<(), Refusal> {
        let chat = self.shown_chat().ok_or(Refusal::NotThere)?;
        let lane = chat.thread.shown().and_then(|thread| thread.lane(None));
        let mut turns = lane.into_iter().flat_map(|lane| lane.turns()).flatten();
        let has_answer = turns.any(|turn| turn.seq == seq && is_savable(turn));
        has_answer.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn begin_save(&mut self, seq: u32) {
        if let View::Session(SessionView { session, .. }) = self.view {
            self.ask(Dialog::SaveAnswer {
                context: self.selected,
                session,
                seq,
                name: String::new(),
            });
        }
    }

    pub(super) fn answer_saved(&mut self, session: SessionId, seq: u32, item: ItemId) {
        if let Some(chat) = self.chat_mut(session) {
            chat.saved.push((seq, item));
        }
    }

    pub(super) fn session_saved(&mut self, session: SessionId, is_saved: bool) {
        if let Some(chat) = self.chat_mut(session)
            && let Some(thread) = chat.thread.shown_mut()
        {
            thread.set_saved(is_saved);
        }
        self.view.read_again();
    }
}

/// Whether what the agent said in `turn` can be saved now. The service is told which by the turn's number, and the
/// number of one that has just streamed here was counted here, so it waits until the session is read again.
pub(crate) fn is_savable(turn: &Turn) -> bool {
    turn.created.is_some() && turn.has_answer()
}
