//! A chat session as a person has it open: what is in it, what they chose, and what went wrong.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::thread::{Asker, Thread, Worker};
use mikoshi_domain::chat::{Decided, Pending};
use mikoshi_domain::error::Error;
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::{ContextId, InteractionId, SessionId, SubagentId};

use crate::agents::{self, AgentName};
use crate::command::{Choice, Refusal};
use crate::decisions::{Adds, Again, Choices, Chosen};
use crate::handed::shown;
use crate::kit::load::Load;
use crate::kit::turns::Turns;
use crate::numbers::{CallNumber, Numbers};
use crate::request::Trouble;

/// How often a session is read again to find what became of a message.
pub(crate) const LOOKS: u8 = 3;

/// How much of its first message a notice quotes, in characters.
const QUOTED: usize = 60;

/// What stands in place of whose a call is.
const UNTOLD: &str = "It can't be told which agent asks";

/// One session, held while it shows, while something is under way in it, while it waits for the person, and while a few
/// steps back or forward show it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub(crate) context: ContextId,
    pub(crate) id: SessionId,
    pub(crate) thread: Load<Thread, Error>,
    /// A number that no other thread has had, of this session or another.
    pub(crate) origin: u64,
    pub(crate) side: Option<(SubagentId, Load<(), Error>)>,
    /// The sub-agents whose turns are read to know whose the calls are that wait, or couldn't be.
    pub(crate) askers: BTreeMap<SubagentId, Load<(), Error>>,
    pub(crate) choices: Choices,
    /// Which call is which, of those that wait and those that a sub-agent will wait with.
    numbers: Numbers,
    pub(crate) trouble: Option<Trouble>,
    /// The decisions that go once the calls were read again, where they still are what the person sent.
    pub(crate) to_send: Option<ToSend>,
    /// While a read goes on that decisions were let go before, and for a while after it came: the turn of the wait that then
    /// begins. The next press goes by that read, or none would ever go where reading takes long.
    pub(crate) slow_read: Option<u64>,
    /// Whether the row that a person came by says that a call waits here, until that would be told.
    pub(crate) is_said_to_wait: bool,
    pub(crate) ending: Option<Ending>,
    pub(crate) looks: u8,
    /// The calls that its notice last told of, which a read may give in another order.
    pub(crate) told: BTreeSet<CallNumber>,
    /// The status of each sub-agent as that was last looked at.
    pub(crate) stood: Option<Vec<(SubagentId, String)>>,
}

/// Decisions that a person sent, which wait for the calls to be read again.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ToSend {
    /// All of them.
    pub decided: Vec<Decided>,
    /// Whose each call was as they pressed.
    pub makers: Makers,
    /// The turn of the wait after which they don't go any more.
    pub turn: u64,
}

/// Which agent each call that waits was made by: a sub-agent, `Some(None)` for the main agent, or `None` where that isn't
/// known.
pub(crate) type Makers = BTreeMap<InteractionId, Option<Option<SubagentId>>>;

/// How a session stands, as its status line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Standing {
    /// Nothing is under way here.
    Quiet,
    /// A message or decisions are on their way.
    Sending,
    /// An answer streams.
    Answering,
    /// It waits for the person's decisions.
    Waits,
    /// The last answer stopped before its end.
    Stopped,
    /// The last answer ended, and nothing was said in it.
    Silent,
}

impl fmt::Display for Standing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Quiet => "",
            Self::Sending => "Sending\u{2026}",
            Self::Answering => "Answering\u{2026}",
            Self::Waits => "The answer waits for your decisions.",
            Self::Stopped => "The answer stopped before it ended.",
            Self::Silent => "The model ended without an answer. Asking again may help.",
        })
    }
}

impl Chat {
    pub(crate) fn new(context: ContextId, id: SessionId, thread: Load<Thread, Error>) -> Self {
        Self {
            context,
            id,
            thread,
            origin: 0,
            side: None,
            askers: BTreeMap::new(),
            choices: Choices::default(),
            numbers: Numbers::default(),
            trouble: None,
            to_send: None,
            slow_read: None,
            is_said_to_wait: false,
            ending: None,
            looks: 0,
            told: BTreeSet::new(),
            stood: None,
        }
    }

    /// Which text its thread has: another each time something else than growth happened to it, also where one thread
    /// took another's place. While it stays, what a view has read of the thread still stands.
    pub fn edition(&self) -> Option<(u64, u64)> {
        Some((self.origin, self.thread.shown()?.edition()))
    }

    /// The context it is in.
    pub fn context(&self) -> ContextId {
        self.context
    }

    /// Its id.
    pub fn id(&self) -> SessionId {
        self.id
    }

