//! What is sent to a session: messages and decisions, the answers that stream back, and stopping one.
//!
//! A message is no [`Change`](crate::command::Change). It has a lane of its own for each session, so an answer
//! that takes minutes keeps back neither a rename nor another session.

use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::{Decided, NewMessage, Queued, Session};
use mikoshi_domain::id::{ContextId, InteractionId, SessionId};

use super::State;
use super::fresh::Topic;
use crate::chat::{Chat, LOOKS, Standing};
use crate::command::{Address, Choice, NoticeKey, Refusal};
use crate::kit::load::Load;
use crate::location::Location;
use crate::request::{Heard, Listen, Source, Trouble};
use crate::view::View;

/// Something sent whose answer isn't over.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Post {
    listen: Listen,
    /// Where it goes, which is the session once a new one is made.
    pub(super) address: Address,
    /// Whether its answer has started.
    pub(super) has_started: bool,
    /// The most often that its agent can have been told the same words before it, where that is known.
    known: Option<usize>,
}

impl Post {
    pub(super) fn message(&self) -> Option<&NewMessage> {
        match &self.listen.source {
            Source::Message(_, message) => Some(message),
            _ => None,
        }
    }

    pub(super) fn is_in(&self, session: SessionId) -> bool {
        matches!(self.address, Address::Session(_, id) if id == session)
    }
}

/// Saying something, stopping an answer, and deciding.
impl State {
    /// A session takes a message while its answer streams, but not while the one before is on its way: the two
    /// could arrive in either order.
    pub(super) fn check_say(&self, address: Address, message: &NewMessage) -> Result<(), Refusal> {
        if let Address::Session(context, session) = address {
            let chat = self.chat(session).filter(|chat| chat.context == context);
            let thread = chat.ok_or(Refusal::NotThere)?.thread.shown();
            let thread = thread.ok_or(Refusal::NotRead)?;
            if let Some(agent) = message.agent() {
                let worker = thread.worker(agent).ok_or(Refusal::NotThere)?;
                if worker.subagent().status.is_ended() {
                    return Err(Refusal::Ended);
                }
            }
        } else if message.agent().is_some() {
            return Err(Refusal::NotThere);
        }
        self.check_there(address.context())?;
        self.check_lane(address)?;
        self.drafts.check_seen((address, message.agent()), message)
    }

    fn check_there(&self, context: ContextId) -> Result<(), Refusal> {
        let is_gone = self.is_cut_off() && context == self.selected;
        (!is_gone).then_some(()).ok_or(Refusal::CutOff)
    }

    fn check_lane(&self, address: Address) -> Result<(), Refusal> {
        let mut posts = self.posts.iter().filter(|post| post.address == address);
        let is_free = posts.all(|post| post.has_started);
        is_free.then_some(()).ok_or(Refusal::Sending)
    }

    pub(super) fn say(&mut self, address: Address, message: NewMessage) {
        let from = (address, message.agent());
        let event = self.drafts.take(from, &message);
        self.take_draft_events([event]);
        self.send_message(address, message);
    }

    /// Sends a message whose words are taken from where they were.
    pub(super) fn send_message(&mut self, address: Address, message: NewMessage) {
        self.drafts.forget_discarded();
        if let Address::Session(_, session) = address
            && let Some(chat) = self.chat_mut(session)
        {
            chat.trouble = None;
        }
        // What starts a session is noted once that is made.
        let known = match address {
            Address::New(_) => None,
            Address::Session(_, session) => self.note_sent(session, &message),
        };
        self.post(address, Source::Message(address, message), known);
    }

    /// Notes a message that goes to a session, and says how often its agent can have been told its words before.
    fn note_sent(&mut self, session: SessionId, message: &NewMessage) -> Option<usize> {
        let chat = self.chats.iter().find(|chat| chat.id == session)?;
        let from = (Address::Session(chat.context, session), message.agent());
        self.drafts.note_sent(from, message, chat.thread.shown())
    }

    fn post(&mut self, address: Address, source: Source, known: Option<usize>) {
        if let Address::Session(_, session) = address
            && let Some(chat) = self.chat_mut(session)
            && let Load::Reading(Some(thread)) = &chat.thread
        {
            // A read that is under way is cancelled. It is asked for again when the answer ends, or once the
            // message waits.
            chat.thread = Load::Ready(thread.clone());
        }
        let turn = self.next_turn();
        self.posts.push(Post {
            listen: Listen { turn, source },
            address,
            has_started: false,
            known,
        });
    }

