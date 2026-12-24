//! The calls that wait for a person: choosing on them, sending that, and what became of it. It works on the
//! [`Chat`](crate::chat::Chat)s that [`State`] holds, whose [choices](crate::decisions) have an owner of their own, as has
//! [what an approval for always adds](crate::always).

use std::collections::BTreeSet;

use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::{Decided, Pending};
use mikoshi_domain::id::{ContextId, InteractionId, SessionId};

use super::State;
use crate::always::{Allows, Called};
use crate::chat::Chat;
use crate::command::{Address, Choice, NoticeKey, Refusal};
use crate::decisions::Went;
use crate::doubt::{Aim, Doubt};
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::{Source, Trouble};
use crate::view::View;

/// Commands.
impl State {
    pub(super) fn check_choose(
        &self,
        session: SessionId,
        call: InteractionId,
        choice: Option<Choice>,
    ) -> Result<(), Refusal> {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        let ask = chat.waits_with(call).ok_or(Refusal::NotThere)?;
        self.check_free(chat)?;
        // A rule is added by nobody who can't know which.
        if choice == Some(Choice::Always(true)) {
            return self.check_always(chat, ask);
        }
        Ok(())
    }

    fn check_free(&self, chat: &Chat) -> Result<(), Refusal> {
        if self.is_busy_in(chat.id) {
            return Err(Refusal::Sending);
        }
        let is_known = !chat.choices.is_sent();
        is_known.then_some(()).ok_or(Refusal::Undecided)
    }

    fn check_always(&self, chat: &Chat, ask: &Pending) -> Result<(), Refusal> {
        match self.allows_of(chat, ask) {
            Allows::Rule { .. } => Ok(()),
            other => Err(Refusal::Unfinished(other.to_string())),
        }
    }

    pub(super) fn choose(&mut self, session: SessionId, call: InteractionId, choice: Choice) {
        if let Some(chat) = self.chat_mut(session) {
            chat.choose(call, choice);
        }
    }

    pub(super) fn check_note(&self, call: InteractionId) -> Result<(), Refusal> {
        let chat = self.shown_chat().ok_or(Refusal::NotThere)?;
        self.check_choose(chat.id, call, None)
    }

    pub(super) fn write_note(&mut self, call: InteractionId, note: String) {
        if let View::Session(view) = &self.view {
            let session = view.session;
            if let Some(chat) = self.chat_mut(session) {
                chat.note(call, note);
            }
        }
    }

    /// The decisions have to be those that are chosen now, on exactly the calls that wait now. What was made of another
    /// moment, such as a press that was on its way as a call came, went or changed, goes nowhere.
    pub(super) fn check_decide(
        &self,
        session: SessionId,
        decisions: &[Decided],
    ) -> Result<(), Refusal> {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        self.check_there(chat.context)?;
        self.check_free(chat)?;
        let chosen = chat.decisions()?;
        let is_so =
            decisions.len() == chosen.len() && chosen.iter().all(|it| decisions.contains(it));
        is_so.then_some(()).ok_or(Refusal::ChoicesChanged)
    }

    pub(super) fn decide(&mut self, session: SessionId, decisions: Vec<Decided>) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        chat.trouble = None;
        chat.choices.send();
        let context = chat.context;
        let source = Source::Decisions(context, session, decisions);
        self.post(Address::Session(context, session), source, None);
    }
}

/// What there is to say.
impl State {
    /// What approving a call of the session that shows for always would add. `None` where it doesn't wait.
    pub fn allows(&self, call: InteractionId) -> Option<Allows> {
        let chat = self.shown_chat()?;
        Some(self.allows_of(chat, chat.waits_with(call)?))
    }

    fn allows_of(&self, chat: &Chat, ask: &Pending) -> Allows {
        match chat.asker(ask).1 {
            Some(on) => self.always.of(ask, on),
            None => Allows::NoPlace,
        }
    }

    /// Whether the service lists the tool that a call of the session that shows is of. `None` where that isn't known.
    pub fn lists_tool(&self, ask: &Pending) -> Option<bool> {
        let on = self.shown_chat()?.asker(ask).1?;
        self.always.lists(ask, on)
    }

    /// What the context is called that a call which shows names [as its target](Pending::target), or that this isn't known.
    pub fn called(&self, target: ContextId) -> Called {
        self.always.named(target)
    }

    /// Why the last decisions of a session weren't taken, or that nobody knows.
    pub fn trouble_of_decisions(&self, session: SessionId) -> Option<&Trouble> {
        let doubt = self.doubts.of(&Aim::Decide(session)).map(Doubt::trouble);
        doubt.or_else(|| self.chat(session)?.trouble())
    }

    /// Reads what approving the calls that show for always would add, and what the contexts are called that sub-agents work
    /// over.
    pub(super) fn follow_always(&mut self) {
        let (mut on, mut called) = (BTreeSet::new(), BTreeSet::new());
        if let Some(chat) = self.shown_chat().filter(|_| !self.is_read_only) {
            for ask in chat.waiting_calls() {
                let own: Option<ContextId> = chat.asker(ask).1;
                on.extend(own);
                called.extend(own);
                called.extend(ask.target());
            }
        }
        let thread = self.shown_chat().and_then(|chat| chat.thread.shown());
        let workers = thread.into_iter().flat_map(Thread::workers);
        called.extend(workers.map(|it| it.subagent().target));
        self.always.follow(&on, &called);
    }
}