    /// The context that an agent of it works over, from where what it cites and saved is found.
    pub fn works_over(&self, agent: Option<SubagentId>) -> ContextId {
        let worker = agent.and_then(|agent| self.thread.shown()?.worker(agent));
        worker.map_or(self.context, |it| it.subagent().target)
    }

    /// The status of each sub-agent.
    pub(crate) fn stand(&self) -> Option<Vec<(SubagentId, String)>> {
        let thread = self.thread.shown()?;
        let ids = thread.workers().iter().map(|it| it.subagent().id);
        let stand = ids.filter_map(|id| Some((id, agents::status(thread, id)?)));
        Some(stand.collect())
    }

    /// What is in it, as far as it has come. Where it couldn't be read again for a while, what was read before shows on beside
    /// [why](Load::error), and is old until a read comes through.
    pub fn thread(&self) -> &Load<Thread, Error> {
        &self.thread
    }

    /// How the reading of the sub-agent that shows is going. What it did is in the
    /// [thread](Self::thread).
    pub fn side(&self) -> Option<&Load<(), Error>> {
        self.side.as_ref().map(|(_, side)| side)
    }

    /// What became of the last decisions, where they weren't taken as they were chosen. That nobody knows is
    /// [`State::trouble_of_decisions`](crate::state::State::trouble_of_decisions)' to say.
    pub(crate) fn trouble(&self) -> Option<&Trouble> {
        self.trouble.as_ref()
    }

    /// How the last answer that streamed here ended.
    pub fn ending(&self) -> Option<&Ending> {
        self.ending.as_ref()
    }

    /// The calls that wait for a decision and show on one agent's side.
    pub fn asks(&self, agent: Option<SubagentId>) -> Vec<&Pending> {
        let Some(thread) = self.thread.shown() else {
            return Vec::new();
        };
        let asks = thread.asks();
        asks.filter(|it| side(thread, it) == agent).collect()
    }

    /// The calls that a sub-agent has paused with, while the answer goes on. They can be decided once that has ended.
    pub fn asks_later(&self, agent: Option<SubagentId>) -> Vec<&Pending> {
        let worker = agent.and_then(|agent| self.thread.shown()?.worker(agent));
        worker.map_or(Vec::new(), |worker| worker.waits_with().collect())
    }

    /// Every call that waits for a decision, whosever it is.
    pub(crate) fn waiting_calls(&self) -> Vec<&Pending> {
        let thread = self.thread.shown();
        thread.map_or(Vec::new(), |thread| thread.asks().collect())
    }

    /// The calls that wait and that always is ticked on, each with what the person was told that it adds.
    pub(crate) fn ticked(&self) -> impl Iterator<Item = (&Pending, &Adds)> {
        let waits = self.waiting_calls();
        let ticked = self.choices.ticked();
        ticked.filter(move |(ask, _)| waits.contains(ask))
    }

    /// Whose a call is, in words.
    pub(crate) fn whose(&self, ask: &Pending) -> String {
        let name = |agent| agents::name(self.thread.shown()?, agent);
        match self.asker(ask).map(|it| it.agent) {
            Some(Some(agent)) => name(agent).map_or("A sub-agent".to_owned(), |it| it.to_string()),
            Some(None) => "The main agent".to_owned(),
            None => UNTOLD.to_owned(),
        }
    }

    /// Whose each call that waits is, as it shows now.
    pub(crate) fn makers(&self) -> Makers {
        let waiting = self.waiting_calls().into_iter();
        waiting
            .map(|ask| (ask.id, self.asker(ask).map(|it| it.agent)))
            .collect()
    }

    /// [Whose](Thread::asker) a call is.
    pub(crate) fn asker(&self, ask: &Pending) -> Option<Asker> {
        self.thread.shown()?.asker(ask)
    }

    /// Something said of it, with which it is.
    pub(crate) fn said_of(&self, what: &str) -> String {
        format!("{}{}.", what.trim_end_matches('.'), self.place())
    }

    /// What was chosen on a call so far.
    pub fn chosen(&self, call: CallNumber) -> Chosen {
        let ask = self.numbered(call);
        ask.map(|ask| self.choices.of(ask)).unwrap_or_default()
    }

    /// Whether a decision that the person sent on a call may have arrived, though it waits as before.
    pub fn may_be_decided(&self, call: CallNumber) -> bool {
        let ask = self.numbered(call);
        ask.is_some_and(|ask| self.choices.may_be_decided(ask))
    }

    /// Which call it is of all that the state has seen. Each that shows has a number.
    pub fn number(&self, ask: &Pending) -> Option<CallNumber> {
        self.numbers.of(ask)
    }

