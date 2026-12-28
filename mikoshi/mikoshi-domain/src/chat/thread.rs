//! A session as a person reads it, while answers stream into it.
//!
//! A [`Thread`] holds what the service keeps and what still arrives, apart. The service keeps whole turns alone,
//! so when an answer is cut off, the turn under way is lost to it, and the messages that turn took go back to
//! the queue. The thread does the same, and goes on showing the words that came until the next answer starts.
//!
//! # Reading only what is new
//!
//! Text that streams only ever grows at its end. A view that keeps how many bytes of a part it has read takes
//! the rest from there, for as long as [`Thread::edition`] stays the same. When that changes, something other
//! than growth happened, and the view reads the thread again.

use serde::Deserialize;

use super::answer::{Ending, Update};
use super::turn::{Author, Outcome, Part, SubagentStatus, Turn};
use super::{NewMessage, Pending, Queued, Session, Subagent, SubagentTranscript, Transcript};
use crate::entry::{Entry, Unreadable};
use crate::id::{ContextId, ItemId, MessageId, SubagentId};
use crate::items::Citation;

/// A session's turns, what arrives, and what waits.
#[derive(Debug, Clone, PartialEq)]
pub struct Thread {
    session: Session,
    main: Lane,
    workers: Vec<Worker>,
    unreadable: Vec<Unreadable<SubagentId>>,
    queued: Vec<Entry<Waiting, MessageId>>,
    pending: Vec<Entry<Pending, String>>,
    returned: Vec<Returned>,
    taken: Vec<MessageId>,
    redirected: Option<SubagentId>,
    edition: u64,
}

/// What one agent said and did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lane {
    turns: Vec<Entry<Turn, u32>>,
    arriving: Vec<Part>,
    taken: Vec<Taken>,
    asked: Vec<(usize, MessageId)>,
    reports: Vec<Part>,
    is_cut: bool,
    /// The last turn before what was cut off.
    cut_after: u32,
    /// Whether what was cut off stood over a call that waits as a newer turn came. It stays from then, also once none waits.
    is_held: bool,
    is_whole: bool,
}

/// A message that the turn under way took.
#[derive(Debug, Clone, PartialEq)]
struct Taken {
    waiting: Waiting,
    /// How many parts of the turn came before it.
    place: usize,
}

/// A sub-agent, with what it said and did.
#[derive(Debug, Clone, PartialEq)]
pub struct Worker {
    subagent: Subagent,
    lane: Lane,
    asks: Vec<Entry<Pending, String>>,
    /// Whether the answer that ran it was cut off here while it worked. The service goes on saying that it runs until the
    /// next answer, and it never goes on.
    is_cut: bool,
    /// Whether the calls that it paused with were decided as the answer under way started, and it hasn't gone on yet.
    is_decided: bool,
}

/// A message in the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The message.
    pub message: Queued,
    /// The agent it was sent to, `Some(None)` for the main one. The service doesn't say, so it is known only where it
    /// was sent from or was taken.
    pub to: Option<Option<SubagentId>>,
}

/// A message that a cut-off answer had taken, and that nothing read since has shown.
#[derive(Debug, Clone, PartialEq)]
struct Returned {
    waiting: Waiting,
    /// The agent that had taken it.
    by: Option<SubagentId>,
    /// The last turn of that agent's before it. The service may have kept the next one after all, whatever number the
    /// turns have come to here since.
    after: u32,
}

/// The agent whose call one that waits is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asker {
    /// The sub-agent, or `None` for the main agent.
    pub agent: Option<SubagentId>,
    /// The context it works over.
    pub context: ContextId,
}

/// How often one agent was told the same words, as far as a [`Thread`] has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told {
    /// How often for sure: in its turns, or waiting for it. In a session with no sub-agent, all that waits is for the
    /// main one.
    pub sure: usize,
    /// How often they wait with nobody knowing for whom.
    pub unclear: usize,
    /// Whether it wasn't told more often: not known where its turns haven't all been read.
    pub is_all: bool,
}

impl Lane {
    /// The turns the service keeps, the oldest first.
    pub fn turns(&self) -> &[Entry<Turn, u32>] {
        &self.turns
    }

    /// The turn under way, as far as it has come. It becomes the last of the [turns](Self::turns) once the
    /// service keeps it.
    pub fn arriving(&self) -> &[Part] {
        &self.arriving
    }

