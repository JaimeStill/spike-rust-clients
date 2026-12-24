//! A chat session as a person has it open: what is in it, what they chose, and what went wrong.

use std::fmt;

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::thread::{Thread, Worker};
use mikoshi_domain::chat::turn::CallId;
use mikoshi_domain::chat::{Decided, Decision, Pending};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, InteractionId, ItemId, SessionId, SubagentId};

use crate::command::{Choice, Refusal};
use crate::kit::load::Load;
use crate::request::Trouble;

/// How often a session is read again to find what became of a message.
pub(crate) const LOOKS: u8 = 3;

/// How much of its first message a notice quotes, in characters.
const QUOTED: usize = 60;

/// One session, held while it shows, while something is under way in it, while it waits for the person, and while a few
/// steps back or forward show it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub(crate) context: ContextId,
    pub(crate) id: SessionId,
    pub(crate) thread: Load<Thread, Error>,
    /// A number that no other thread has had, of this session or another.
    pub(crate) origin: u64,
    pub(crate) stale: Option<Error>,
    pub(crate) side: Option<(SubagentId, Load<(), Error>)>,
    pub(crate) chosen: Vec<(InteractionId, Chosen)>,
    pub(crate) trouble: Option<Trouble>,
    pub(crate) ending: Option<Ending>,
    pub(crate) looks: u8,
    pub(crate) saved: Vec<SavedAnswer>,
    /// What the answers of its turns are to be saved under, as far as that is written.
    pub(crate) names: Vec<(u32, String)>,
    /// What its notice last said.
    pub(crate) told: Option<String>,
}

/// What the answer of a turn was saved as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedAnswer {
    /// The turn.
    pub seq: u32,
    /// The analysis.
    pub item: ItemId,
    /// Its name.
    pub name: String,
}

/// What a person chose on a call so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// Whether it may run, once that is chosen.
    pub approves: Option<bool>,
    /// Whether an approval is for always. It is kept while a denial is chosen.
    pub always: bool,
    /// What a denial tells the agent. It is kept while an approval is chosen.
    pub note: String,
}

impl Chosen {
    fn decision(&self) -> Option<Decision> {
        self.approves.map(|approves| match approves {
            true => Decision::Approve {
                always: self.always,
            },
            false => Decision::Deny {
                note: self.note.clone(),
            },
        })
    }
}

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
}