    /// The call with this number, where it waits for a decision.
    pub fn numbered(&self, call: CallNumber) -> Option<&Pending> {
        let mut asks = self.thread.shown()?.asks();
        asks.find(|it| self.number(it) == Some(call))
    }

    /// Gives a number to each call that is new. What was sent and may come back as it was keeps its own.
    ///
    /// A thread that couldn't be read again still shows, as old, and its calls with it. There is none here
    /// where it was never read, is refused or is gone, and then its calls are.
    pub(crate) fn number_calls(&mut self, turns: &mut Turns) {
        let thread = self.thread.shown();
        let calls = thread.into_iter().flat_map(|thread| {
            let later = thread.workers().iter().flat_map(Worker::waits_with);
            thread.asks().chain(later)
        });
        let calls: Vec<&Pending> = calls.collect();
        let is_kept = |ask: &Pending| self.choices.asks().any(|own| own == ask);
        self.numbers.follow(&calls, is_kept, turns);
    }

    /// The call with this id, where it waits for a decision.
    pub fn waits_with(&self, call: InteractionId) -> Option<&Pending> {
        let mut asks = self.thread.shown()?.asks();
        asks.find(|it| it.id == call)
    }

    /// Whether a person can choose on it. A decision names a call to the service by the [name that the model gave
    /// it](mikoshi_domain::chat::Decided), which can be on two that wait, whoever's they are. Then only the first takes a
    /// choice, and [nothing is sent](Self::decisions) while both wait: the service would take a single decision for both.
    pub fn takes_choices(&self, ask: &Pending) -> bool {
        let mut asks = self.thread.shown().into_iter().flat_map(Thread::asks);
        let named = asks.find(|it| it.id == ask.id || it.call.id == ask.call.id);
        named.is_some_and(|it| std::ptr::eq(it, ask))
    }

    /// Whether a person can choose on every call that waits.
    pub fn takes_all_choices(&self) -> bool {
        let mut asks = self.thread.shown().into_iter().flat_map(Thread::asks);
        asks.all(|it| self.takes_choices(it))
    }

    /// One that [takes a choice](Self::takes_choices), where it is this agent's: one of its [`asks`](Self::asks), without a look at whose the others are.
    pub(crate) fn ask_of(&self, agent: Option<SubagentId>, call: CallNumber) -> Option<&Pending> {
        let thread = self.thread.shown()?;
        let ask = self.numbered(call).filter(|it| self.takes_choices(it));
        ask.filter(|it| side(thread, it) == agent)
    }

    /// Whether deciding this one sends them all: it is the last that is still open, or the one whose press sent them.
    pub fn sends_all(&self, ask: &Pending) -> bool {
        let is_open = self.choices.of(ask).approves.is_none();
        (is_open || self.choices.sent_all(ask)) && self.decisions_with(Some((ask, false))).is_ok()
    }

    /// How many calls wait, whoever's they are.
    pub fn count_waiting(&self) -> usize {
        self.thread.shown().map_or(0, |it| it.asks().count())
    }

    /// Whether decisions wait to go until the calls were read once more.
    pub fn is_checking(&self) -> bool {
        self.to_send.is_some()
    }

    /// Drops decisions that wait to go, as the person changes one of them: the one whose press sent them is asked again.
    pub(crate) fn take_back(&mut self) {
        if self.to_send.take().is_some() {
            self.ask_again(Some(Again::Changed));
        }
    }

    /// Asks the person again on one of the calls that wait, whose press then sends them all. `why` is said beside it, or else what
    /// is known of it.
    pub(crate) fn ask_again(&mut self, why: Option<Again>) {
        let asks = self.thread.shown().into_iter().flat_map(Thread::asks);
        let waits: Vec<&Pending> = asks.collect();
        self.choices.ask_again(why, |ask| waits.contains(&ask));
    }

    pub(crate) fn choose(&mut self, ask: &Pending, choice: Choice, adds: Option<Adds>) {
        let own = self.waits_with(ask.id).filter(|it| *it == ask);
        if own.is_some_and(|it| self.takes_choices(it)) {
            self.choices.choose(ask, choice, adds);
        }
    }

    pub(crate) fn open_note(&mut self, call: CallNumber) {
        if let Some(ask) = self.numbered(call).cloned() {
            self.choices.open_note(&ask);
        }
    }

    pub(crate) fn note(&mut self, call: CallNumber, note: String) {
        if let Some(ask) = self.numbered(call).cloned() {
            self.choices.note(&ask, note);
        }
    }