    /// The number that the turn under way gets.
    pub fn next_seq(&self) -> u32 {
        self.last().saturating_add(1)
    }

    /// Whether what [arrived](Self::arriving) was cut off there, and the service doesn't keep it.
    pub fn is_cut(&self) -> bool {
        self.is_cut
    }

    /// The messages that a [cut-off](Self::is_cut) turn had taken, which wait again, each with how many of the parts that
    /// [arrived](Self::arriving) came before it.
    pub fn asked(&self) -> &[(usize, MessageId)] {
        &self.asked
    }

    /// Whether the turns are all there are. Those of a sub-agent have to be read, unless the thread saw it
    /// start.
    pub fn is_whole(&self) -> bool {
        self.is_whole
    }

    /// Everything its turns cite, each handle once.
    pub fn citations(&self) -> Vec<&Citation> {
        let mut cited: Vec<&Citation> = Vec::new();
        let turns = self.turns.iter().flatten();
        for citation in turns.flat_map(|turn| &turn.citations).flatten() {
            if cited.iter().all(|it| it.handle != citation.handle) {
                cited.push(citation);
            }
        }
        cited
    }

    fn parts(&self) -> impl Iterator<Item = &Part> {
        let kept = self.turns.iter().flatten().flat_map(|turn| &turn.parts);
        kept.flatten().chain(&self.arriving)
    }

    /// Whether it made a call by this name that has no output yet. What was cut off says nothing of that, since the service
    /// keeps none of it.
    fn waits_with(&self, call: &str) -> bool {
        let kept = self.turns.iter().flatten().flat_map(|turn| &turn.parts);
        let arriving = self.arriving.iter().filter(|_| !self.is_cut);
        let mut of_it = kept
            .flatten()
            .chain(arriving)
            .filter_map(|part| match part {
                Part::Called(own) if own.id.as_str() == call => Some(true),
                Part::Returned { call: own, .. } if own.as_str() == call => Some(false),
                _ => None,
            });
        of_it.next_back() == Some(true)
    }

    /// Whether every part of it was read.
    fn is_legible(&self) -> bool {
        let mut turns = self.turns.iter();
        let is_read = turns.all(|turn| {
            let parts = turn.as_ref().map(|turn| turn.parts.iter());
            parts.is_ok_and(|mut parts| parts.all(Result::is_ok))
        });
        self.is_whole && is_read
    }

    fn whole(turns: Vec<Entry<Turn, u32>>) -> Self {
        Self {
            turns,
            is_whole: true,
            ..Self::default()
        }
    }

    /// What the agent said in the last turn that the service keeps, which is what a sub-agent that finished answered.
    fn answer(&self) -> Option<String> {
        let parts = &self.turns.last()?.as_ref().ok()?.parts;
        let said = parts.iter().flatten().filter_map(|part| match part {
            Part::Said {
                by: Author::Agent,
                text,
                ..
            } => Some(text.as_str()),
            _ => None,
        });
        let said: String = said.collect();
        (!said.trim().is_empty()).then_some(said)
    }

    fn last(&self) -> u32 {
        let counted = u32::try_from(self.turns.len()).unwrap_or(u32::MAX);
        match self.turns.last() {
            Some(Ok(turn)) => turn.seq,
            Some(Err(unreadable)) => unreadable.id.unwrap_or(counted),
            None => 0,
        }
    }

    /// Readies it for something new. Words that were cut off go.
    fn goes_on(&mut self) -> &mut Vec<Part> {
        self.is_held = false;
        if std::mem::take(&mut self.is_cut) {
            self.arriving.clear();
            self.asked.clear();
        }
        &mut self.arriving
    }

    fn commit(&mut self, citations: Vec<Entry<Citation, String>>) {
        self.goes_on();
        let parts = std::mem::replace(&mut self.arriving, std::mem::take(&mut self.reports));
        self.turns.push(Ok(Turn {
            seq: self.next_seq(),
            parts: parts.into_iter().map(Ok).collect(),
            created: None,
            citations,
        }));
        self.taken.clear();
    }

