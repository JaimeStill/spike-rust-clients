//! Deleting a chat: what is known of a session wherever it shows, when it can be deleted, and what is left once it is gone.
//! The question itself, and what isn't known of a delete, go the way of every other delete: `removals` and `doubts`.

use mikoshi_domain::chat::Session;
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::id::{ContextId, SessionId};

use super::State;
use super::fresh::Topic;
use crate::chat::Chat;
use crate::command::{NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::doubt::{Aim, Keep};
use crate::handed::shown;
use crate::kit::load::Load;
use crate::location::Location;
use crate::removal::{ChatMarks, Target};
use crate::view::View;

/// Why a chat isn't deleted while this client has something under way in it.
const UNDER_WAY: &str = "An answer is under way in this chat. Stop it, or wait for its end.";

impl State {
    /// A session as it was last read, by the list of all chats, the list of its context, or itself: the one of these in which
    /// it was active last.
    pub(super) fn known_session(&self, context: ContextId, session: SessionId) -> Option<&Session> {
        let own = self.chat(session).and_then(|chat| chat.thread.shown());
        let own = own.map(Thread::session);
        let listed = match &self.view {
            View::Sessions(view) => {
                let mut entries = view.sessions.entries().iter().flatten();
                entries.find(|it| it.id == session)
            }
            _ => None,
        };
        let conversation = self.conversations.find(session).map(|it| &it.session);
        let known = [conversation, listed, own];
        let known = known
            .into_iter()
            .flatten()
            .filter(|it| it.context == context);
        // The first of those that are as new.
        known.reduce(|known, it| if it.active > known.active { it } else { known })
    }

    /// Asks for another name of a session, from the one it has.
    pub(super) fn begin_rename_chat(
        &mut self,
        context: ContextId,
        session: SessionId,
    ) -> Result<(), Refusal> {
        let known = self.known_session(context, session);
        let known = known.ok_or(Refusal::NotThere)?;
        let called = known.called(self.zone());
        // In one made of when it began no line ends before AM or PM, by a character that a person can't see and wouldn't type.
        let made = || called.replace('\u{a0}', " ");
        let offered = known.name.clone().unwrap_or_else(made);
        self.ask(Dialog::RenameChat {
            context,
            session,
            called,
            name: offered.clone(),
            offered,
        });
        Ok(())
    }

    /// What tells a session from the others, as it is `known`. As in [`waits_in`](Self::waits_in), a list that is being read
    /// again `counts_old` where there is nothing better, as the question is first asked: later the question itself knows better.
    pub(super) fn marks_of(&self, known: &Session, counts_old: bool) -> ChatMarks {
        let list = &self.conversations;
        let conversation = list.find(known.id);
        let conversation = conversation.filter(|_| counts_old || list.is_up_to_date());
        let subject = self.subject(known.context);
        let is_named = !subject.names.is_empty() || known.context == ContextId::ROOT;
        let place = is_named.then(|| subject.to_string());
        let place = place.or_else(|| {
            let names = conversation?.path.iter().skip(1);
            let names: Vec<_> = names.map(|it| shown(&it.name)).collect();
            (!names.is_empty()).then(|| names.join("/"))
        });
        let zone = if self.lacks_zone() { " UTC" } else { "" };
        ChatMarks {
            called: known.called(self.zone()),
            place,
            last: known.active.local(self.zone()).in_words() + zone,
            waits: self.waits_in(known, true).unwrap_or(false),
        }
    }

    /// Whether a call in a session waits, as it is `known`, or `None` where nothing that was read says. What is being read
    /// again, or couldn't be, `counts_old` where there is nothing better: as the question is first asked.
    pub(super) fn waits_in(&self, known: &Session, counts_old: bool) -> Option<bool> {
        let list = &self.conversations;
        let listed = list.find(known.id);
        let listed = listed.filter(|_| counts_old || list.is_up_to_date());
        // What was read before something last happened says nothing of what waits now.
        let listed = listed.filter(|it| it.session.active == known.active);
        let chat = self.chat(known.id);
        let chat = chat.filter(|it| counts_old || matches!(it.thread, Load::Ready(_)));
        let thread = chat.and_then(|chat| chat.thread.shown());
        let thread = thread.filter(|it| it.session().active == known.active);
        let waits =
            |it: &Thread| it.asks().next().is_some() || it.unreadable_asks().next().is_some();
        let said = [listed.map(|it| it.needs_decision), thread.map(waits)];
        said.into_iter().flatten().reduce(|one, other| one || other)
    }

    /// Whether nothing of this client's is under way in a session. An answer that another client waits for holds it too, and
    /// the service alone knows of that: it refuses the delete.
    pub(super) fn check_idle(&self, session: SessionId) -> Result<(), Refusal> {
        let is_held = self.chat(session).is_some_and(|it| it.to_send.is_some());
        if is_held || self.is_busy_in(session) {
            return Err(Refusal::Unfinished(UNDER_WAY.to_owned()));
        }
        Ok(())
    }

    /// Whether a session isn't being deleted, so that something may be sent to it: the two could arrive in either order.
    pub(super) fn check_stays(
        &self,
        context: ContextId,
        session: SessionId,
    ) -> Result<(), Refusal> {
        let goes = self.is_deleting(Target::Chat(context, session));
        (!goes).then_some(()).ok_or(Refusal::Busy)
    }

    /// Takes a session as the service says that it is now, and whether a call in it `waits`, wherever it shows, and reads what
    /// has happened in it.
    pub(super) fn chat_altered(&mut self, now: &Session, waits: bool) {
        self.conversations.see(now, waits);
        if let View::Sessions(view) = &mut self.view {
            let listed = view.sessions.entries_mut().iter_mut().flatten();
            for session in listed.filter(|it| it.id == now.id) {
                *session = now.clone();
            }
        }
        let chat = self.chat_mut(now.id);
        if let Some(thread) = chat.and_then(|chat| chat.thread.shown_mut()) {
            thread.see(now.clone());
        }
        self.read_chat_everywhere(now.context, now.id);
    }

    /// Reads a session again wherever it shows.
    pub(super) fn read_chat_everywhere(&mut self, context: ContextId, session: SessionId) {
        let lists = matches!(self.view, View::Sessions(_)) && self.selected == context;
        let topics = lists.then_some(Topic::View).into_iter();
        let topics = topics.chain([Topic::Chat(session)]);
        let topics = topics.chain(self.topic_of_said(session));
        let topics: Vec<_> = topics.chain(self.topic_of_conversations()).collect();
        self.touch(&topics);
    }

    /// Shows what is left once a session is gone: the list of its context's, in the place of the session. What was written there
    /// and not sent is kept where it was, with a notice that leads to it.
    pub(super) fn chat_deleted(&mut self, context: ContextId, session: SessionId) {
        self.conversations.take_out(session);
        if let View::Sessions(view) = &mut self.view {
            view.sessions.take_out(|entry| match entry {
                Ok(own) => own.id == session,
                Err(unreadable) => unreadable.id == Some(session),
            });
        }
        // What is on its way there comes to nothing, and its own end says so: the session is read again then.
        if !self.is_busy_in(session) {
            self.forget_chat(context, session);
        }
        self.read_chat_everywhere(context, session);
    }

    fn forget_chat(&mut self, context: ContextId, session: SessionId) {
        let names = self.chat(session).map(Chat::names).unwrap_or_default();
        self.strand(session, &names);
        self.doubts.end(&Aim::Decide(session));
        self.doubts.end(&Aim::Keep(Keep::Session(context, session)));
        let is_its = |key: &NoticeKey| match key {
            NoticeKey::Waits(of)
            | NoticeKey::Broke(of)
            | NoticeKey::Decided(of)
            | NoticeKey::PassedOn(of, _) => *of == session,
            _ => false,
        };
        let keys = self.notices.iter().map(|(key, _)| key);
        let keys: Vec<NoticeKey> = keys.filter(|key| is_its(key)).cloned().collect();
        for key in &keys {
            self.notices.clear(key);
        }
        if self.shows(session) {
            self.show(if self.has_areas {
                Location::Chats
            } else {
                Location::Sessions(context)
            });
        }
        self.left
            .forget(|it| matches!(it, Location::Session { session: own, .. } if *own == session));
        self.chats.retain(|chat| chat.id != session);
    }
}
