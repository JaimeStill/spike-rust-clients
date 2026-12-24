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
use crate::command::{Address, Choice, Refusal};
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
        shown: &Pending,
        choice: Choice,
    ) -> Result<(), Refusal> {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        let ask = chat.waits_with(shown.id).ok_or(Refusal::NotThere)?;
        self.check_free(chat)?;
        if ask != shown {
            return Err(Refusal::ChoicesChanged);
        }
        // A rule is added by nobody who can't know which.
        if choice == Choice::Always(true) {
            return self.check_always(chat, ask);
        }
        Ok(())
    }

    fn check_free(&self, chat: &Chat) -> Result<(), Refusal> {
        if self.is_busy_in(chat.id) {
            return Err(Refusal::Sending);
        }
        let is_known = self.doubts.of(&Aim::Decide(chat.id)).is_none();
        is_known.then_some(()).ok_or(Refusal::Undecided)
    }

    fn check_always(&self, chat: &Chat, ask: &Pending) -> Result<(), Refusal> {
        match self.allows_of(chat, ask) {
            Allows::Rule { .. } => Ok(()),
            other => Err(Refusal::Unfinished(other.to_string())),
        }
    }

    pub(super) fn choose(&mut self, session: SessionId, call: &Pending, choice: Choice) {
        if let Some(chat) = self.chat_mut(session) {
            chat.choose(call, choice);
        }
    }

    pub(super) fn check_note(&self, call: InteractionId) -> Result<(), Refusal> {
        let chat = self.shown_chat().ok_or(Refusal::NotThere)?;
        chat.waits_with(call).ok_or(Refusal::NotThere)?;
        self.check_free(chat)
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
        match chat.asker(ask) {
            Some(asker) => self.always.of(ask, asker.context),
            None => Allows::NoPlace,
        }
    }

    /// Whether the service lists the tool that a call of the session that shows is of. `None` where that isn't known.
    pub fn lists_tool(&self, ask: &Pending) -> Option<bool> {
        let on = self.shown_chat()?.asker(ask)?.context;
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
                let own = chat.asker(ask).map(|it| it.context);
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
    /// Takes in what the answer that the decisions started tells of whether the service has them: it keeps them with the turn
    /// they start, and only what came of an approved call can come before that. No other answer tells anything of them.
    pub(super) fn decisions_go_on(&mut self, session: SessionId, update: &Update) {
        let may_come_before = matches!(
            update,
            Update::Returned { .. } | Update::Unreadable(_) | Update::Ended(_)
        );
        if !may_come_before && let Some(chat) = self.chat_mut(session) {
            chat.choices.taken();
        }
    }

    /// Takes in how an answer ended, which `is_theirs` says whether decisions started. Says whether that leaves it unknown
    /// what became of them.
    pub(super) fn decisions_end(
        &mut self,
        session: SessionId,
        ending: &Ending,
        is_theirs: bool,
    ) -> bool {
        let is_whole = matches!(ending, Ending::Done | Ending::Asks(_));
        let Some(chat) = self.chat_mut(session).filter(|_| is_theirs) else {
            return false;
        };
        if is_whole {
            chat.choices.taken();
            return false;
        }
        // The choices are held until the service has them.
        let is_unknown = !chat.choices.is_empty();
        if is_unknown {
            self.doubt_decisions(session, Trouble::NotSaid);
        }
        is_unknown
    }

    /// Takes in that the decisions of a session got no answer, or were refused.
    pub(super) fn decisions_refused(&mut self, session: SessionId, trouble: Trouble) {
        if trouble.may_be_done() {
            return self.doubt_decisions(session, trouble);
        }
        let text = trouble.of_decisions();
        if let Some(chat) = self.chat_mut(session) {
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
        if let Some(chat) = self.chat_mut(session) {
            chat.choices.may_have_arrived();
        }
        self.tell(told);
    }

    /// Takes in the calls that wait as they were just read. Where decisions were sent and not heard of, that says what
    /// became of them, once the service has had the time to notice that nobody listens. It says whether to look again.
    pub(super) fn settle_decisions(&mut self, session: SessionId) -> bool {
        let aim = Aim::Decide(session);
        let is_in_doubt = self.doubts.of(&aim).is_some();
        let is_busy = self.is_busy_in(session);
        let Some(chat) = self.chat_mut(session) else {
            return false;
        };
        if let Some(error) = chat.thread.error() {
            // The session is gone, or can't be read at all; that is said in its place.
            if is_in_doubt && error.is_gone() {
                chat.choices.taken();
                self.doubts.end(&aim);
            }
            return false;
        }
        if is_busy || chat.stale.is_some() {
            return false;
        }
        if !is_in_doubt {
            self.keep_choices(session);
            return false;
        }
        let waits = chat.choices.wait(&chat.waiting_calls());
        if waits && chat.looks > 0 {
            return true;
        }
        self.doubts.end(&aim);
        if waits {
            self.say_of_decisions(session, Trouble::NotDecided);
        }
        self.keep_choices(session);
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
            Some(Went::Unclear) => {
                if chat.trouble == Some(Trouble::NotDecided) {
                    chat.trouble = None;
                }
                self.tell_of(session, "The calls were decided, by you or by someone else");
            }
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
}