    /// Ends what was under way, and gives back the messages it took.
    fn end(&mut self) -> Vec<Waiting> {
        self.reports.clear();
        let taken = std::mem::take(&mut self.taken);
        let stays = |part: &Part| {
            let is_message = matches!(
                part,
                Part::Said {
                    by: Author::Person,
                    ..
                }
            );
            !is_message && !matches!(part, Part::Reported(_))
        };
        // Where another answer ends with nothing said, the words that were cut off before it go on being shown.
        if !self.is_cut {
            let before = |place| self.arriving.iter().take(place).filter(|it| stays(it));
            let asked = taken.iter();
            let asked = asked.map(|it| (before(it.place).count(), it.waiting.message.id));
            self.asked = asked.collect();
        }
        self.arriving.retain(stays);
        if !self.is_cut {
            self.cut_after = self.last();
        }
        self.is_cut = !self.arriving.is_empty();
        if !self.is_cut {
            self.asked.clear();
        }
        taken.into_iter().map(|it| it.waiting).collect()
    }

    /// Takes the turns as they were read again. Words that were cut off go once a turn was kept that this didn't know of. While a
    /// call `waits` beneath them they go only if that turn [has them](Self::is_kept), or else stay until something new
    /// is said here: they must not leave from over it. Says whether anything but growth happened.
    fn renew(&mut self, turns: Vec<Entry<Turn, u32>>, waits: bool) -> bool {
        let had_words = self.is_cut;
        let parts = |turns: &[Entry<Turn, u32>]| {
            let turns = turns.iter().map(|turn| {
                let turn = turn.as_ref();
                turn.map(|it| (it.seq, it.parts.clone(), it.citations.clone()))
                    .map_err(Clone::clone)
            });
            turns.collect::<Vec<_>>()
        };
        let is_same = parts(&self.turns) == parts(&turns);
        self.turns = turns;
        self.is_whole = true;
        if self.is_cut && self.last() > self.cut_after {
            self.is_held |= waits;
            if !self.is_held || self.is_kept() {
                self.goes_on();
            }
        }
        !is_same || had_words != self.is_cut
    }

    /// Whether the turn that came next after what was cut off is the one that it was of: all that was said and called until the cut is
    /// in it.
    fn is_kept(&self) -> bool {
        let mut turns = self.turns.iter().flatten();
        let Some(turn) = turns.find(|it| it.seq == self.cut_after.saturating_add(1)) else {
            return false;
        };
        let said = |part: &Part| match part {
            Part::Said {
                by: Author::Agent,
                text,
                ..
            } => Some(text.clone()),
            _ => None,
        };
        let words: String = self.arriving.iter().filter_map(said).collect();
        let kept: String = turn.parts.iter().flatten().filter_map(said).collect();
        let mut calls = self.arriving.iter().filter_map(|part| match part {
            Part::Called(call) => Some(&call.id),
            _ => None,
        });
        let has = |id: &super::turn::CallId| {
            let mut parts = turn.parts.iter().flatten();
            parts.any(|part| matches!(part, Part::Called(call) if call.id == *id))
        };
        kept.starts_with(&words) && calls.all(has)
    }

    /// Whether a turn after `seq` holds a person's message that says `text`.
    fn says_after(&self, seq: u32, text: &str) -> bool {
        let turns = self.turns.iter().flatten().filter(|turn| turn.seq > seq);
        let mut parts = turns.flat_map(|turn| &turn.parts).flatten();
        parts.any(|part| is_message(part, text))
    }
}

fn is_message(part: &Part, text: &str) -> bool {
    matches!(part, Part::Said { by: Author::Person, text: said, .. } if said == text)
}

/// The sub-agent that a person's message was sent to, where another agent took it.
fn to_another(part: &Part) -> Option<SubagentId> {
    match part {
        Part::Said { to, .. } => *to,
        _ => None,
    }
}

impl Worker {
    /// Mends what a read says of one that was cut off here: that it runs, until the service has noticed. Once a read has said
    /// anything else it has, and its word holds from then, since another client's answer may take the sub-agent on.
    fn mend(&mut self) {
        self.is_cut &= self.subagent.status == SubagentStatus::Running;
        if self.is_cut {
            self.subagent.status = SubagentStatus::Stopped;
        }
    }

    /// The sub-agent.
    pub fn subagent(&self) -> &Subagent {
        &self.subagent
    }

    /// What it said and did.
    pub fn lane(&self) -> &Lane {
        &self.lane
    }

    /// The calls it waits with while the answer goes on. They can be decided once that has ended, and are then
    /// among the thread's [`asks`](Thread::asks).
    pub fn waits_with(&self) -> impl Iterator<Item = &Pending> {
        self.asks.iter().flatten()
    }
}

