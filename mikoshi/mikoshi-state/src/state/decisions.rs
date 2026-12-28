//! The calls that wait for a person: choosing on them, sending that, and what became of it. It works on the
//! [`Chat`](crate::chat::Chat)s that [`State`] holds, whose [choices](crate::decisions) have an owner of their own, as has
//! [what an approval for always adds](crate::always).

use std::collections::BTreeSet;
use std::time::Duration;

use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::{Decided, Pending};
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::{ContextId, SessionId};

use super::State;
use super::fresh::{Live, Topic};
use crate::always::{Allows, Called, Reach};
use crate::chat::{Chat, ToSend};
use crate::command::{Address, Choice, Refusal};
use crate::decisions::{Adds, Went};
use crate::doubt::{Aim, Doubt};
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::numbers::CallNumber;
use crate::request::{Calls, Pace, Request, Source, Trouble, Wait};
use crate::view::View;

/// How long decisions wait for the calls to be read again. A read may take 90 s with its tries, and by then a
/// person no longer expects an approval of theirs to go.
const HELD: Duration = Duration::from_secs(10);

/// What became of what a person was told that an approval for always adds.
enum Stands {
    /// It is so still.
    AsSaid,
    /// Whether it is can't be told now, for this reason.
    Unknown(String),
    /// It would add something else, or nothing.
    Otherwise,
}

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
        let is_verdict = matches!(choice, Choice::Approve | Choice::Deny);
        // A press that was only to keep a choice sends nothing.
        if ask != shown || !chat.takes_choices(ask) || is_verdict && chat.sends_all(ask) {
            return Err(Refusal::ChoicesChanged);
        }
        // A rule is added by nobody who can't know which.
        if choice == Choice::Always(true) {
            let unfinished = |why: Box<Allows>| Refusal::Unfinished(why.to_string());
            return self.adds(chat, ask).map(drop).map_err(unfinished);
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

    /// What approving a call for always adds, or why there is nothing to say of that.
    fn adds(&self, chat: &Chat, ask: &Pending) -> Result<Adds, Box<Allows>> {
        let by = chat.asker(ask).ok_or(Box::new(Allows::NoPlace))?;
        match self.always.of(ask, by.context) {
            Allows::Rule { rule, on, .. } => Ok(Adds { by, rule, on }),
            other => Err(Box::new(other)),
        }
    }

    /// Whether that is still what the person was told as they ticked it.
    fn stands(&self, chat: &Chat, ask: &Pending, said: &Adds) -> Stands {
        let why = match self.adds(chat, ask) {
            Ok(now) if now == *said => return Stands::AsSaid,
            Ok(now) => {
                let mut named = ask.target().into_iter().chain([now.by.context]);
                if named.all(|it| self.always.named(it) != Called::Unread) {
                    return Stands::Otherwise;
                }
                "What a context is called that it is about can't be read now.".to_owned()
            }
            Err(why) if matches!(*why, Allows::Reading | Allows::Unread(_)) => why.to_string(),
            Err(_) => return Stands::Otherwise,
        };
        Stands::Unknown(why)
    }

    /// While decisions wait for the calls to be read again, one that changes takes them back.
    pub(super) fn choose(&mut self, session: SessionId, call: &Pending, choice: Choice) {
        let adds = self.chat(session).and_then(|it| self.adds(it, call).ok());
        if let Some(chat) = self.chat_mut(session) {
            let own = chat.choices.of(call);
            let is_so = match choice {
                Choice::Approve => own.approves == Some(true),
                Choice::Deny => own.approves == Some(false),
                Choice::Always(always) => own.always == always,
            };
            if is_so {
                return;
            }
            chat.take_back();
            chat.choose(call, choice, adds);
        }
    }

    pub(super) fn add_note(&mut self, call: CallNumber) {
        if let View::Session(view) = &self.view {
            let session = view.session;
            if let Some(chat) = self.chat_mut(session) {
                chat.open_note(call);
            }
        }
    }

    pub(super) fn check_note(&self, call: CallNumber) -> Result<(), Refusal> {
        let chat = self.shown_chat().ok_or(Refusal::NotThere)?;
        let ask = chat.numbered(call).filter(|it| chat.takes_choices(it));
        ask.ok_or(Refusal::NotThere)?;
        self.check_free(chat)
    }

    pub(super) fn write_note(&mut self, call: CallNumber, note: String) {
        if let View::Session(view) = &self.view {
            let session = view.session;
            if let Some(chat) = self.chat_mut(session) {
                let own = chat.chosen(call);
                if own.approves == Some(false) && own.note != note {
                    chat.take_back();
                }
                chat.note(call, note);
            }
        }
    }

    /// The decisions have to be those that are chosen now and this one, on exactly the calls that wait now. What was made of another
    /// moment, such as a press that was on its way as a call came, went or changed, goes nowhere. So does an approval for
    /// always, unless it adds what the person was told as they ticked it, since a rule stays.
    ///
    /// While decisions wait for the calls to be read again, the same aren't taken once more. Others on the same call take their
    /// place: the person changed their mind.
    pub(super) fn check_decide(
        &self,
        session: SessionId,
        (shown, approves): (&Pending, bool),
        decisions: &[Decided],
    ) -> Result<(), Refusal> {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        self.check_free(chat)?;
        let ask = chat.waits_with(shown.id).ok_or(Refusal::NotThere)?;
        self.check_chosen(chat, Some((shown, approves)), decisions)?;
        if ask != shown || !chat.sends_all(ask) {
            return Err(Refusal::ChoicesChanged);
        }
        let held = chat.to_send.as_ref();
        if held.is_some_and(|it| is_same(&it.decided, decisions)) {
            return Err(Refusal::Checking);
        }
        self.check_ticks(chat, Some((shown, approves)))
    }

    /// Whether these are the decisions that are chosen, with this one `too`.
    fn check_chosen(
        &self,
        chat: &Chat,
        too: Option<(&Pending, bool)>,
        decisions: &[Decided],
    ) -> Result<(), Refusal> {
        self.check_there(chat.context)?;
        self.check_stays(chat.context, chat.id)?;
        self.check_free(chat)?;
        let chosen = chat.decisions_with(too)?;
        is_same(&chosen, decisions)
            .then_some(())
            .ok_or(Refusal::ChoicesChanged)
    }

    /// Whether each approval for always adds what the person was told as they ticked it. What is denied adds nothing.
    fn check_ticks(&self, chat: &Chat, too: Option<(&Pending, bool)>) -> Result<(), Refusal> {
        for (ask, said) in chat.ticked() {
            let own = too.filter(|it| it.0 == ask).map(|it| it.1);
            if own.or(chat.choices.of(ask).approves) != Some(true) {
                continue;
            }
            match self.stands(chat, ask, said) {
                Stands::AsSaid => {}
                Stands::Unknown(why) => return Err(Refusal::Unfinished(why)),
                Stands::Otherwise => return Err(Refusal::ChoicesChanged),
            }
        }
        Ok(())
    }

    /// Reads the calls again, and then [sends](Self::send_checked) them: nothing may have told of a change, and an approval
    /// can't be taken back. A [slow read](Chat::slow_read) does for this: it was asked for after an earlier press.
    pub(super) fn decide(
        &mut self,
        session: SessionId,
        (call, approves): (&Pending, bool),
        decisions: Vec<Decided>,
    ) {
        let choice = if approves {
            Choice::Approve
        } else {
            Choice::Deny
        };
        let adds = self.chat(session).and_then(|it| self.adds(it, call).ok());
        let turn = self.next_turn();
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        chat.trouble = None;
        chat.choose(call, choice, adds);
        chat.choices.sends(call);
        chat.to_send = Some(ToSend {
            decided: decisions,
            makers: chat.makers(),
            turn,
        });
        if chat.slow_read.is_none() {
            self.read_chat_again(session);
            self.ask_anew();
        }
    }

    fn is_read_now(&self, chat: &Chat) -> bool {
        chat.thread.is_reading() || self.reads_later(Topic::Chat(chat.id))
    }

    /// The time that decisions are held for, for each session where some are, and that a slow read counts for once it came.
    pub(super) fn held_decisions(&self) -> impl Iterator<Item = Wait> {
        let turns = self.chats.iter().flat_map(|chat| {
            let read = chat.slow_read.filter(|_| !self.is_read_now(chat));
            read.into_iter()
                .chain(chat.to_send.as_ref().map(|it| it.turn))
        });
        turns.map(|turn| Wait {
            turn,
            request: Request::Pause(HELD),
            pace: Pace::Now,
        })
    }

    /// Lets go of the decisions whose time is over: the person stays the one who sends. The read goes on.
    pub(super) fn let_decisions_go(&mut self, turn: u64) {
        let next = self.next_turn();
        for chat in &mut self.chats {
            chat.slow_read = chat.slow_read.filter(|it| *it != turn);
        }
        let is_its = |chat: &&mut Chat| chat.to_send.as_ref().is_some_and(|it| it.turn == turn);
        if let Some(chat) = self.chats.iter_mut().find(is_its) {
            chat.to_send = None;
            chat.slow_read = Some(next);
            let session = chat.id;
            self.say_of_decisions(session, Trouble::Withheld(Refusal::SlowRead));
        }
    }

    /// Sends the decisions whose calls were read again since the press, where that says what the person saw, whose each call
    /// is included. Else they are let go, the choices stay, and the person is told. They are let go at once where the person
    /// has sent something else since, where what waits or was chosen is no longer that, or where a word has come of the
    /// choices.
    pub(super) fn send_checked(&mut self) {
        let is_waiting = |chat: &Chat, held: &ToSend| {
            self.is_read_now(chat)
                && chat.trouble.is_none()
                && self.check_chosen(chat, None, &held.decided).is_ok()
        };
        let held = self
            .chats
            .iter()
            .filter_map(|it| Some((it, it.to_send.as_ref()?)));
        let ready = held.filter(|(chat, held)| !is_waiting(chat, held));
        let ready: Vec<SessionId> = ready.map(|(chat, _)| chat.id).collect();
        for session in ready {
            let Some(chat) = self.chat_mut(session) else {
                continue;
            };
            let Some(held) = chat.to_send.take() else {
                continue;
            };
            // Old until a read comes through, also while one is tried again.
            let is_old = chat.thread.error().is_some();
            let unread = chat
                .thread
                .error()
                .filter(|_| chat.thread.shown().is_none());
            let kept_back = match (&chat.trouble, unread) {
                (Some(trouble), _) if trouble.says_withheld() => continue,
                (Some(trouble), _) => Some(Trouble::WithheldToo(Box::new(trouble.clone()))),
                (None, Some(error)) if error.is_gone() => Some(Trouble::NoSession),
                (None, Some(_)) => Some(Trouble::Withheld(Refusal::CallsOld)),
                (None, None) => None,
            };
            let is_its = chat.makers() == held.makers;
            let Some(chat) = self.chat(session) else {
                continue;
            };
            let checked = self.check_chosen(chat, None, &held.decided);
            let checked = checked.and_then(|()| self.check_ticks(chat, None));
            let kept_back = kept_back.or_else(|| match checked {
                Err(why) => Some(Trouble::Withheld(why)),
                Ok(()) if is_old => Some(Trouble::Withheld(Refusal::CallsOld)),
                Ok(()) if !is_its => Some(Trouble::Withheld(Refusal::OtherAgent)),
                Ok(()) => None,
            });
            match kept_back {
                Some(trouble) => self.say_of_decisions(session, trouble),
                None => self.post_decisions(session, held.decided),
            }
        }
    }

    /// Asks the person again where every call is chosen on and that isn't on its way, nor unknown: as it wasn't sent, or as
    /// what was still open went. Then a press sends them, and none is without one that does.
    pub(super) fn ask_once_more(&mut self) {
        let is_left = |chat: &&Chat| {
            chat.to_send.is_none() && self.check_free(chat).is_ok() && chat.decisions().is_ok()
        };
        let left: Vec<SessionId> = self.chats.iter().filter(is_left).map(Chat::id).collect();
        for session in left {
            if let Some(chat) = self.chat_mut(session) {
                chat.choices.ask_again(None);
            }
        }
    }

    /// Tells the person that a slow read came, or failed, where they were last told that it goes on.
    pub(super) fn tell_of_slow_reads(&mut self) {
        let slow = Some(Trouble::Withheld(Refusal::SlowRead));
        let over = self.chats.iter().filter(|chat| chat.trouble == slow);
        let over = over.filter(|chat| !self.is_read_now(chat));
        let over: Vec<_> = over.map(|chat| (chat.id, chat.slow_read)).collect();
        for (session, read) in over {
            let why = read.map_or(Refusal::CallsOld, |_| Refusal::ReadSince);
            self.say_of_decisions(session, Trouble::Withheld(why));
        }
    }

    fn post_decisions(&mut self, session: SessionId, decisions: Vec<Decided>) {
        let Some(chat) = self.chat(session) else {
            return;
        };
        let context = chat.context;
        let source = Source::Decisions(context, session, decisions);
        self.post(Address::Session(context, session), source, None);
    }
}