/// What becomes of them.
impl State {
    /// Takes in what an answer that decisions started tells of whether the service has them: it keeps them with the turn
    /// they start, and only what came of an approved call can come before that.
    pub(super) fn decisions_go_on(&mut self, session: SessionId, update: &Update) {
        let may_come_before = matches!(
            update,
            Update::Returned { .. } | Update::Unreadable(_) | Update::Ended(_)
        );
        if !may_come_before
            && let Some(chat) = self.chat_mut(session)
            && chat.choices.is_sent()
        {
            chat.choices.taken();
        }
    }

    /// Takes in how an answer ended. Says whether that leaves it unknown what became of the decisions.
    pub(super) fn decisions_end(&mut self, session: SessionId, ending: &Ending) -> bool {
        let is_whole = matches!(ending, Ending::Done | Ending::Asks(_));
        let Some(chat) = self.chat_mut(session) else {
            return false;
        };
        let was_sent = chat.choices.is_sent();
        if is_whole {
            if was_sent {
                chat.choices.taken();
            }
            self.keep_choices(session);
            return false;
        }
        if was_sent {
            self.doubt_decisions(session, Trouble::NotSaid);
        }
        was_sent
    }

    /// Takes in that the decisions of a session got no answer, or were refused.
    pub(super) fn decisions_refused(&mut self, session: SessionId, trouble: Trouble) {
        if trouble.may_be_done() {
            return self.doubt_decisions(session, trouble);
        }
        let text = trouble.of_decisions();
        if let Some(chat) = self.chat_mut(session) {
            chat.choices.give_back();
            chat.trouble = Some(trouble);
        }
        self.note_broken(session, &text);
    }

    fn doubt_decisions(&mut self, session: SessionId, trouble: Trouble) {
        let Some(chat) = self.chat(session) else {
            return;
        };
        let text = chat.said_of(&trouble.of_decisions());
        let to = Location::Session {
            context: chat.context,
            session,
            agent: None,
        };
        let told = text.clone();
        self.doubts
            .put(Doubt::of_decisions(session, trouble, Notice { text, to }));
        self.tell(told);
    }

    /// Takes in the calls that wait as they were just read. Where decisions were sent and not heard of, that says what
    /// became of them, once the service has had the time to notice that nobody listens. It says whether to look again.
    pub(super) fn settle_decisions(&mut self, session: SessionId) -> bool {
        let Some(chat) = self.chats.iter().find(|chat| chat.id == session) else {
            return false;
        };
        if chat.thread.error().is_some() {
            // The session is gone, or can't be read at all; that is said in its place.
            let is_gone = chat.thread.error().is_some_and(|it| it.is_gone());
            if is_gone
                && self.doubts.end(&Aim::Decide(session)).is_some()
                && let Some(chat) = self.chat_mut(session)
            {
                chat.choices.taken();
            }
            return false;
        }
        if !chat.choices.is_sent() {
            self.keep_choices(session);
            return false;
        }
        if self.is_busy_in(session) || chat.stale.is_some() {
            return false;
        }
        let waits = chat.choices.wait(&chat.waiting_calls());
        if waits && chat.looks > 0 {
            return true;
        }
        self.doubts.end(&Aim::Decide(session));
        let Some(chat) = self.chat_mut(session) else {
            return false;
        };
        if waits {
            chat.choices.give_back();
            self.say_of_decisions(session, Trouble::NotDecided);
        } else {
            chat.choices.taken();
            self.tell_of(session, "The calls were decided, by you or by someone else");
        }
        false
    }

    /// Forgets what was chosen on calls that don't wait any more as they were, and tells the person where that is lost.
    fn keep_choices(&mut self, session: SessionId) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        let asks: Vec<Pending> = chat.waiting_calls().into_iter().cloned().collect();
        let went = chat.choices.keep(&asks.iter().collect::<Vec<_>>());
        match went {
            Some(Went::Gone) => self.say_of_decisions(session, Trouble::DecidedElsewhere),
            Some(Went::Changed) => self.say_of_decisions(session, Trouble::AskChanged),
            None => {}
        }
    }

    /// Says what became of the decisions, where the person is and where the calls were.
    fn say_of_decisions(&mut self, session: SessionId, trouble: Trouble) {
        let text = trouble.of_decisions();
        if let Some(chat) = self.chat_mut(session) {
            chat.trouble = Some(trouble);
        }
        self.note_broken(session, &text);
    }

    /// Lets the person decide anew where they want to know no more of what became of the last decisions.
    pub(super) fn dismiss_decisions(&mut self, key: &NoticeKey) {
        if let NoticeKey::Decided(session) = key
            && let Some(chat) = self.chat_mut(*session)
        {
            chat.choices.give_back();
        }
    }
}