impl fmt::Display for Standing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Quiet => "",
            Self::Sending => "Sending\u{2026}",
            Self::Answering => "Answering\u{2026}",
            Self::Waits => "The answer waits for your decisions.",
            Self::Stopped => "The answer stopped before it ended.",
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
            stale: None,
            side: None,
            chosen: Vec::new(),
            trouble: None,
            ending: None,
            looks: 0,
            saved: Vec::new(),
            names: Vec::new(),
            told: None,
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

    /// What is in it, as far as it has come.
    pub fn thread(&self) -> &Load<Thread, Error> {
        &self.thread
    }

    /// Why it couldn't be read again, while what was read before shows.
    pub fn stale(&self) -> Option<&Error> {
        self.stale.as_ref()
    }

    /// How the reading of the sub-agent that shows is going. What it did is in the
    /// [thread](Self::thread).
    pub fn side(&self) -> Option<&Load<(), Error>> {
        self.side.as_ref().map(|(_, side)| side)
    }

    /// Why the last decisions weren't sent, or may not have been. A message's is the draft's it came back to, which
    /// [`State::returned`](crate::state::State::returned) says.
    pub fn trouble(&self) -> Option<&Trouble> {
        self.trouble.as_ref()
    }

    /// How the last answer that streamed here ended.
    pub fn ending(&self) -> Option<&Ending> {
        self.ending.as_ref()
    }

    /// What the answer of a turn was saved as, when that was done here and that is still there.
    pub fn saved_as(&self, seq: u32) -> Option<&SavedAnswer> {
        self.saved.iter().find(|it| it.seq == seq)
    }

    /// What the answer of a turn is to be saved under, as it is written so far.
    pub fn answer_name(&self, seq: u32) -> &str {
        let name = self.names.iter().find(|(of, _)| *of == seq);
        name.map_or("", |(_, name)| name)
    }

    /// The calls of one agent that wait for a decision.
    pub fn asks(&self, agent: Option<SubagentId>) -> Vec<&Pending> {
        let Some(thread) = self.thread.shown() else {
            return Vec::new();
        };
        let asks = thread.asks();
        asks.filter(|it| asker(thread, &it.call.id) == agent)
            .collect()
    }

    /// What was chosen on a call so far.
    pub fn chosen(&self, call: InteractionId) -> Chosen {
        let found = self.chosen.iter().find(|(id, _)| *id == call);
        found.map(|(_, chosen)| chosen.clone()).unwrap_or_default()
    }

    pub(crate) fn waits_with(&self, call: InteractionId) -> Option<&Pending> {
        let mut asks = self.thread.shown()?.asks();
        asks.find(|it| it.id == call)
    }

    pub(crate) fn choose(&mut self, call: InteractionId, choice: Choice) {
        self.change_choice(call, |chosen| match choice {
            Choice::Approve => chosen.approves = Some(true),
            Choice::Deny => chosen.approves = Some(false),
            Choice::Always(always) => chosen.always = always,
        });
    }

    pub(crate) fn note(&mut self, call: InteractionId, note: String) {
        self.change_choice(call, |chosen| chosen.note = note);
    }

    fn change_choice(&mut self, call: InteractionId, change: impl FnOnce(&mut Chosen)) {
        let mut chosen = self.chosen(call);
        change(&mut chosen);
        self.chosen.retain(|(id, _)| *id != call);
        self.chosen.push((call, chosen));
    }

    /// Forgets what was chosen on calls that don't wait any more, such as after someone else has decided.
    pub(crate) fn keep_choices(&mut self) {
        let Some(thread) = self.thread.shown() else {
            return;
        };
        self.chosen
            .retain(|(call, _)| thread.asks().any(|it| it.id == *call));
    }

    /// The decisions on every call that waits, or how many are still to be made.
    pub fn decisions(&self) -> Result<Vec<Decided>, Refusal> {
        let thread = self.thread.shown().ok_or(Refusal::NotRead)?;
        if let Some(unreadable) = thread.unreadable_asks().next() {
            return Err(Refusal::Unfinished(unreadable.to_string()));
        }
        let mut decided = Vec::new();
        let mut total = 0;
        for ask in thread.asks() {
            total += 1;
            decided.extend(self.chosen(ask.id).decision().map(|decision| Decided {
                call: ask.call.id.clone(),
                decision,
            }));
        }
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
            .filter(|it| self.chosen(it.id).approves.is_none());
        let mut agents = open.map(|it| asker(thread, &it.call.id));
        agents.find(|it| *it != agent)
    }

    /// What its notice says while it waits for decisions, and whose side it leads to.
    pub(crate) fn waiting(&self) -> Option<(String, Option<SubagentId>)> {
        let thread = self.thread.shown()?;
        let mut calls: Vec<(String, usize)> = Vec::new();
        let (mut total, mut first) = (0, None);
        for ask in thread.asks() {
            let agent = asker(thread, &ask.call.id);
            first = match first {
                None => Some(agent),
                Some(first) => Some(first.filter(|_| agent.is_some())),
            };
            let who = match (agent, ask.call.id.starter()) {
                (None, None) => "main agent".to_owned(),
                (agent, _) => {
                    let worker = agent.and_then(|agent| thread.worker(agent));
                    let name = worker.and_then(|it| it.subagent().name.clone());
                    name.unwrap_or_else(|| "a sub-agent".to_owned())
                }
            };
            let call = format!("{} ({who})", ask.call.name);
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

    /// What its sub-agents are called, of those that were read and have a name.
    pub(crate) fn names(&self) -> Vec<(SubagentId, String)> {
        let thread = self.thread.shown().into_iter();
        let workers = thread.flat_map(Thread::workers).map(Worker::subagent);
        let names = workers.filter_map(|it| it.name.clone().map(|name| (it.id, name)));
        names.collect()
    }

    /// How a sentence about it ends, such as `, in “Who was there?”`.
    pub(crate) fn place(&self) -> String {
        let opening = self.thread.shown().and_then(Thread::opening);
        let opening = opening.map(str::trim).filter(|text| !text.is_empty());
        opening.map_or(", in a chat session".to_owned(), |text| {
            let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut quoted: String = line.chars().take(QUOTED).collect();
            if quoted.len() < line.len() {
                quoted.push('\u{2026}');
            }
            format!(", in \u{201c}{quoted}\u{201d}")
        })
    }
}

/// The sub-agent whose call this is, or `None` for one of the main agent's, and for one whose sub-agent can't be
/// read, which shows with the main agent's so that it can be decided at all.
fn asker(thread: &Thread, call: &CallId) -> Option<SubagentId> {
    let worker = thread.started_by(&call.starter()?)?;
    Some(worker.subagent().id)
}