/// What it holds.
impl Thread {
    /// A session that was just made, with nothing in it.
    pub fn started(session: Session) -> Self {
        Self {
            session,
            main: Lane::whole(Vec::new()),
            workers: Vec::new(),
            unreadable: Vec::new(),
            queued: Vec::new(),
            pending: Vec::new(),
            returned: Vec::new(),
            taken: Vec::new(),
            redirected: None,
            edition: 0,
        }
    }

    /// A session as it was read.
    pub fn new(read: Transcript) -> Self {
        let mut thread = Self::started(read.session.clone());
        thread.renew(read);
        thread.edition = 0;
        thread
    }

    /// The session.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The main agent's side of it, or a sub-agent's.
    pub fn lane(&self, agent: Option<SubagentId>) -> Option<&Lane> {
        match agent {
            None => Some(&self.main),
            Some(agent) => self.worker(agent).map(Worker::lane),
        }
    }

    /// Its sub-agents, in the order they were started.
    pub fn workers(&self) -> &[Worker] {
        &self.workers
    }

    /// One of its sub-agents.
    pub fn worker(&self, agent: SubagentId) -> Option<&Worker> {
        self.workers.iter().find(|it| it.subagent.id == agent)
    }

    /// The sub-agents that couldn't be read.
    pub fn unreadable(&self) -> &[Unreadable<SubagentId>] {
        &self.unreadable
    }

    /// The messages that wait, in the order they will be taken.
    pub fn queued(&self) -> &[Entry<Waiting, MessageId>] {
        &self.queued
    }

    /// The calls that wait for a person's decision, the main agent's first. They are decided all at once.
    pub fn asks(&self) -> impl Iterator<Item = &Pending> {
        let pending = self.pending.iter().flatten();
        pending.filter(|it| it.decided.is_none())
    }

    /// Whether a sub-agent that has paused goes on by itself: its calls are decided, and it waits for others to end first.
    pub fn is_queued(&self, agent: SubagentId) -> bool {
        let Some(worker) = self.worker(agent) else {
            return false;
        };
        let is_its = |ask: &Pending| match self.asker(ask) {
            Some(asker) => asker.agent == Some(agent),
            // Its turns aren't read yet, and the call's name can be of no other.
            None => {
                let mut named = self.named_by(ask).map(|(it, _)| it.subagent.id);
                named.next() == Some(agent)
                    && named.next().is_none()
                    && !self.main.waits_with(ask.call.id.as_str())
            }
        };
        let mut decided = self.pending.iter().flatten();
        worker.subagent.status == SubagentStatus::Paused
            && (worker.is_decided || decided.any(|it| it.decided.is_some() && is_its(it)))
    }

    /// Whose a call is: of the agent in whose own turns it stands and waits. `None` where that isn't known.
    ///
    /// The service names a sub-agent's call by the call that started it, a `/`, and the sub-agent's own name for it. The
    /// models make up the names of their calls, so the main agent's can look like that too, and its name alone tells nothing.
    /// The main agent's turns are always read together with the calls that wait. So one that waits in them and shares its
    /// name with no other is its own. Any other is a sub-agent's, once that one's turns were [read](Self::fill) and hold it.
    pub fn asker(&self, ask: &Pending) -> Option<Asker> {
        let name = ask.call.id.as_str();
        let is_it = |it: &&Entry<Pending, String>| match it {
            Ok(it) => it.call.id == ask.call.id,
            Err(unreadable) => unreadable.id.as_deref().is_none_or(|id| id == name),
        };
        if self.pending.iter().filter(is_it).count() > 1 {
            return None;
        }
        if self.main.waits_with(name) {
            return Some(Asker {
                agent: None,
                context: self.session.context,
            });
        }
        if !self.main.is_legible() || !self.unreadable.is_empty() {
            return None;
        }
        let mut own = None;
        for (worker, name) in self.named_by(ask) {
            if worker.lane.waits_with(name) {
                let asker = Asker {
                    agent: Some(worker.subagent.id),
                    context: worker.subagent.target,
                };
                if own.replace(asker).is_some() {
                    return None;
                }
            } else if !worker.lane.is_legible() {
                return None;
            }
        }
        own
    }