    /// Its thread, or why nothing can be sent to it: it is being read, or it couldn't be.
    pub(crate) fn read(&self) -> Result<&Thread, Refusal> {
        let why = match self.thread.error() {
            Some(_) => Refusal::SessionUnread,
            None => Refusal::SessionNotRead,
        };
        self.thread.shown().ok_or(why)
    }

    /// The decisions on every call that waits, or how many are still to be made. One that [takes no
    /// choice](Self::takes_choices) has none, also where a person chose on it before the other of its name came.
    pub fn decisions(&self) -> Result<Vec<Decided>, Refusal> {
        self.decisions_with(None)
    }

    /// The same as they are once the person has chosen this too: whether one of the calls may run.
    pub(crate) fn decisions_with(
        &self,
        too: Option<(&Pending, bool)>,
    ) -> Result<Vec<Decided>, Refusal> {
        let thread = self.read()?;
        if let Some(unreadable) = thread.unreadable_asks().next() {
            return Err(Refusal::Unfinished(unreadable.to_string()));
        }
        let total = thread.asks().count();
        let asks = thread.asks().filter(|it| self.takes_choices(it));
        let decided = self.choices.decided(asks, too);
        match (decided.len(), total) {
            (_, 0) => Err(Refusal::NotThere),
            (chosen, total) if chosen < total => {
                Err(Refusal::Unfinished(format!("{chosen} of {total} chosen")))
            }
            _ => Ok(decided),
        }
    }

    /// An agent, other than `agent`, with a call that nothing was chosen on yet.
    pub(crate) fn undecided_beside(&self, agent: Option<SubagentId>) -> Option<Option<SubagentId>> {
        let thread = self.thread.shown()?;
        let open = thread
            .asks()
            .filter(|it| self.choices.of(it).approves.is_none() || !self.takes_choices(it));
        let mut agents = open.map(|it| side(thread, it));
        agents.find(|it| *it != agent)
    }

    /// What its notice says while it waits for decisions, and whose side it leads to.
    pub(crate) fn waiting(&self) -> Option<(String, Option<SubagentId>)> {
        let thread = self.thread.shown()?;
        let mut calls: Vec<(String, usize)> = Vec::new();
        let (mut total, mut first) = (0, None);
        for ask in thread.asks() {
            let asker = thread.asker(ask);
            let agent = asker.and_then(|it| it.agent);
            first = match first {
                None => Some(agent),
                Some(first) => Some(first.filter(|_| agent.is_some())),
            };
            let who = match asker.map(|it| it.agent) {
                Some(None) => "main agent".to_owned(),
                Some(Some(agent)) => {
                    let name = agents::name(thread, agent);
                    name.map_or("a sub-agent".to_owned(), |it| it.within())
                }
                None => "which agent isn't known".to_owned(),
            };
            let call = format!("{} ({who})", marked_strictly(&ask.call.name));
            match calls.iter_mut().find(|(known, _)| *known == call) {
                Some((_, count)) => *count += 1,
                None => calls.push((call, 1)),
            }
            total += 1;
        }
        let said = match &calls[..] {
            [] => return None,
            [(call, 1)] => format!("{call} waits for a decision"),
            calls => {
                let calls = calls.iter().map(|(call, count)| match count {
                    1 => call.clone(),
                    _ => call.replacen(" (", &format!(" \u{d7}{count} ("), 1),
                });
                let calls: Vec<String> = calls.collect();
                format!("{total} calls wait for decisions: {}", calls.join(", "))
            }
        };
        Some((format!("{said}{}", self.place()), first.flatten()))
    }

    /// What its sub-agents are called, of those that were read.
    pub(crate) fn names(&self) -> Vec<(SubagentId, AgentName)> {
        self.thread.shown().map(agents::names).unwrap_or_default()
    }

    /// How a sentence about it ends, such as `, in “Who was there?”`.
    pub(crate) fn place(&self) -> String {
        let opening = self.thread.shown().and_then(Thread::opening);
        let opening = opening.map(str::trim).filter(|text| !text.is_empty());
        opening.map_or(", in a chat session".to_owned(), |text| {
            let line = shown(&text.split_whitespace().collect::<Vec<_>>().join(" "));
            let mut quoted: String = line.chars().take(QUOTED).collect();
            if quoted.len() < line.len() {
                quoted.push('\u{2026}');
            }
            format!(", in \u{201c}{quoted}\u{201d}")
        })
    }
}

/// The sub-agent on whose side a call shows, or `None` for the main agent's, where one shows too whose agent isn't known, so
/// that it can be decided at all.
fn side(thread: &Thread, ask: &Pending) -> Option<SubagentId> {
    thread.asker(ask)?.agent
}