/// What there is to say.
impl State {
    /// What approving a call of the session that shows for always would add. `None` where it doesn't wait.
    pub fn allows(&self, call: CallNumber) -> Option<Allows> {
        let chat = self.shown_chat()?;
        Some(self.allows_of(chat, chat.numbered(call)?))
    }

    pub(crate) fn allows_of(&self, chat: &Chat, ask: &Pending) -> Allows {
        match chat.asker(ask) {
            Some(asker) => self.always.of(ask, asker.context),
            None => Allows::NoPlace,
        }
    }

    /// Whether the service lists the tool that a call is of, as it was read last. `None` where it never was.
    pub fn lists_tool(&self, ask: &Pending) -> Option<bool> {
        self.always.lists(ask)
    }

    /// What the context is called that a call which shows names [as its target](Pending::target), or that a sub-agent of the
    /// session which shows works over, or that this isn't known.
    pub fn called(&self, target: ContextId) -> Called {
        self.always.named(target)
    }

    /// Where the context lies that a call of the session which shows names as its target, seen from the session's own, whose
    /// ever call it is. `None` where it names none.
    pub fn reach(&self, ask: &Pending) -> Option<Reach> {
        let session = self.shown_chat()?.context;
        let names = ask.names_target();
        let is_heard = self.live == Live::Connected;
        names.then(|| self.always.reach(ask.target(), session, is_heard))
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
                called.extend(ask.names_target().then_some(chat.context));
            }
        }
        let thread = self.shown_chat().and_then(|chat| chat.thread.shown());
        let workers = thread.into_iter().flat_map(Thread::workers);
        called.extend(workers.map(|it| it.subagent().target));
        self.always.follow(&on, &called);
        self.take_always_back();
    }

    /// Takes always back where it would add something else than the person was told as they ticked it, and tells them. What
    /// is on its way, or may have arrived, is theirs no more to change.
    fn take_always_back(&mut self) {
        let Some(chat) = self.shown_chat().filter(|it| self.check_free(it).is_ok()) else {
            return;
        };
        let ticked = chat.ticked();
        let lost =
            ticked.filter(|(ask, said)| matches!(self.stands(chat, ask, said), Stands::Otherwise));
        let lost: Vec<Pending> = lost.map(|(ask, _)| ask.clone()).collect();
        if lost.is_empty() {
            return;
        }
        let session = chat.id;
        let tools = tools_of(&lost);
        let chat = self.chat_mut(session);
        let said = chat.and_then(|chat| {
            chat.choices.take_always_back(&lost);
            chat.trouble.take()
        });
        let before = match said {
            Some(Trouble::AlwaysOtherwise { before, .. }) => before,
            said => said.map(Box::new),
        };
        self.say_of_decisions(session, Trouble::AlwaysOtherwise { tools, before });
    }
}