    /// The sub-agents whose turns have to be read to know whose the calls are that wait, each once.
    pub fn askers_to_read(&self) -> Vec<SubagentId> {
        let unknown = self.asks().filter(|ask| self.asker(ask).is_none());
        let mut agents: Vec<SubagentId> = unknown
            .flat_map(|ask| self.named_by(ask))
            .map(|(worker, _)| worker.subagent.id)
            .collect();
        agents.sort_unstable();
        agents.dedup();
        agents
    }

    /// The sub-agents that a call's name would be of, each with its own name for it.
    fn named_by<'a>(&'a self, ask: &'a Pending) -> impl Iterator<Item = (&'a Worker, &'a str)> {
        self.workers.iter().filter_map(|worker| {
            let own = ask.call.id.as_str();
            let own = own.strip_prefix(worker.subagent.call.as_str())?;
            Some((worker, own.strip_prefix('/')?))
        })
    }

    /// The calls that wait and can't be read. While there is one, the others can't be decided either.
    pub fn unreadable_asks(&self) -> impl Iterator<Item = &Unreadable<String>> {
        self.pending.iter().filter_map(|it| it.as_ref().err())
    }

    /// Another number each time something other than growth happened to its text.
    pub fn edition(&self) -> u64 {
        self.edition
    }

    /// The first thing a person said in it, which is what tells sessions apart.
    pub fn opening(&self) -> Option<&str> {
        let turns = self
            .main
            .turns
            .iter()
            .flatten()
            .flat_map(|turn| &turn.parts);
        let said = turns.flatten().chain(&self.main.arriving);
        let mut said = said.filter_map(|part| match part {
            Part::Said {
                by: Author::Person,
                text,
                ..
            } => Some(text.as_str()),
            _ => None,
        });
        let queued = || self.queued.iter().flatten().next();
        said.next()
            .or_else(|| queued().map(|it| it.message.text.as_str()))
    }

    /// How often the agent that `message` is for was told its words. A send that got no answer arrived when that has
    /// grown. What an agent that had ended was sent, and the main one took in its place, counts for the first.
    pub fn told(&self, message: &NewMessage) -> Told {
        let agent = message.agent();
        let own = self.lane(agent);
        let own_parts = own.into_iter().flat_map(Lane::parts);
        let own_parts = own_parts.filter(|part| to_another(part).is_none());
        let passed_on = self.main.parts();
        let passed_on = passed_on.filter(|part| agent.is_some() && to_another(part) == agent);
        let said = own_parts.chain(passed_on);
        let said = said.filter(|part| is_message(part, message.text()));
        let waiting = self.queued.iter().flatten();
        let waiting = waiting.filter(|it| it.message.text == message.text());
        let of = |to| waiting.clone().filter(|it| it.to == to).count();
        let is_alone = agent.is_none() && self.workers.is_empty() && self.unreadable.is_empty();
        let (sure, unclear) = match (of(Some(agent)), of(None)) {
            (known, unknown) if is_alone => (known + unknown, 0),
            known => known,
        };
        Told {
            sure: said.count() + sure,
            unclear,
            is_all: own.is_some_and(Lane::is_whole),
        }
    }

    /// The sub-agents that a kept turn of the main agent has a message for, which it took since they had ended.
    pub fn passed_on(&self) -> Vec<SubagentId> {
        let turns = self.main.turns.iter().flatten();
        let parts = turns.flat_map(|turn| &turn.parts).flatten();
        parts.filter_map(to_another).collect()
    }

    /// Whether the last answer ended with nothing said: an answer ends as the main agent calls no tool, and in the last of its
    /// turns it said nothing either. Not while a sub-agent goes on or waits, or a message does, since more comes then; nor where
    /// a sub-agent ended after that turn, which the main agent waited for and wasn't told of, so that answer was broken off.
    ///
    /// The service keeps only the calls of the model that were completed. One that was stopped, failed or was cut off leaves no
    /// turn, and its message waits again.
    pub fn ended_silent(&self) -> bool {
        let Some(Ok(last)) = self.main.turns.last() else {
            return false;
        };
        let goes_on = |it: &Subagent| {
            let is_untold = it
                .ended
                .zip(last.created)
                .is_some_and(|(ended, kept)| ended > kept);
            !it.status.is_ended() || is_untold
        };
        last.is_silent()
            && !self.workers.iter().any(|it| goes_on(&it.subagent))
            && self.main.arriving.is_empty()
            && self.queued.is_empty()
            && self.pending.is_empty()
    }

    /// Whether a message waits that a cut-off answer had taken and the service hasn't shown since. It shows
    /// again in the queue, or in a turn, once the service has noticed.
    pub fn is_unsettled(&self) -> bool {
        !self.returned.is_empty()
    }

    fn lane_mut(&mut self, agent: Option<SubagentId>) -> Option<&mut Lane> {
        match agent {
            None => Some(&mut self.main),
            Some(agent) => {
                let mut workers = self.workers.iter_mut();
                let found = workers.find(|it| it.subagent.id == agent);
                found.map(|it| &mut it.lane)
            }
        }
    }

    fn worker_mut(&mut self, agent: SubagentId) -> Option<&mut Worker> {
        self.workers.iter_mut().find(|it| it.subagent.id == agent)
    }
}

