//! Chat: the sessions a person has open, and reading them.
//!
//! What a session holds outlives the view that shows it, for as long as something is under way in it or it waits
//! for the person. `posts` sends to it, and [`crate::drafts`] keeps what is written.

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::turn::Turn;
use mikoshi_domain::chat::{NewMessage, Session, SubagentTranscript, Transcript};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ItemId, SessionId, SubagentId};
use native_core::page::{Page, PageRequest};

use super::State;
use super::fresh::Topic;
use crate::chat::{Chat, Standing};
use crate::command::{Address, NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::kit::load::Load;
use crate::kit::notices::Notice;
use crate::location::Location;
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
        let origin = self.next_turn();
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        // What was written to a sub-agent is to say so once nothing else does.
        let names = chat.names();
        match (read, &mut chat.thread) {
            (Ok(read), Load::Reading(Some(thread))) => {
                thread.renew(read);
                chat.thread = Load::Ready(thread.clone());
                chat.stale = None;
            }
            (Ok(read), thread) => {
                *thread = Load::Ready(Thread::new(read));
                chat.origin = origin;
                chat.stale = None;
            }
            (Err(error), Load::Reading(Some(thread))) if !error.is_gone() => {
                chat.thread = Load::Ready(thread.clone());
                chat.stale = Some(error);
            }
            (Err(error), thread) => *thread = Load::Failed(error),
        }
        chat.keep_choices();
        if chat.thread.error().is_some_and(Error::is_gone) {
            self.strand(session, &names);
        }
        self.settle_doubts(session);
        let is_in_doubt = self.drafts.is_in_doubt(session);
        let looks_again = self.chat_mut(session).is_some_and(|chat| {
            let is_unsettled = chat.thread.shown().is_some_and(Thread::is_unsettled);
            let looks_again = (is_unsettled || is_in_doubt) && chat.looks > 0;
            chat.looks -= u8::from(looks_again);
            looks_again
        });
        self.note_waiting(session);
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
        if let Some((shown, side)) = &mut chat.side
            && *shown == agent
        {
            side.settle(read);
        }
        self.settle_doubts(session);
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
        let is_here = matches!(
            &self.view,
            View::Session(view) if (view.session, view.agent) == (session, agent)
        );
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
            let text = placed(chat, what);
            self.tell(text);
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
        let text = placed(chat, what);
        self.notices.set(key, Notice { text, to });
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

/// What happened, with the session it was in.
fn placed(chat: &Chat, what: &str) -> String {
    format!("{}{}.", what.trim_end_matches('.'), chat.place())
}

/// Whether what the agent said in `turn` can be saved now. The service is told which by the turn's number, and the
/// number of one that has just streamed here was counted here, so it waits until the session is read again.
pub(crate) fn is_savable(turn: &Turn) -> bool {
    turn.created.is_some() && turn.has_answer()
}