    pub(super) fn check_stop(&self, session: SessionId) -> Result<(), Refusal> {
        let is_busy = self.is_busy_in(session);
        is_busy.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Stops listening, which is what stops the answer. What was on its way and has no answer may have arrived,
    /// so it goes back to where it was written until the session says.
    pub(super) fn stop(&mut self, session: SessionId) {
        let (stopped, others) = std::mem::take(&mut self.posts)
            .into_iter()
            .partition(|post| post.is_in(session));
        self.posts = others;
        let stopped: Vec<Post> = stopped;
        if stopped.iter().any(|post| post.has_started) {
            self.end_answer(session, Ending::Cut(None));
        }
        for post in stopped.iter().filter(|post| !post.has_started) {
            self.refuse(post, Trouble::Died);
        }
        self.look_again(session);
    }

    pub(super) fn check_choose(
        &self,
        session: SessionId,
        call: InteractionId,
    ) -> Result<(), Refusal> {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        chat.waits_with(call).ok_or(Refusal::NotThere)?;
        let is_busy = self.is_busy_in(session);
        (!is_busy).then_some(()).ok_or(Refusal::Sending)
    }

    pub(super) fn choose(&mut self, session: SessionId, call: InteractionId, choice: Choice) {
        if let Some(chat) = self.chat_mut(session) {
            chat.choose(call, choice);
        }
    }

    pub(super) fn check_note(&self, call: InteractionId) -> Result<(), Refusal> {
        let chat = self.shown_chat().ok_or(Refusal::NotThere)?;
        self.check_choose(chat.id, call)
    }

    pub(super) fn write_note(&mut self, call: InteractionId, note: String) {
        if let View::Session(view) = &self.view {
            let session = view.session;
            if let Some(chat) = self.chat_mut(session) {
                chat.note(call, note);
            }
        }
    }

    /// The decisions have to be on exactly the calls that wait, which are all decided at once.
    pub(super) fn check_decide(
        &self,
        session: SessionId,
        decisions: &[Decided],
    ) -> Result<(), Refusal> {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        self.check_there(chat.context)?;
        if self.is_busy_in(session) {
            return Err(Refusal::Sending);
        }
        let thread = chat.thread.shown().ok_or(Refusal::NotRead)?;
        let asks: Vec<_> = thread.asks().map(|ask| &ask.call.id).collect();
        let decided: Vec<_> = decisions.iter().map(|it| &it.call).collect();
        let is_all = !asks.is_empty()
            && asks.len() == decided.len()
            && asks.iter().all(|ask| decided.contains(ask));
        is_all.then_some(()).ok_or(Refusal::NotThere)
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

/// What is heard.
impl State {
    pub(super) fn post_listens(&self) -> impl Iterator<Item = Listen> {
        self.posts.iter().map(|post| post.listen.clone())
    }

    /// Whether a post's next piece has its turn. A message sent while an answer ended starts another, and the two
    /// connections race, so what the second tells waits for the end of the first.
    pub(super) fn has_turn(&self, listen: &Listen, heard: &Heard) -> bool {
        let is_at_once = matches!(heard, Heard::Made(_) | Heard::Queued(_) | Heard::Refused(_));
        let Some(post) = self.posts.iter().find(|post| post.listen == *listen) else {
            return true;
        };
        let mut others = self.posts.iter().filter(|it| it.address == post.address);
        is_at_once || !others.any(|it| it.has_started && it.listen.turn < listen.turn)
    }

    pub(super) fn hear_post(&mut self, listen: &Listen, heard: Heard) {
        let Some(index) = self.posts.iter().position(|post| post.listen == *listen) else {
            return;
        };
        match heard {
            Heard::Made(session) => self.session_made(index, session),
            Heard::Queued(message) => {
                let post = self.posts.remove(index);
                self.queued(&post, message);
            }
            Heard::Started => {
                let post = &mut self.posts[index];
                post.has_started = true;
                let decided = matches!(post.listen.source, Source::Decisions(..));
                if let Address::Session(_, session) = post.address {
                    self.answer_started(session, decided);
                }
            }
            Heard::Update(update) => self.take_update(index, update),
            Heard::Refused(trouble) => {
                let post = self.posts.remove(index);
                self.refuse(&post, trouble);
                if let Address::Session(_, session) = post.address {
                    self.look_again(session);
                }
            }
            Heard::Lost if self.posts[index].has_started => {
                self.take_update(index, Update::Ended(Ending::Cut(None)));
            }
            Heard::Lost => self.hear_post(listen, Heard::Refused(Trouble::Died)),
            _ => {}
        }
    }

    /// Goes on in the new session, unless the person has gone elsewhere or opened something since.
    fn session_made(&mut self, index: usize, session: Session) {
        let (context, id) = (session.context, session.id);
        self.posts[index].address = Address::Session(context, id);
        let thread = Load::Ready(Thread::started(session));
        let mut chat = Chat::new(context, id, thread);
        chat.origin = self.next_turn();
        self.chats.push(chat);
        if let Some(message) = self.posts[index].message().cloned() {
            self.posts[index].known = self.note_sent(id, &message);
        }
        let is_there = matches!(self.view, View::Sessions(_)) && self.selected == context;
        if !is_there || self.has_modal() || self.shows_notices() {
            return self.touch(&[Topic::View]);
        }
        let (from, to) = (Address::New(context), Address::Session(context, id));
        self.drafts.go_along((from, None), (to, None));
        self.lead(Location::Session {
            context,
            session: id,
            agent: None,
        });
    }

    fn queued(&mut self, post: &Post, message: Queued) {
        let to = post.message().and_then(NewMessage::agent);
        if let Address::Session(_, session) = post.address
            && let Some(chat) = self.chat_mut(session)
            && let Some(thread) = chat.thread.shown_mut()
        {
            thread.wait(message, to);
        }
        self.drop_chats();
        if let Address::Session(_, session) = post.address {
            self.touch(&[Topic::Chat(session)]);
        }
    }

    fn answer_started(&mut self, session: SessionId, decided: bool) {
        if let Some(chat) = self.chat_mut(session) {
            chat.ending = None;
            if decided {
                chat.chosen.clear();
            }
            if let Some(thread) = chat.thread.shown_mut() {
                thread.goes_on();
            }
        }
        self.notices.clear(&NoticeKey::Broke(session));
        self.note_waiting(session);
    }

    fn take_update(&mut self, index: usize, update: Update) {
        let Address::Session(_, session) = self.posts[index].address else {
            return;
        };
        if let Update::Ended(ending) = update {
            self.posts.remove(index);
            self.end_answer(session, ending);
            self.look_again(session);
            return;
        }
        let is_taken = matches!(update, Update::Took { .. });
        if let Some(chat) = self.chat_mut(session)
            && let Some(thread) = chat.thread.shown_mut()
        {
            thread.take(update);
        }
        if is_taken {
            self.settle_doubts(session);
        }
    }

    fn end_answer(&mut self, session: SessionId, ending: Ending) {
        let Some(chat) = self.chat_mut(session) else {
            return;
        };
        if let Some(thread) = chat.thread.shown_mut() {
            thread.take(Update::Ended(ending.clone()));
        }
        chat.ending = Some(ending.clone());
        chat.keep_choices();
        self.note_waiting(session);
        match ending {
            Ending::Failed { message, .. } => self.note_broken(session, &message),
            Ending::Cut(_) => self.note_broken(session, &Standing::Stopped.to_string()),
            Ending::Done | Ending::Asks(_) => {}
        }
    }

    /// Gives a message back to where it was written, and says why. It isn't sent again by itself: it may have
    /// arrived, and only reading the session tells.
    fn refuse(&mut self, post: &Post, trouble: Trouble) {
        let text = match post.message() {
            Some(_) => trouble.of_message(),
            None => trouble.to_string(),
        };
        let was_not_made = matches!(trouble, Trouble::NotMade(_));
        let agent = post.message().and_then(NewMessage::agent);
        if let Some(message) = post.message().cloned() {
            let to = (post.address, agent);
            let why = (trouble, post.known);
            self.drafts.come_back(to, message, why, &mut self.turns);
        } else if let Address::Session(_, session) = post.address
            && let Some(chat) = self.chat_mut(session)
        {
            chat.trouble = Some(trouble);
        }
        match post.address {
            Address::New(_) => self.tell(text),
            Address::Session(_, session) if post.message().is_some() => {
                self.note_unsent(session, agent, &text);
            }
            Address::Session(_, session) => self.note_broken(session, &text),
        }
        if was_not_made {
            // The list tells whether it was made.
            self.touch(&[Topic::View]);
        }
    }

    /// Reads a session after something ended in it, which tells what the service kept. It can take the service a
    /// moment to notice that nobody listens, so a message that is nowhere is looked for a few times.
    fn look_again(&mut self, session: SessionId) {
        if let Some(chat) = self.chat_mut(session) {
            chat.looks = LOOKS;
        }
        self.drop_chats();
        self.touch(&[Topic::Chat(session)]);
    }
}