/// What happens to it.
impl Thread {
    /// Notes that an answer has started, by a message or by decisions. No call waits for a decision then: a message that
    /// starts one denies those that did.
    pub fn goes_on(&mut self) {
        self.pending.clear();
        for worker in &mut self.workers {
            worker.asks.clear();
            worker.is_decided = worker.subagent.status == SubagentStatus::Paused;
        }
    }

    /// Puts a message that was sent, and has to wait, at the end of the queue. The answer under way can have
    /// taken it before its sender is told that it waits, and then it doesn't any more.
    pub fn wait(&mut self, message: Queued, to: Option<SubagentId>) {
        let to = Some(to);
        let is_known = |it: &Waiting| it.message.id == message.id;
        let is_taken = self.taken.contains(&message.id);
        if !is_taken && !self.queued.iter().flatten().any(is_known) {
            self.queued.push(Ok(Waiting { message, to }));
        }
    }

    /// Takes the session itself as it is now, such as by another name. What was said in it is as it was read.
    pub fn see(&mut self, session: Session) {
        if session.id == self.session.id {
            self.session = session;
        }
    }

    /// Says whether the session is kept, after that was changed.
    pub fn set_saved(&mut self, is_saved: bool) {
        self.session.is_saved = is_saved;
    }

    /// Takes the next update of the answer under way. An update about a sub-agent this doesn't know changes
    /// nothing, and shows once the session is read again.
    pub fn take(&mut self, update: Update) {
        match update {
            Update::Text { agent, delta } => self.grow(agent, &delta),
            Update::Took {
                agent,
                message,
                text,
            } => self.take_message(agent, message, text),
            Update::Redirected { agent, status } => {
                if let Some(worker) = self.worker_mut(agent) {
                    worker.subagent.status = status;
                }
                self.redirected = Some(agent);
            }
            Update::Called { agent, call } => self.add(agent, Part::Called(call)),
            Update::Returned {
                agent,
                call,
                output,
            } => self.add(agent, Part::Returned { call, output }),
            Update::Committed { agent, citations } => {
                if let Some(lane) = self.lane_mut(agent) {
                    let was_cut = lane.is_cut;
                    lane.commit(citations);
                    self.edition += u64::from(was_cut);
                }
            }
            Update::Started {
                agent,
                call,
                target,
                name,
            } => self.start(Subagent {
                id: agent,
                call,
                target,
                name,
                status: SubagentStatus::Running,
                item: None,
                ended: None,
            }),
            Update::Paused { agent, calls } => {
                if let Some(worker) = self.worker_mut(agent) {
                    worker.subagent.status = SubagentStatus::Paused;
                    worker.asks = calls;
                    worker.is_decided = false;
                }
            }
            Update::Finished {
                agent,
                status,
                item,
            } => self.finish(agent, status, item),
            Update::Ended(ending) => self.end(ending),
            Update::Unreadable(_) => {}
        }
    }

    fn grow(&mut self, agent: Option<SubagentId>, delta: &str) {
        let Some(lane) = self.lane_mut(agent) else {
            return;
        };
        let was_cut = lane.is_cut;
        match lane.goes_on().last_mut() {
            Some(Part::Said {
                by: Author::Agent,
                text,
                ..
            }) => text.push_str(delta),
            _ => lane.arriving.push(Part::Said {
                by: Author::Agent,
                text: delta.to_owned(),
                refusal: None,
                to: None,
            }),
        }
        self.edition += u64::from(was_cut);
    }

    fn add(&mut self, agent: Option<SubagentId>, part: Part) {
        let Some(lane) = self.lane_mut(agent) else {
            return;
        };
        let was_cut = lane.is_cut;
        lane.goes_on().push(part);
        self.edition += u64::from(was_cut);
    }