/// Whether both are the same decisions, in whatever order.
fn is_same(one: &[Decided], other: &[Decided]) -> bool {
    one.len() == other.len() && one.iter().all(|it| other.contains(it))
}

/// The tools that these calls are of, each once.
fn tools_of(calls: &[Pending]) -> String {
    let names = calls.iter().map(|it| marked_strictly(&it.call.name));
    let names: BTreeSet<String> = names.collect();
    names.into_iter().collect::<Vec<_>>().join(" and ")
}

/// What becomes of them.
impl State {
    /// Takes in what the answer that the decisions started tells of whether the service has them. No other answer tells
    /// anything of them.
    ///
    /// It keeps them all at once: with the turn that what came of the main agent's calls makes, or, where none of the calls is
    /// that agent's, before anything else. An approved call runs before that turn is kept, and a sub-agent that it starts
    /// works beside it. So what shows that they are kept is that the main agent goes on, or a sub-agent whose own calls were
    /// decided.
    pub(super) fn decisions_go_on(&mut self, session: SessionId, update: &Update) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        let is_kept = match update {
            Update::Took { agent, .. }
            | Update::Text { agent, .. }
            | Update::Called { agent, .. }
            | Update::Committed { agent, .. } => agent.is_none(),
            Update::Redirected { .. } => true,
            Update::Started { agent, .. } => {
                // The thread has forgotten what waited by now, as the answer began.
                let mut asks = chat.choices.asks();
                asks.any(|ask| chat.asker(ask).is_some_and(|it| it.agent == Some(*agent)))
            }
            Update::Returned { .. }
            | Update::Paused { .. }
            | Update::Finished { .. }
            | Update::Ended(_)
            | Update::Unreadable(_) => false,
        };
        if is_kept {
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
        let what = trouble.of_decisions();
        let text = chat.said_of(&what);
        let to = Location::Session {
            context: chat.context,
            session,
            agent: None,
        };
        self.doubts
            .put(Doubt::of_decisions(session, trouble, Notice { text, to }));
        if let Some(chat) = self.chat_mut(session) {
            chat.choices.may_have_arrived();
        }
        self.tell_of(session, &what);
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
            // The session is gone, or can't be read at all; that is said in its place. Or what shows of it is old, and says
            // nothing of what became of them.
            if is_in_doubt && error.is_gone() {
                chat.choices.taken();
                self.doubts.end(&aim);
            }
            return false;
        }
        if is_busy {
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
            Some(Went::Unclear { sent, unsent }) => {
                let [sent, unsent] = [sent, unsent].map(|calls| Calls {
                    count: calls.len(),
                    tools: tools_of(&calls),
                });
                self.say_of_decisions(session, Trouble::DecidedUnclear { sent, unsent });
            }
            Some(Went::Gone) => self.say_of_decisions(session, Trouble::WaitNoMore),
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