    fn take_message(&mut self, agent: Option<SubagentId>, id: MessageId, text: String) {
        self.taken.push(id);
        let is_it = |it: &Waiting| it.message.id == id;
        let place = self
            .queued
            .iter()
            .position(|it| it.as_ref().is_ok_and(is_it));
        let held = place.and_then(|place| self.queued.remove(place).ok());
        self.returned.retain(|it| !is_it(&it.waiting));
        let mut held = held.unwrap_or_else(|| Waiting {
            message: Queued {
                id,
                text: text.clone(),
                interrupts: false,
            },
            to: None,
        });
        let to = match agent {
            None => self.redirected.take(),
            Some(_) => None,
        };
        // Who took it is who it was for, which the service's queue doesn't say.
        held.to = agent.or(to).map(Some).or(held.to).or(Some(None));
        self.add(
            agent,
            Part::Said {
                by: Author::Person,
                text,
                refusal: None,
                to,
            },
        );
        if let Some(lane) = self.lane_mut(agent) {
            // It is the last of what came.
            let place = lane.arriving.len().saturating_sub(1);
            lane.taken.push(Taken {
                waiting: held,
                place,
            });
        }
    }

    fn start(&mut self, subagent: Subagent) {
        if let Some(worker) = self.worker_mut(subagent.id) {
            worker.subagent.status = SubagentStatus::Running;
            worker.asks.clear();
            (worker.is_cut, worker.is_decided) = (false, false);
            return;
        }
        #[derive(Deserialize)]
        struct Given {
            instruction: String,
        }
        let mut called = self
            .main
            .arriving
            .iter()
            .rev()
            .filter_map(|part| match part {
                Part::Called(call) if call.id == subagent.call => Some(&call.arguments),
                _ => None,
            });
        let given = called.next().map(|it| serde_json::from_str::<Given>(it));
        let mut lane = Lane::whole(Vec::new());
        lane.arriving.extend(
            given
                .into_iter()
                .flatten()
                .map(|Given { instruction }| Part::Said {
                    by: Author::Person,
                    text: instruction,
                    refusal: None,
                    to: None,
                }),
        );
        let worker = Worker {
            subagent,
            lane,
            asks: Vec::new(),
            is_cut: false,
            is_decided: false,
        };
        // In the order a read has them, by their ids, which the service makes in the order of time.
        let place = self
            .workers
            .partition_point(|it| it.subagent.id < worker.subagent.id);
        self.workers.insert(place, worker);
    }

    /// The main agent is told of it in the turn after the one under way, or in the next one when none is. What it answered
    /// is in its own last turn, as the service has it too; why it ended without an answer comes with a read alone.
    fn finish(&mut self, agent: SubagentId, status: SubagentStatus, item: Option<ItemId>) {
        let Some(worker) = self.worker_mut(agent) else {
            return;
        };
        worker.subagent.status = status.clone();
        worker.subagent.ended = None;
        worker.subagent.item = item.or(worker.subagent.item);
        worker.asks.clear();
        let has_finished = worker.subagent.status == SubagentStatus::Finished;
        let content = worker.lane.answer().filter(|_| has_finished);
        let report = Part::Reported(Outcome {
            subagent: agent,
            target: Some(worker.subagent.target),
            name: worker.subagent.name.clone(),
            status,
            item,
            content,
            error: None,
        });
        let only_reports = |part: &Part| matches!(part, Part::Reported(_));
        if self.main.is_cut || self.main.arriving.iter().all(only_reports) {
            self.add(None, report);
        } else {
            self.main.reports.push(report);
        }
    }

    /// Ends the answer under way where it is, as a person does by stopping it. [`take`](Self::take) does the
    /// same with [`Update::Ended`].
    pub fn cut(&mut self) {
        self.end(Ending::Cut(None));
    }

    fn end(&mut self, ending: Ending) {
        let is_cut_off = matches!(ending, Ending::Cut(_) | Ending::Failed { .. });
        let lanes = self.workers.iter().map(|it| &it.lane).chain([&self.main]);
        let was_under_way = lanes.filter(|lane| !lane.arriving.is_empty()).count() > 0;
        let returned = |lane: &mut Lane, by| {
            let after = lane.last();
            let taken = lane.end().into_iter();
            taken.map(move |waiting| Returned { waiting, by, after })
        };
        let mut taken: Vec<Returned> = returned(&mut self.main, None).collect();
        for worker in &mut self.workers {
            let came = !worker.lane.arriving.is_empty() || !worker.lane.turns.is_empty();
            taken.extend(returned(&mut worker.lane, Some(worker.subagent.id)));
            // What a sub-agent's own turns hold is known for sure only by reading them.
            worker.lane.is_whole &= !came;
            worker.asks.clear();
            if is_cut_off && worker.subagent.status == SubagentStatus::Running {
                worker.is_cut = true;
                worker.subagent.status = SubagentStatus::Stopped;
            }
        }
        self.redirected = None;
        self.taken.clear();
        self.returned.extend(taken.iter().cloned());
        let taken = taken.into_iter().map(|it| Ok(it.waiting));
        self.queued.splice(0..0, taken);
        if let Ending::Asks(calls) = ending {
            self.pending = calls;
        }
        self.edition += u64::from(was_under_way);
    }

    /// Takes the session as it was read again, when no answer is under way here.
    ///
    /// The words of a cut-off turn stay, unless the service kept that turn after all. A message that went back
    /// to the queue stays there too until the service shows it, since a read right after the cut can come
    /// before the service has noticed. Where a call waited before the read, they stay beside another answer's turn too:
    /// nothing that stands over a call goes away while a person may be deciding, nor as the last one is decided.
    pub fn renew(&mut self, read: Transcript) {
        self.session = read.session;
        let waits = self.asks().next().is_some();
        let mut has_changed = self.main.renew(read.turns, waits);
        let mut workers = Vec::new();
        self.unreadable.clear();
        for subagent in read.subagents {
            match subagent {
                Ok(subagent) => {
                    let place = self
                        .workers
                        .iter()
                        .position(|it| it.subagent.id == subagent.id);
                    let known = place.map(|place| self.workers.remove(place));
                    let (lane, is_cut) = known.map(|it| (it.lane, it.is_cut)).unwrap_or_default();
                    let mut worker = Worker {
                        subagent,
                        lane,
                        asks: Vec::new(),
                        is_cut,
                        is_decided: false,
                    };
                    worker.mend();
                    workers.push(worker);
                }
                Err(unreadable) => self.unreadable.push(unreadable),
            }
        }
        has_changed |= !self.workers.is_empty();
        self.workers = workers;
        let addressees: Vec<Waiting> = self.queued.drain(..).flatten().collect();
        let queued = read.queued.into_iter().map(|entry| {
            entry.map(|message| {
                let known = addressees.iter().find(|it| it.message.id == message.id);
                let to = known.and_then(|it| it.to);
                Waiting { message, to }
            })
        });
        let queued: Vec<Entry<Waiting, MessageId>> = queued.collect();
        let main = &self.main;
        self.returned.retain(|it| {
            let mut waiting = queued.iter().flatten();
            let waits = waiting.any(|other| other.message.id == it.waiting.message.id);
            let text = &it.waiting.message.text;
            let is_kept = match it.by {
                None => main.says_after(it.after, text),
                // Once a sub-agent has ended, the main agent takes what was sent to it.
                by => {
                    let mut parts = main.parts();
                    parts.any(|part| is_message(part, text) && to_another(part) == by)
                }
            };
            !waits && !is_kept
        });
        self.queued = self
            .returned
            .iter()
            .map(|it| Ok(it.waiting.clone()))
            .chain(queued)
            .collect();
        self.pending = read.pending;
        self.edition += u64::from(has_changed);
    }

    /// Takes what a sub-agent did, as it was read.
    pub fn fill(&mut self, read: SubagentTranscript) {
        let Some(worker) = self.worker_mut(read.subagent.id) else {
            return;
        };
        worker.subagent = read.subagent;
        worker.mend();
        let has_changed = worker.lane.renew(read.turns, false);
        let (agent, lane) = (worker.subagent.id, worker.lane.clone());
        let is_taken = |it: &Returned| {
            it.by == Some(agent) && lane.says_after(it.after, &it.waiting.message.text)
        };
        let queued = &mut self.queued;
        self.returned.retain(|it| {
            let is_taken = is_taken(it);
            if is_taken {
                let is_it = |other: &Waiting| other.message.id == it.waiting.message.id;
                queued.retain(|other| !other.as_ref().is_ok_and(is_it));
            }
            !is_taken
        });
        self.edition += u64::from(has_changed);
    }
}
