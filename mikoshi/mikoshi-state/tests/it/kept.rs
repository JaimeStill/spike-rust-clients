//! What a person wrote is never lost and never sent twice without a word, and what an answer committed stays, whatever
//! comes when.
//!
//! A made-up service holds two sessions, one with a sub-agent, and makes a third. Every order of what a person does and
//! what the service answers is walked to a depth of two steps from each of seventeen beginnings, and 600 walks of 50
//! steps go on from those at random. After each step, what is written is looked for in every draft, on its way, and at the
//! service, and a draft that holds what the service has says so. The same words are written to several agents, and each
//! time they were counts apart: what never arrived is in the draft it was written in, whatever arrived beside it. The
//! orders in which one of those is given up and another is lost are longer, and are walked by themselves.
//!
//! After each step both keys that send are pressed at once: until time has gone by since a message came back, they don't
//! send it, unless the person has changed it.
//!
//! A message that comes back while something is written there lies beside it, and what is written stays as it is. What
//! lies apart is sent again, taken into the draft and discarded in the same walks. What was written in a session that went
//! is there, and is sent as a new one.
//!
//! What it leaves out:
//!
//! - decisions, which `deciding` walks, and calls, reports, and sub-agents that start or end, so also a message the main
//!   agent takes in place of a sub-agent that has ended (`chat` has those);
//! - the same words sent from another window, which nobody can tell from one's own;
//! - more than one new session, a second sub-agent, and contexts that go;
//! - a message that the service starts to answer while it still thinks that somebody listens to a cut-off one;
//! - text put back by an undo after the client took it out of the draft.

use std::cell::RefCell;

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::chat::answer::{Ending, Reason, Update};
use mikoshi_domain::events::Happening;
use mikoshi_domain::id::{SessionId, SubagentId};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE as IN;
use mikoshi_fixture::chat::{
    self as fixture, Held, answered, asked, child, child_transcript, numbered, queued, transcript,
    turn,
};
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Command, Field, NoticeKey, Refusal};
use mikoshi_state::drafts::{Unsent, UnsentId};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::View;

use crate::support::chat::{
    chat_path, ended, happened, hear, parse, paused, plain, posts, quiet, said, the_events, waits,
};
use crate::support::states::at;
use crate::support::walk::walks;
use crate::support::{PSYOPS, TOUR, World, context, gave_up, gone, refusal, silence};

/// The main agent, or the sub-agent.
type Agent = Option<SubagentId>;

/// What is written more than once, always as a whole message.
const ECHO: &str = "go;";

/// Something that happens next. A number names a session, in the order of [`Life::homes`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The person writes a word more.
    Write,
    /// They write what they have written elsewhere too.
    Echo,
    /// They change the start of what is written.
    Edit,
    /// They clear it, and undo that.
    Clear,
    Undo,
    /// They send it, with the key that waits its turn or the one that interrupts, and press it twice.
    Send {
        interrupts: bool,
    },
    /// They send one of those that lie beside the draft again, by its place, take it into the draft, or discard it.
    Again(usize),
    TakeIn(usize),
    Discard(usize),
    /// Takes that back.
    PutBack(usize),
    /// They send one whose session is gone as a new session.
    Anew(usize),
    /// Time goes by, so that they can have seen what came back.
    Passes,
    /// They stop what is under way. What had no answer yet had arrived, or not.
    Stop {
        arrived: bool,
    },
    /// They go to one of the [`places`](Life::places).
    Go(usize),
    /// They go back to where they were, or forward again.
    Back,
    Forward,
    /// The service makes the session of the first message, or its answer to that is lost.
    Make,
    LoseMade,
    /// The service refuses the message that is on its way.
    Refuse(usize),
    /// Its answer is lost, whether it arrived or not.
    Lose {
        of: usize,
        arrived: bool,
    },
    /// It waits in the service's queue.
    Queue(usize),
    /// Its answer starts, and takes what waited before it.
    Start(usize),
    /// The answer takes the next message that waits.
    Take(usize),
    /// An agent says a word.
    Say(usize, Agent),
    /// It commits a turn.
    Commit(usize, Agent),
    /// The answer ends as it should.
    End(usize),
    /// It fails.
    Fail(usize),
    /// Its connection breaks.
    Break(usize),
    /// The service notices that nobody listens, and gives back what the answer took, or keeps the turn after all.
    Notice {
        of: usize,
        keeps: bool,
    },
    /// It answers what waits, and nobody hears: those messages are nowhere to be seen until it notices.
    Unheard(usize),
    /// Another window says something, of which this client hears, or misses it.
    Other {
        of: usize,
        told: bool,
    },
    /// The session goes.
    Vanish(usize),
    /// Something of the session is read, as it is now, or as it was when that was asked for.
    Read(usize),
    ReadOld(usize),
    /// It can't be read.
    Miss(usize),
}

thread_local! {
    /// What the rest of the world answers, which doesn't change.
    static WORLD: RefCell<(World, Vec<(Request, Answer)>)> = RefCell::new((World::new(), Vec::new()));
}

#[derive(Clone, Debug)]
struct Message {
    id: u32,
    text: String,
    to: Agent,
}

/// What a read of a session shows.
#[derive(Clone, Debug)]
struct Shown {
    /// The main agent's turns, and the sub-agent's where there is one.
    turns: Vec<String>,
    worked: Option<Vec<String>>,
    queued: Vec<Message>,
    is_gone: bool,
}

/// A session at the service.
#[derive(Clone, Debug)]
struct Home {
    id: SessionId,
    shown: Shown,
    /// What the answer under way took, and what each agent has said in it since its last commit.
    taken: Vec<Message>,
    words: Vec<(Agent, String)>,
    answer: Option<Listen>,
    /// Whether an answer was cut off that the service still thinks somebody listens to.
    lingers: bool,
    /// The reads that are under way, with what there was when each was asked for.
    asked: Vec<(Wait, Shown)>,
}

/// One time that the same words were written, until the person clears them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Echo {
    of: Side,
    is: Whereabouts,
}

/// A session, by its number, and one of its agents.
type Side = (usize, Agent);

/// The list where a session is started, which has a draft of its own.
const LIST: Side = (usize::MAX, None);

/// The places where words are written, with whose they are.
fn sides() -> [(usize, Side); 5] {
    [
        (0, (0, None)),
        (1, (0, Some(paused()))),
        (2, (1, None)),
        (3, LIST),
        (5, (2, None)),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Whereabouts {
    Written,
    /// Beside the draft, in this message.
    Apart(UnsentId),
    Sent,
    /// In one copy or more.
    Arrived,
}

/// The client, and the service it can't see into.
#[derive(Clone)]
struct Life {
    state: State,
    homes: Vec<Home>,
    /// Every word written and not cleared, and every one committed while the client listened.
    written: Vec<String>,
    committed: Vec<(SessionId, Agent, String)>,
    /// What shows once the session is read.
    kept: Vec<(SessionId, String)>,
    /// Those a person sent again after being told that they may have arrived.
    risked: Vec<String>,
    /// Those whose doubt no read ends: changed since, or sent to an agent whose turns weren't read.
    open: Vec<String>,
    echoes: Vec<Echo>,
    /// Where an echo that arrived can stay in a draft, and is told: they were sent again or given up while in doubt, were
    /// changed, or went while it wasn't known how often the agent had them.
    unsure: Vec<Side>,
    /// Where they were sent again after that was told, so that a draft may hold them with no word of it, until it holds
    /// none and none is on its way there.
    dared: Vec<Side>,
    /// What has come back to each place, and which it is where it lies apart, until time went by: a press at once doesn't
    /// send that again.
    unseen: Vec<(Side, String, Option<UnsentId>)>,
    has_come_back: Option<(Side, String)>,
    /// What lies apart that the walk knows of. Another is what was a draft in a session that is gone.
    known: Vec<UnsentId>,
    /// Since a button took a message out of its place: what the draft held then.
    held: Option<String>,
    /// What was discarded and can be put back: its words, how many of its echoes had not arrived, and whether it was sent
    /// again knowing of a doubt.
    discarded: Vec<(UnsentId, Vec<String>, usize, bool)>,
    /// What each draft held when it was cleared, with how many of its echoes had not arrived, until it holds something.
    cleared: Vec<(Side, String, usize)>,
    next: u32,
    trail: Vec<Step>,
}

/// What a person finds at a place.
#[derive(Clone, Debug)]
struct Found {
    text: String,
    told: Option<Trouble>,
    /// What lies beside that.
    apart: Vec<(UnsentId, String, Trouble)>,
    /// Whether that is known to be of a session that is gone.
    is_homeless: bool,
}

impl Found {
    fn of(state: &State) -> Self {
        let agent = match state.view() {
            View::Session(view) => view.agent,
            _ => None,
        };
        // Of a session that is gone those of every agent show at each of its sides.
        let apart = state
            .unsent()
            .filter(|it| it.agent() == agent && !it.is_discarded());
        let is_homeless = apart.clone().any(Unsent::is_homeless);
        let apart = apart.map(|it| (it.id(), it.text().to_owned(), it.trouble().clone()));
        Self {
            text: state.draft().to_owned(),
            told: state.returned().cloned(),
            apart: apart.collect(),
            is_homeless,
        }
    }

    /// Each text there is, with what is told of it.
    fn pieces(&self) -> impl Iterator<Item = (&str, Option<&Trouble>)> {
        let apart = self.apart.iter();
        let apart = apart.map(|(_, text, trouble)| (text.as_str(), Some(trouble)));
        [(self.text.as_str(), self.told.as_ref())]
            .into_iter()
            .chain(apart)
    }

    fn count(&self, word: &str) -> usize {
        self.pieces()
            .map(|(text, _)| text.matches(word).count())
            .sum()
    }

    fn has(&self, id: UnsentId) -> bool {
        self.apart.iter().any(|(own, ..)| *own == id)
    }
}

impl Home {
    fn new(id: SessionId, turns: Vec<String>, worked: Option<Vec<String>>) -> Self {
        Self {
            id,
            shown: Shown {
                turns,
                worked,
                queued: Vec::new(),
                is_gone: false,
            },
            taken: Vec::new(),
            words: Vec::new(),
            answer: None,
            lingers: false,
            asked: Vec::new(),
        }
    }

    fn agents(&self) -> Vec<Agent> {
        let worker = self.shown.worked.is_some().then_some(Some(paused()));
        [None].into_iter().chain(worker).collect()
    }

    fn says(&self, agent: Agent) -> &str {
        let mut words = self.words.iter();
        let found = words.find(|(who, _)| *who == agent);
        found.map_or("", |(_, words)| words)
    }

    fn has_under_way(&self, agent: Agent) -> bool {
        !self.says(agent).is_empty() || self.taken.iter().any(|it| it.to == agent)
    }

    /// Makes a turn of what an agent took and said.
    fn keep(&mut self, agent: Agent) -> String {
        let said = self.says(agent).to_owned();
        self.words.retain(|(who, _)| *who != agent);
        let mine = self.taken.iter().filter(|it| it.to == agent);
        let mut parts: Vec<_> = mine.map(|it| asked(&it.text)).collect();
        self.taken.retain(|it| it.to != agent);
        if !said.is_empty() {
            parts.push(answered(&said));
        }
        let turns = match agent {
            None => &mut self.shown.turns,
            Some(_) => self.shown.worked.as_mut().unwrap(),
        };
        let seq = u32::try_from(turns.len()).unwrap() + 1;
        turns.push(turn(seq, &parts));
        said
    }

    /// The client doesn't listen any more, which the service has still to notice.
    fn cut(&mut self) {
        self.lingers |= self.answer.take().is_some();
    }

    /// The answer is over at the service, which gives back the messages it took.
    fn give_back(&mut self) {
        self.answer = None;
        self.lingers = false;
        self.words.clear();
        let taken = std::mem::take(&mut self.taken);
        self.shown.queued.splice(0..0, taken);
    }

    /// How often the service has a word.
    fn holds(&self, word: &str) -> usize {
        let waiting = self.shown.queued.iter().chain(&self.taken);
        let waiting = waiting.map(|it| &it.text);
        let turns = self.shown.turns.iter();
        let all = turns
            .chain(self.shown.worked.iter().flatten())
            .chain(waiting);
        all.map(|text| text.matches(word).count()).sum()
    }
}

impl Shown {
    fn answer(&self, request: &Request) -> Answer {
        if self.is_gone {
            return request.failed(gone());
        }
        let worker = child(
            &paused().to_string(),
            "call-1",
            &context(TOUR).to_string(),
            "paused",
        );
        match request {
            Request::Session(_, id) => {
                let queued = self.queued.iter();
                let held = Held {
                    turns: self.turns.clone(),
                    queued: queued.map(|it| queued_as(it.id, &it.text)).collect(),
                    children: self.worked.iter().map(|_| worker.clone()).collect(),
                    ..Held::default()
                };
                let read = transcript(&id.to_string(), &held);
                Answer::Session(Box::new(Ok(parse(&placed(&read)))))
            }
            Request::Subagent(..) => {
                let read = child_transcript(&worker, self.worked.as_ref().unwrap());
                Answer::Subagent(Box::new(Ok(parse(&read))))
            }
            other => panic!("{other:?}"),
        }
    }
}

impl Life {
    fn new() -> Self {
        let state = State::new(Start {
            location: Location::read(&chat_path(quiet())),
            is_live: true,
            ..Start::in_zone(Zone::UTC)
        });
        let first = || turn(1, &[asked("Hello?"), answered("Yes.")]);
        let mut life = Self {
            state,
            homes: vec![
                Home::new(quiet(), vec![first()], Some(vec![first()])),
                Home::new(plain(), vec![first()], None),
            ],
            written: Vec::new(),
            committed: Vec::new(),
            kept: Vec::new(),
            risked: Vec::new(),
            open: Vec::new(),
            echoes: Vec::new(),
            unsure: Vec::new(),
            dared: Vec::new(),
            unseen: Vec::new(),
            has_come_back: None,
            known: Vec::new(),
            held: None,
            discarded: Vec::new(),
            cleared: Vec::new(),
            next: 1,
            trail: Vec::new(),
        };
        life.settle();
        life
    }

    /// A life after these steps.
    fn after(mut self, steps: &[Step]) -> Self {
        for step in steps {
            self.does(*step);
            self.check();
        }
        self
    }

    /// A life after these steps, and after what they left to read if that is said.
    fn settled(self, steps: &[Step], settles: bool) -> Self {
        let mut life = self.after(steps);
        if settles {
            life.settle();
            life.check();
        }
        life
    }

    /// The main agent's side, the sub-agent's, the other session, the list that starts one, another context's, and what
    /// is made.
    fn places(&self) -> Vec<String> {
        let mut places = vec![
            chat_path(quiet()),
            format!("{}?agent={}", chat_path(quiet()), paused()),
            chat_path(plain()),
            format!("{}/chat", at(PSYOPS)),
            format!("{}/chat", at(TOUR)),
        ];
        places.extend(self.homes[2..].iter().map(|home| chat_path(home.id)));
        places
    }

    fn number(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    /// The reads of sessions that are under way, each with its session.
    fn reads(&self) -> Vec<(usize, Wait)> {
        let waits = self.state.waits_for().into_iter();
        let of = |wait: Wait| Some((self.home_of(&wait.request)?, wait));
        waits.filter_map(of).collect()
    }

    fn home_of(&self, request: &Request) -> Option<usize> {
        let (Request::Session(_, id) | Request::Subagent(_, id, _)) = request else {
            return None;
        };
        self.homes.iter().position(|home| home.id == *id)
    }

    /// Answers whatever isn't of a session, and notes what each read of one would find that is sent now.
    fn answers_others(&mut self) {
        loop {
            let waits = self.state.waits_for().into_iter();
            let is_other = |wait: &Wait| self.home_of(&wait.request).is_none() && !is_pause(wait);
            let mut others = waits.filter(is_other);
            let Some(wait) = others.next() else { break };
            let answer = elsewhere(&wait.request);
            self.state.answer(&wait, answer);
        }
        let reads = self.reads();
        for (of, home) in self.homes.iter_mut().enumerate() {
            let mine = reads.iter().filter(|(it, _)| *it == of);
            let mine = mine.map(|(_, wait)| {
                let known = home.asked.iter().find(|(known, _)| known == wait);
                let shown = known.map_or(&home.shown, |(_, shown)| shown);
                (wait.clone(), shown.clone())
            });
            home.asked = mine.collect();
        }
    }

    fn read(&mut self, of: usize, is_old: bool) {
        let home = &self.homes[of];
        let (wait, then) = home.asked[0].clone();
        let shown = if is_old { &then } else { &home.shown };
        let answer = shown.answer(&wait.request);
        self.state.answer(&wait, answer);
        let agents = self.homes[of].agents();
        for side in agents.into_iter().map(|agent| (of, agent)) {
            let found = self.found(side);
            let chat = self.state.chat(self.homes[of].id);
            let is_gone = chat.map(|it| it.thread());
            let is_gone = is_gone.is_some_and(|it| it.error().is_some() && it.shown().is_none());
            // It may be read once more already.
            if !found.is_homeless && !is_gone {
                continue;
            }
            assert_eq!(found.text, "", "nobody can see it: {:?}", self.trail);
            for (id, ..) in found.apart {
                if !self.known.contains(&id) {
                    self.known.push(id);
                    self.moves(side, Whereabouts::Written, Whereabouts::Apart(id));
                }
            }
            self.unseen
                .retain(|(own, _, id)| *own != side || id.is_some());
            self.cleared.retain(|(own, ..)| *own != side);
        }
    }

    fn settle(&mut self) {
        self.answers_others();
        while let Some((of, _)) = self.reads().first() {
            self.read(*of, false);
            self.answers_others();
        }
    }

    /// The message on its way to a session, if one is.
    fn on_its_way(&self, of: usize) -> Option<(Listen, Message)> {
        let mut posts = posts(&self.state).into_iter();
        let home = &self.homes[of];
        let post = posts.find(|it| {
            let is_new = matches!(&it.source, Source::Message(Address::New(_), _));
            let is_in = match &it.source {
                Source::Message(Address::Session(_, id), _) => *id == home.id,
                // The third session is the one that was made for it.
                _ => of == 2 && is_new,
            };
            is_in && home.answer.as_ref() != Some(it)
        })?;
        let message = message_of(&post);
        Some((post, message))
    }

    /// The message whose session is still to be made.
    fn starts(&self) -> Option<Listen> {
        let mut posts = posts(&self.state).into_iter();
        let is_new = |it: &Listen| matches!(&it.source, Source::Message(Address::New(_), _));
        posts.find(is_new).filter(|_| self.homes.len() == 2)
    }

    fn sent(&self) -> Vec<Message> {
        let under_way = self.homes.iter().filter_map(|home| home.answer.as_ref());
        let under_way: Vec<_> = under_way.collect();
        let posts = posts(&self.state).into_iter();
        let sent = posts.filter(|it| !under_way.contains(&it));
        sent.map(|it| message_of(&it)).collect()
    }

    /// Where what is written now goes.
    fn side(&self) -> Side {
        match self.state.view() {
            View::Session(view) => (self.here().unwrap(), view.agent),
            _ => LIST,
        }
    }

    /// Notes what became of the echoes that are somewhere.
    fn moves(&mut self, of: Side, from: Whereabouts, to: Whereabouts) {
        let mut echoes = self.echoes.iter_mut();
        while let Some(echo) = echoes.find(|it| it.of == of && it.is == from) {
            echo.is = to;
        }
    }

    fn echoes(&self, of: Side, is: Whereabouts) -> usize {
        let echoes = self.echoes.iter();
        echoes.filter(|it| **it == Echo { of, is }).count()
    }

    fn writes_echoes(&mut self, count: usize) {
        let echo = Echo {
            of: self.side(),
            is: Whereabouts::Written,
        };
        self.echoes.extend(vec![echo; count]);
    }

    /// The session that shows.
    fn here(&self) -> Option<usize> {
        let View::Session(view) = self.state.view() else {
            return None;
        };
        self.homes.iter().position(|home| home.id == view.session)
    }

    /// All that can happen now.
    fn steps(&self) -> Vec<Step> {
        use Step::*;
        let places = self.places();
        let here = self.state.location().to_string();
        let mut steps: Vec<Step> = (0..places.len()).map(Go).collect();
        steps.retain(|step| !matches!(step, Go(place) if places[*place] == here));
        for (step, command) in [(Back, Command::Back), (Forward, Command::Forward)] {
            steps.extend(self.state.check(&command).is_ok().then_some(step));
        }
        let draft = self.state.draft();
        // Only one session is made, and only where the list shows it.
        let is_open = self.here().is_some() || (self.homes.len() == 2 && here == places[3]);
        if let Some(offer) = self.offer(false).filter(|_| is_open) {
            steps.push(Write);
            if draft.is_empty() {
                steps.push(Echo);
                if self.cleared.iter().any(|(of, ..)| *of == self.side()) {
                    steps.push(Undo);
                }
            } else {
                steps.push(Clear);
            }
            if self.state.returned().is_some() && !draft.starts_with('E') {
                steps.push(Edit);
            }
            if offer.is_ok() {
                steps.push(Send { interrupts: false });
            }
            if matches!(self.offer(true), Some(Ok(_)))
                && self
                    .here()
                    .is_some_and(|of| self.homes[of].answer.is_some())
            {
                steps.push(Send { interrupts: true });
            }
        }
        let apart = Found::of(&self.state).apart.into_iter();
        let apart: Vec<_> = apart.map(|(id, ..)| id).collect();
        let ends = [0, apart.len().wrapping_sub(1)];
        for (place, id) in apart.iter().enumerate() {
            if self.homes.len() == 2 && self.state.check(&Command::SendAnew(*id)).is_ok() {
                steps.push(Anew(place));
            }
            if !ends.contains(&place) || !is_open {
                continue;
            }
            for (step, command) in [
                (Discard(place), Command::Discard(*id)),
                (Again(place), Command::SendAgain(*id)),
                (TakeIn(place), Command::EditUnsent(*id)),
            ] {
                steps.extend(self.state.check(&command).is_ok().then_some(step));
            }
        }
        let discarded = self.discarded.iter().enumerate();
        // Of a session that is gone those of every side show; each is walked from its own.
        let is_mine = |id: UnsentId| {
            let mut unsent = self.state.unsent().filter(|it| it.id() == id);
            unsent.any(|it| it.agent() == self.side().1)
                && self.state.check(&Command::PutBack(id)).is_ok()
        };
        let discarded = discarded.filter(|(_, (id, ..))| is_mine(*id));
        steps.extend(discarded.map(|(place, _)| PutBack(place)));
        if let Some(of) = self.here()
            && self.state.check(&Command::Stop(self.homes[of].id)).is_ok()
        {
            steps.push(Stop { arrived: false });
            if self.on_its_way(of).is_some() && !self.homes[of].shown.is_gone {
                steps.push(Stop { arrived: true });
            }
        }
        if !self.unseen.is_empty() || self.held.is_some() {
            steps.push(Passes);
        }
        if self.starts().is_some() {
            steps.extend([Make, LoseMade]);
        }
        for (of, home) in self.homes.iter().enumerate() {
            let is_on_its_way = self.on_its_way(of).is_some();
            let is_gone = home.shown.is_gone;
            if is_on_its_way {
                steps.extend([Refuse(of), Lose { of, arrived: false }]);
                if !is_gone {
                    steps.extend([Lose { of, arrived: true }, Queue(of)]);
                    if home.answer.is_none() && !home.lingers {
                        steps.push(Start(of));
                    }
                }
            }
            if home.answer.is_some() {
                steps.extend([Fail(of), Break(of)]);
                // A turn starts with what it takes.
                let next = home.shown.queued.first();
                if next.is_some_and(|it| home.says(it.to).is_empty()) {
                    steps.push(Take(of));
                }
                steps.extend(home.agents().into_iter().map(|agent| Say(of, agent)));
                let mut agents = home.agents();
                agents.retain(|agent| home.has_under_way(*agent));
                if agents.is_empty() {
                    steps.push(End(of));
                }
                steps.extend(agents.into_iter().map(|agent| Commit(of, agent)));
            } else if home.lingers {
                steps.extend([false, true].map(|keeps| Notice { of, keeps }));
            } else if !is_gone {
                steps.push(Vanish(of));
                if !home.shown.queued.is_empty() {
                    steps.push(Unheard(of));
                }
            }
            if !is_gone && !home.lingers {
                steps.extend([false, true].map(|told| Other { of, told }));
            }
            if !home.asked.is_empty() {
                steps.extend([Read(of), ReadOld(of), Miss(of)]);
            }
        }
        steps
    }

    /// What the message's key asks for, where there is a message to write.
    fn offer(&self, interrupts: bool) -> Option<Result<Command, Refusal>> {
        let control = self.state.control(&Focus::View(InView::Message))?;
        let Kind::Area { submit, urgent } = control.kind else {
            panic!("a message has several lines");
        };
        Some(if interrupts { urgent } else { submit })
    }

    fn write(&mut self, text: String) {
        if self.state.draft().is_empty() {
            // Other words than those that were cleared are another message.
            let side = self.side();
            let mut cleared = self.cleared.iter().filter(|(of, ..)| *of == side);
            let is_again = cleared.any(|(_, held, _)| text.starts_with(held.as_str()));
            self.unseen
                .retain(|(of, _, id)| *of != side || is_again || id.is_some());
        }
        assert_eq!(self.state.run(Command::Write(Field::Message, text)), Ok(()));
    }

    fn take(&mut self, of: usize, message: Message) {
        let home = &mut self.homes[of];
        let took = Heard::Update(Update::Took {
            agent: message.to,
            message: numbered(message.id).parse().unwrap(),
            text: message.text.clone(),
        });
        hear(&mut self.state, home.answer.as_ref().unwrap(), [took]);
        home.taken.push(message);
    }

    /// The message on its way arrives, and nobody hears of it.
    fn arrives(&mut self, of: usize, message: Message) {
        self.moves((of, message.to), Whereabouts::Sent, Whereabouts::Arrived);
        let id = self.number();
        let message = Message { id, ..message };
        self.homes[of].shown.queued.push(message);
    }

    /// What a person finds at the place of a side now.
    fn found(&self, side: Side) -> Found {
        let mut places = sides().into_iter();
        let (place, _) = places.find(|(_, of)| *of == side).unwrap();
        self.drafts().swap_remove(place)
    }

    /// Notes where a message has come back to.
    fn has_come_back(&mut self, side: Side, sent: &str, before: &Found) {
        let now = self.found(side);
        let apart = now.apart.iter().find(|(id, ..)| !before.has(*id));
        let apart = apart.map(|(id, text, _)| (*id, text.clone()));
        if let Some((id, text)) = apart {
            self.known.push(id);
            assert_eq!(text, sent, "it is whole: {:?}", self.trail);
            assert_eq!(now.text, before.text, "it isn't touched: {:?}", self.trail);
            self.moves(side, Whereabouts::Sent, Whereabouts::Apart(id));
            self.unseen.push((side, text, Some(id)));
        } else {
            assert_eq!(before.text, "", "it is mixed in: {:?}", self.trail);
            assert_eq!(now.text, sent, "it is lost: {:?}", self.trail);
            self.moves(side, Whereabouts::Sent, Whereabouts::Written);
            self.unseen
                .retain(|(of, _, id)| *of != side || id.is_some());
            self.cleared.retain(|(of, ..)| *of != side);
            self.unseen.push((side, now.text, None));
        }
    }

    fn does(&mut self, step: Step) {
        self.trail.push(step);
        let may_come_back = matches!(
            step,
            Step::Stop { .. } | Step::LoseMade | Step::Refuse(_) | Step::Lose { .. }
        );
        let before = may_come_back.then(|| self.drafts());
        match step {
            Step::Write => {
                let word = format!("w{};", self.number());
                let before = self.state.draft();
                let text = if before.is_empty() {
                    word.clone()
                } else {
                    format!("{before}\n\n{word}")
                };
                self.write(text);
                self.written.push(word);
                self.is_filled();
            }
            Step::Echo => {
                let side = self.side();
                let mut cleared = self.cleared.iter();
                // The same words again are no others: that is an undo, by hand.
                let again = cleared.find(|(of, text, _)| *of == side && text == ECHO);
                let count = again.map_or(1, |(_, _, count)| *count);
                self.write(ECHO.to_owned());
                self.writes_echoes(count);
                self.is_filled();
            }
            Step::Edit => {
                let draft = self.state.draft().to_owned();
                self.write(format!("E{draft}"));
                self.unsure.push(self.side());
                let changed = self.written.iter().filter(|word| draft.contains(*word));
                self.open.extend(changed.cloned());
            }
            Step::Clear => {
                let draft = self.state.draft().to_owned();
                let side = self.side();
                if self.state.returned().is_some_and(is_told) {
                    self.unsure.push(side);
                }
                self.write(String::new());
                let mine = Echo {
                    of: side,
                    is: Whereabouts::Written,
                };
                let count = self.echoes(side, mine.is);
                self.echoes.retain(|echo| *echo != mine);
                self.written.retain(|word| !draft.contains(word));
                self.is_filled();
                self.cleared.push((side, draft, count));
            }
            Step::Undo => {
                let side = self.side();
                let mut cleared = self.cleared.iter();
                let cleared = cleared.find(|(of, ..)| *of == side);
                let (_, draft, count) = cleared.unwrap().clone();
                self.writes_echoes(count);
                let words = draft.split("\n\n").filter(|word| !word.ends_with(ECHO));
                let words: Vec<_> = words.map(|it| it.trim_matches('E').to_owned()).collect();
                self.open.extend(words.iter().cloned());
                self.written.extend(words);
                self.write(draft);
                self.is_filled();
            }
            Step::Send { interrupts } => self.sends(interrupts),
            Step::Again(place) => self.sends_again(place),
            Step::TakeIn(place) => {
                let side = self.side();
                let (id, text, trouble) = Found::of(&self.state).apart.swap_remove(place);
                let draft = self.state.draft().to_owned();
                assert_eq!(self.state.run(Command::EditUnsent(id)), Ok(()));
                let is_alone = draft.is_empty();
                let expected = if is_alone {
                    text.clone()
                } else {
                    format!("{text}\n\n{draft}")
                };
                assert_eq!(self.state.draft(), expected);
                if is_told(&trouble) {
                    // Another that is taken in over it is in the way of finding it again.
                    let words = self.written.iter().filter(|word| text.contains(*word));
                    self.open.extend(words.cloned());
                    self.unsure.push(side);
                }
                // Other words than those that were cleared are another message, here as in [`write`](Self::write).
                let mut cleared = self.cleared.iter().filter(|(of, ..)| *of == side);
                let is_another = cleared.any(|(_, held, _)| !expected.starts_with(held.as_str()));
                self.unseen.retain(|(of, _, own)| {
                    *own != Some(id) && (*of != side || own.is_some() || !is_another)
                });
                self.moves(side, Whereabouts::Apart(id), Whereabouts::Written);
                self.is_filled();
                self.held = Some(expected);
            }
            Step::Anew(place) => {
                let side = self.side();
                let (id, text, trouble) = Found::of(&self.state).apart.swap_remove(place);
                let words = self.written.iter().filter(|word| text.contains(*word));
                // What was sent again knowing of a doubt, and refused then, is what it was.
                if is_told(&trouble) || self.dared.contains(&side) {
                    self.risked.extend(words.cloned());
                    self.unsure.push(LIST);
                    self.dared.push(LIST);
                }
                let mut echoes = self.echoes.iter_mut();
                while let Some(echo) = echoes.find(|it| it.is == Whereabouts::Apart(id)) {
                    (echo.of, echo.is) = (LIST, Whereabouts::Sent);
                }
                assert_eq!(self.state.run(Command::SendAnew(id)), Ok(()));
                assert_eq!(self.side(), LIST, "it shows on its way");
                self.held = Some(self.state.draft().to_owned());
                let sent = message_of(&self.starts().unwrap());
                assert_eq!((sent.text, sent.to), (text, None));
            }
            Step::Discard(place) => {
                let side = self.side();
                let (id, text, trouble) = Found::of(&self.state).apart.swap_remove(place);
                assert_eq!(self.state.run(Command::Discard(id)), Ok(()));
                if is_told(&trouble) {
                    self.unsure.push(side);
                }
                let echoes = self.echoes(side, Whereabouts::Apart(id));
                self.echoes.retain(|it| it.is != Whereabouts::Apart(id));
                let (given_up, left) = std::mem::take(&mut self.written)
                    .into_iter()
                    .partition(|word| text.contains(word.as_str()));
                self.written = left;
                let is_dared = self.dared.contains(&side);
                self.discarded.push((id, given_up, echoes, is_dared));
            }
            Step::PutBack(place) => {
                let side = self.side();
                let (id, words, echoes, is_dared) = self.discarded.remove(place);
                if is_dared {
                    self.dared.push(side);
                }
                assert_eq!(self.state.run(Command::PutBack(id)), Ok(()));
                let found = Found::of(&self.state);
                // It is there again, whole, or it had arrived and is with the service.
                let text = found.apart.iter().find(|(own, ..)| *own == id);
                if let Some((_, text, _)) = text {
                    assert!(words.iter().all(|word| text.contains(word)));
                    self.unseen.push((side, text.clone(), Some(id)));
                    let echo = Echo {
                        of: side,
                        is: Whereabouts::Apart(id),
                    };
                    self.echoes.extend(vec![echo; echoes]);
                } else if let Some((_, side)) = sides().into_iter().find(|(place, _)| {
                    let drafts = self.drafts();
                    let draft = drafts.get(*place).map_or("", |it| it.text.as_str());
                    !words.is_empty() && words.iter().all(|word| draft.contains(word))
                }) {
                    // Its session is there after all, and it was only written there.
                    let echo = Echo {
                        of: side,
                        is: Whereabouts::Written,
                    };
                    self.echoes.extend(vec![echo; echoes]);
                } else {
                    let is_kept = |word: &String| self.holds(word) > 0;
                    assert!(words.iter().all(is_kept), "it is lost: {:?}", self.trail);
                }
                self.written.extend(words);
            }
            Step::Passes => {
                let waits = self.state.waits_for().into_iter();
                for wait in waits.filter(is_pause) {
                    self.state.answer(&wait, Answer::Paused);
                }
                assert!(!self.state.waits_for().iter().any(is_pause));
                self.unseen.clear();
                self.held = None;
            }
            Step::Stop { arrived } => {
                let of = self.here().unwrap();
                let on_its_way = self.on_its_way(of);
                let was_answering = self.homes[of].answer.is_some();
                let id = self.homes[of].id;
                assert_eq!(self.state.run(Command::Stop(id)), Ok(()));
                self.homes[of].cut();
                assert!(self.on_its_way(of).is_none(), "it hangs up");
                if let Some((_, message)) = on_its_way {
                    let side = (of, message.to);
                    let text = message.text.clone();
                    if arrived {
                        self.arrives(of, message);
                    }
                    self.has_come_back = Some((side, text));
                }
                if was_answering {
                    let standing = self.state.standing(id);
                    assert_eq!(standing, Standing::Stopped, "it says so: {:?}", self.trail);
                }
            }
            Step::Go(place) => {
                let to = Location::read(&self.places()[place]);
                assert_eq!(self.state.run(Command::Open(to)), Ok(()));
            }
            Step::Back => assert_eq!(self.state.run(Command::Back), Ok(())),
            Step::Forward => assert_eq!(self.state.run(Command::Forward), Ok(())),
            Step::Make => {
                let post = self.starts().unwrap();
                let id = numbered(900);
                let made = parse(&placed(&fixture::session(&id)));
                self.homes
                    .push(Home::new(id.parse().unwrap(), Vec::new(), None));
                hear(&mut self.state, &post, [Heard::Made(made)]);
                // What was written since goes along where the new session opens.
                let goes_along = self.here() == Some(2);
                for echo in self.echoes.iter_mut().filter(|it| it.of == LIST) {
                    let is_written = echo.is == Whereabouts::Written;
                    if (goes_along && is_written) || echo.is == Whereabouts::Sent {
                        echo.of = (2, None);
                    }
                }
                for sides in [&mut self.unsure, &mut self.dared] {
                    if sides.contains(&LIST) {
                        sides.push((2, None));
                    }
                }
                let unseen = self.unseen.iter_mut();
                for (of, ..) in unseen.filter(|(of, _, id)| *of == LIST && id.is_none()) {
                    *of = if goes_along { (2, None) } else { LIST };
                }
            }
            Step::LoseMade => {
                let post = self.starts().unwrap();
                let lost = Heard::Refused(Trouble::NotMade(silence()));
                let text = message_of(&post).text;
                hear(&mut self.state, &post, [lost]);
                self.has_come_back = Some((LIST, text));
            }
            Step::Refuse(of) | Step::Lose { of, .. } => {
                let (post, message) = self.on_its_way(of).unwrap();
                let trouble = match step {
                    Step::Refuse(_) if self.homes[of].shown.is_gone => gone(),
                    Step::Refuse(_) => refusal(422, "too long"),
                    // A proxy says that it got no answer, or nobody says anything.
                    _ if self.next.is_multiple_of(2) => gave_up(),
                    _ => silence(),
                };
                let side = (of, message.to);
                self.has_come_back = Some((side, message.text.clone()));
                if matches!(step, Step::Lose { arrived: true, .. }) {
                    self.arrives(of, message);
                }
                let refused = Heard::Refused(Trouble::Failed(trouble));
                hear(&mut self.state, &post, [refused]);
            }
            Step::Queue(of) => {
                let (post, message) = self.on_its_way(of).unwrap();
                let id = self.number();
                let waits = waits(id, &message.text);
                hear(&mut self.state, &post, [Heard::Queued(waits)]);
                self.moves((of, message.to), Whereabouts::Sent, Whereabouts::Arrived);
                self.homes[of].shown.queued.push(Message { id, ..message });
            }
            Step::Start(of) => {
                let (post, message) = self.on_its_way(of).unwrap();
                hear(&mut self.state, &post, [Heard::Started]);
                self.moves((of, message.to), Whereabouts::Sent, Whereabouts::Arrived);
                self.homes[of].answer = Some(post);
                for waited in std::mem::take(&mut self.homes[of].shown.queued) {
                    self.take(of, waited);
                }
                let id = self.number();
                self.take(of, Message { id, ..message });
            }
            Step::Take(of) => {
                let message = self.homes[of].shown.queued.remove(0);
                self.take(of, message);
            }
            _ => self.answers(step),
        }
        if let Some((side, text)) = self.has_come_back.take() {
            let mut places = sides().into_iter();
            let (place, _) = places.find(|(_, of)| *of == side).unwrap();
            self.has_come_back(side, &text, &before.unwrap()[place]);
        }
        self.answers_others();
        self.forgets_dared();
        if !self.unseen.is_empty() {
            // Seen to have arrived, it left its draft, and the same words are new ones there.
            let drafts = self.drafts();
            let is_held = |side: Side, id: Option<UnsentId>| {
                let mut held = sides().into_iter().filter(|(_, of)| *of == side);
                let is_there = held.any(|(place, _)| {
                    let found = drafts.get(place);
                    found.is_some_and(|it| id.map_or(!it.text.is_empty(), |id| it.has(id)))
                });
                is_there || (id.is_none() && self.cleared.iter().any(|(of, ..)| *of == side))
            };
            self.unseen.retain(|(side, _, id)| is_held(*side, *id));
        }
    }

    /// A press at once doesn't send what has only just come back, by either key, and changes nothing. Any other words go.
    /// Nor does a button of a message act, or either key send the draft as it was, right after another such button did.
    fn check_press(&self) {
        let draft = self.state.draft();
        let side = self.side();
        let is_unseen = |text: &str| {
            let mut unseen = self.unseen.iter();
            unseen.any(|(of, own, _)| *of == side && own == text)
        };
        for unsent in self.state.unsent() {
            let again = self.state.check(&Command::SendAgain(unsent.id()));
            if self.held.is_some() {
                for command in [
                    Command::SendAgain(unsent.id()),
                    Command::SendAnew(unsent.id()),
                    Command::EditUnsent(unsent.id()),
                    Command::CopyUnsent(unsent.id()),
                    Command::Discard(unsent.id()),
                    Command::PutBack(unsent.id()),
                ] {
                    assert!(self.state.check(&command).is_err(), "{:?}", self.trail);
                }
                continue;
            }
            let is_early = is_unseen(unsent.text());
            assert!(
                is_early || again != Err(Refusal::CameBack),
                "{:?}",
                self.trail
            );
            assert!(!is_early || again.is_err(), "twice: {:?}", self.trail);
        }
        let is_unseen = is_unseen(draft);
        let is_held = self.held.as_deref() == Some(draft);
        for interrupts in [false, true] {
            let Some(offer) = self.offer(interrupts) else {
                continue;
            };
            let came_back = Err(Refusal::CameBack);
            assert!(is_unseen || offer != came_back, "{:?}", self.trail);
            assert!(
                !(is_unseen || is_held) || offer.is_err(),
                "it goes twice: {:?}",
                self.trail
            );
        }
    }

    fn forgets_dared(&mut self) {
        if self.dared.is_empty() {
            return;
        }
        let drafts = self.drafts();
        let written = sides().map(|(place, side)| {
            let draft = drafts.get(place);
            (side, draft.is_some_and(|it| it.count(ECHO) > 0))
        });
        let on_its_way = (0..self.homes.len()).filter_map(|of| {
            let (_, message) = self.on_its_way(of)?;
            message.text.contains(ECHO).then_some((of, message.to))
        });
        let starts = self.starts().map(|post| message_of(&post));
        let starts = starts.filter(|message| message.text.contains(ECHO));
        let on_its_way: Vec<Side> = on_its_way.chain(starts.map(|_| LIST)).collect();
        let undone = |side| {
            let mut cleared = self.cleared.iter();
            cleared.any(|(of, text, _)| *of == side && text.contains(ECHO))
        };
        let is_held = |side: &Side| {
            written.contains(&(*side, true)) || on_its_way.contains(side) || undone(*side)
        };
        let dared = std::mem::take(&mut self.dared);
        self.dared = dared.into_iter().filter(is_held).collect();
    }

    /// What was cleared where the person writes is past undoing.
    fn is_filled(&mut self) {
        let side = self.side();
        self.cleared.retain(|(of, ..)| *of != side);
    }

    fn sends(&mut self, interrupts: bool) {
        let Some(Ok(send)) = self.offer(interrupts) else {
            panic!("{:?}", self.trail);
        };
        let Command::Say(address, message) = &send else {
            panic!("{send:?}");
        };
        let side = self.side();
        let trouble = self.state.returned().cloned();
        self.risks(*address, message, trouble.as_ref());
        self.unseen
            .retain(|(of, _, id)| *of != side || id.is_some());
        self.moves(side, Whereabouts::Written, Whereabouts::Sent);
        let count = posts(&self.state).len();
        assert_eq!(self.state.run(send.clone()), Ok(()));
        assert_eq!(self.state.draft(), "", "it goes with its message");
        assert!(self.state.run(send).is_err(), "pressed twice");
        assert_eq!(posts(&self.state).len(), count + 1);
    }

    fn sends_again(&mut self, place: usize) {
        let side = self.side();
        let (id, text, trouble) = Found::of(&self.state).apart.swap_remove(place);
        let address = match self.here() {
            Some(of) => Address::Session(context(PSYOPS), self.homes[of].id),
            None => Address::New(context(PSYOPS)),
        };
        let message = NewMessage::new(text.as_str()).unwrap().to(side.1);
        self.risks(address, &message, Some(&trouble));
        self.unseen.retain(|(_, _, own)| *own != Some(id));
        self.moves(side, Whereabouts::Apart(id), Whereabouts::Sent);
        let draft = self.state.draft().to_owned();
        let count = posts(&self.state).len();
        assert_eq!(self.state.run(Command::SendAgain(id)), Ok(()));
        let sent = posts(&self.state).pop().unwrap();
        assert_eq!(message_of(&sent).text, text, "it goes alone");
        assert_eq!(self.state.draft(), draft, "it isn't touched");
        self.held = Some(draft);
        let is_left = self.state.unsent().any(|it| it.is_discarded());
        assert!(!is_left, "the person goes on");
        let twice = self.state.run(Command::SendAgain(id));
        assert_eq!(twice, Err(Refusal::NotThere), "pressed twice");
        assert_eq!(posts(&self.state).len(), count + 1);
    }

    /// Notes what can't be known once a message goes that came back with this trouble, or never went.
    fn risks(&mut self, address: Address, message: &NewMessage, trouble: Option<&Trouble>) {
        let text = message.text();
        let sent = self.written.iter().filter(|word| text.contains(*word));
        let sent: Vec<String> = sent.cloned().collect();
        let side = self.side();
        if let Address::Session(_, session) = address {
            let thread = self.state.chat(session).unwrap().thread();
            let told = thread.shown().unwrap().told(message);
            if !told.is_all {
                self.open.extend(sent.iter().cloned());
            }
            if !told.is_all || told.unclear > 0 {
                self.unsure.push(side);
            }
        }
        let apart = Found::of(&self.state).apart.into_iter();
        let mut doubts = apart.filter(|(.., trouble)| is_told(trouble));
        if text.contains(ECHO) && doubts.any(|(_, text, _)| text.contains(ECHO)) {
            // Which of the two arrives, nobody can tell.
            self.unsure.push(side);
        }
        if trouble.is_some_and(is_told) {
            self.risked.extend(sent);
            self.unsure.push(side);
            self.dared.push(side);
        }
    }

    /// What an answer does, and the service.
    fn answers(&mut self, step: Step) {
        match step {
            Step::Say(of, agent) => {
                let word = format!("a{};", self.number());
                let home = &mut self.homes[of];
                let delta = Update::Text {
                    agent,
                    delta: word.clone(),
                };
                let answer = home.answer.as_ref().unwrap();
                hear(&mut self.state, answer, [Heard::Update(delta)]);
                match home.words.iter_mut().find(|(who, _)| *who == agent) {
                    Some((_, words)) => *words += &word,
                    None => home.words.push((agent, word)),
                }
            }
            Step::Commit(of, agent) => {
                let home = &mut self.homes[of];
                let committed = Heard::Update(Update::Committed {
                    agent,
                    citations: Vec::new(),
                });
                hear(&mut self.state, home.answer.as_ref().unwrap(), [committed]);
                let words = home.keep(agent);
                if !words.is_empty() {
                    self.committed.push((home.id, agent, words));
                }
            }
            Step::End(of) | Step::Fail(of) | Step::Break(of) => {
                let end = match step {
                    Step::End(_) => ended(Ending::Done),
                    Step::Fail(_) => ended(Ending::Failed {
                        reason: Reason::Model,
                        message: "away".to_owned(),
                    }),
                    _ => Heard::Lost,
                };
                let home = &mut self.homes[of];
                hear(&mut self.state, home.answer.as_ref().unwrap(), [end]);
                if matches!(step, Step::Break(_)) {
                    home.cut();
                } else {
                    home.give_back();
                }
            }
            Step::Notice { of, keeps } => {
                let home = &mut self.homes[of];
                for agent in home.agents() {
                    if keeps && home.has_under_way(agent) {
                        let words = home.keep(agent);
                        self.kept.push((home.id, words));
                    }
                }
                home.give_back();
            }
            Step::Unheard(of) => {
                let home = &mut self.homes[of];
                home.taken = std::mem::take(&mut home.shown.queued);
                home.lingers = true;
            }
            Step::Other { of, told } => {
                let (id, word) = (self.number(), format!("o{};", self.next));
                let home = &mut self.homes[of];
                let session = home.id;
                if home.answer.is_some() {
                    home.shown.queued.push(Message {
                        id,
                        text: word,
                        to: None,
                    });
                } else {
                    let seq = u32::try_from(home.shown.turns.len()).unwrap() + 1;
                    let said = turn(seq, &[asked("And?"), answered(&word)]);
                    home.shown.turns.push(said);
                    self.kept.push((session, word));
                }
                if told {
                    let events = the_events(&self.state);
                    let context = context(PSYOPS);
                    let heard = happened(Happening::Turn { context, session });
                    self.state.hear(&events, heard);
                }
            }
            Step::Vanish(of) => self.homes[of].shown.is_gone = true,
            Step::Read(of) => self.read(of, false),
            Step::ReadOld(of) => self.read(of, true),
            Step::Miss(of) => {
                let (wait, _) = self.homes[of].asked[0].clone();
                let failed = wait.request.failed(silence());
                self.state.answer(&wait, failed);
            }
            other => panic!("{other:?}"),
        }
    }

    /// What is written in each place, as a person who goes there finds it, and what they are told of it.
    fn drafts(&self) -> Vec<Found> {
        let drafts = self.places().into_iter().map(|place| {
            let mut state = self.state.clone();
            // A dialog or a drawer would be in the way, and none opens here.
            assert_eq!(state.run(Command::Open(Location::read(&place))), Ok(()));
            Found::of(&state)
        });
        drafts.collect()
    }

    /// How often the service has a word.
    fn holds(&self, word: &str) -> usize {
        self.homes.iter().map(|home| home.holds(word)).sum()
    }

    /// Looks for everything after a step.
    fn check(&self) {
        let drafts = self.drafts();
        let sent = self.sent();
        let in_drafts =
            |word: &str| -> usize { drafts.iter().map(|found| found.count(word)).sum() };
        let is_sent =
            |word: &str| -> usize { sent.iter().map(|it| it.text.matches(word).count()).sum() };
        for word in &self.written {
            let is_there = in_drafts(word) + is_sent(word) + self.holds(word) > 0;
            assert!(is_there, "{word} is lost: {:?}", self.trail);
            if self.holds(word) == 0 || self.risked.contains(word) {
                continue;
            }
            let pieces = drafts.iter().flat_map(Found::pieces);
            for (_, told) in pieces.filter(|(text, _)| text.contains(word.as_str())) {
                assert!(
                    told.is_some_and(is_told),
                    "{word} would go twice, and nobody says so: {:?}",
                    self.trail
                );
            }
        }
        self.check_press();
        for (place, side) in sides() {
            let home = self.homes.get(side.0).filter(|_| side != self.side());
            let doubt = drafts.get(place).filter(|found| {
                let mut pieces = found.pieces();
                pieces
                    .any(|(text, told)| !text.is_empty() && told.is_some_and(Trouble::may_be_done))
            });
            if let Some((home, found)) = home.zip(doubt) {
                // Of a session that is gone all of it shows at each side, and one notice tells of it.
                if found.is_homeless && self.here() == Some(side.0) {
                    continue;
                }
                let agent = side.1.filter(|_| !found.is_homeless);
                let key = NoticeKey::Unsent(home.id, agent);
                let notice = self.state.notices().get(&key);
                assert!(notice.is_some(), "{side:?} is in doubt: {:?}", self.trail);
            }
        }
        self.check_echoes(&drafts, false);
        for (session, agent, words) in &self.committed {
            let thread = self.state.chat(*session).and_then(|it| it.thread().shown());
            // What a sub-agent did shows once its turns are read.
            let lane = thread.and_then(|thread| thread.lane(*agent));
            if lane.is_some_and(|lane| lane.is_whole()) {
                let said = said(&self.state, *session, *agent);
                let times = said.matches(words).count();
                assert_eq!(times, 1, "{words}: {said} {:?}", self.trail);
            }
        }
    }

    /// Each echo that didn't arrive is in its draft, or on its way from there. One that did arrive is told of where it is
    /// in a draft too, and once everything was read there is none, but for where nobody can know.
    fn check_echoes(&self, drafts: &[Found], is_over: bool) {
        for (place, side) in sides() {
            let Some(found) = drafts.get(place) else {
                continue;
            };
            let written = found.count(ECHO);
            let own = self.echoes.iter().filter(|it| {
                it.of == side && matches!(it.is, Whereabouts::Written | Whereabouts::Apart(_))
            });
            let own = own.count();
            assert!(
                own <= written,
                "{own} never arrived, and {written} are in the draft of {side:?}: {:?}",
                self.trail
            );
            let untold = found
                .pieces()
                .filter(|(_, told)| !told.is_some_and(is_told));
            let untold: usize = untold.map(|(text, _)| text.matches(ECHO).count()).sum();
            assert!(
                untold <= own || self.dared.contains(&side),
                "{side:?} would go twice, and nobody says so: {:?}",
                self.trail
            );
            let is_gone = self.homes.get(side.0).is_some_and(|it| it.shown.is_gone);
            assert!(
                !is_over || own == written || is_gone || self.unsure.contains(&side),
                "the doubt of {side:?} doesn't end: {:?}",
                self.trail
            );
        }
        let sent = self.sent();
        let sent = sent.iter().map(|it| it.text.matches(ECHO).count());
        let echoes = self.echoes.iter();
        let own = echoes.filter(|it| it.is == Whereabouts::Sent).count();
        assert!(own <= sent.sum(), "{own} were sent: {:?}", self.trail);
    }

    /// Ends all that is under way, reads every session, and looks where each word came to be.
    fn end(mut self) {
        if self.starts().is_some() {
            self.does(Step::LoseMade);
        }
        for of in 0..self.homes.len() {
            if self.homes[of].answer.is_some() {
                self.does(Step::Break(of));
            }
            if self.on_its_way(of).is_some() {
                self.does(Step::Lose { of, arrived: false });
            }
            if self.homes[of].lingers {
                self.does(Step::Notice { of, keeps: false });
            }
        }
        self.goes_about();
        // Only a turn tells for whom a message was.
        for of in 0..self.homes.len() {
            let shown = &self.homes[of].shown;
            if !shown.is_gone && !shown.queued.is_empty() {
                self.does(Step::Unheard(of));
                self.does(Step::Notice { of, keeps: true });
            }
        }
        self.goes_about();
        let drafts = self.drafts();
        for word in &self.written {
            let written = drafts.iter().map(|found| found.count(word));
            let (held, written) = (self.holds(word), written.sum::<usize>());
            let is_once = matches!((held, written), (1, 0) | (0, 1));
            let is_gone = self
                .homes
                .iter()
                .any(|home| home.shown.is_gone && home.holds(word) > 0);
            // Where a doubt can stay, `check` has seen that it is told.
            let may_be_twice = self.risked.contains(word) || self.open.contains(word) || is_gone;
            assert!(
                is_once || may_be_twice,
                "{word} is {held} times at the service and {written} times in a draft: {:?}",
                self.trail
            );
        }
        self.check_echoes(&drafts, true);
    }

    /// Whoever comes back to a place reads it again, whatever was missed.
    fn goes_about(&mut self) {
        self.does(Step::Go(4));
        for place in 0..self.places().len() {
            self.does(Step::Go(place));
            self.settle();
            self.shows_all();
        }
        self.check();
    }

    /// Once the session that shows is read, each message that waits shows once, and so does what was kept while the
    /// client didn't listen.
    fn shows_all(&self) {
        let Some(home) = self.here().map(|of| &self.homes[of]) else {
            return;
        };
        if home.shown.is_gone {
            return;
        }
        let View::Session(view) = self.state.view() else {
            return;
        };
        let thread = self.state.shown_chat().unwrap().thread().shown().unwrap();
        // What was given back to a sub-agent shows until its own turns are read.
        if view.agent.is_some() || home.shown.worked.is_none() {
            let waiting = thread.queued().iter().flatten();
            let waiting: Vec<_> = waiting.map(|it| it.message.text.clone()).collect();
            let kept: Vec<_> = home.shown.queued.iter().map(|it| it.text.clone()).collect();
            assert_eq!(waiting, kept, "{:?}", self.trail);
            let said = home.agents().into_iter();
            let said = said.map(|agent| said_by(&self.state, home.id, agent));
            let said = said.collect::<Vec<_>>().join("|");
            for (_, words) in self.kept.iter().filter(|(id, _)| *id == home.id) {
                let times = said.matches(words.as_str()).count();
                assert!(
                    words.is_empty() || times == 1,
                    "{words}: {said} {:?}",
                    self.trail
                );
            }
        }
    }
}

fn is_pause(wait: &Wait) -> bool {
    matches!(wait.request, Request::Pause(_))
}

/// Whether a person is told that what came back to a draft may have arrived, or did.
fn is_told(trouble: &Trouble) -> bool {
    trouble.may_be_done() || *trouble == Trouble::Arrived
}

fn said_by(state: &State, session: SessionId, agent: Agent) -> String {
    said(state, session, agent)
}

fn queued_as(id: u32, text: &str) -> String {
    queued(&numbered(id), text)
}

/// A session in the context that the walks are in.
fn placed(json: &str) -> String {
    json.replace(IN, &context(PSYOPS).to_string())
}

/// What a post sends. It gets its number at the service.
fn message_of(post: &Listen) -> Message {
    match &post.source {
        Source::Message(_, message) => Message {
            id: 0,
            text: message.text().to_owned(),
            to: message.agent(),
        },
        other => panic!("{other:?}"),
    }
}

fn elsewhere(request: &Request) -> Answer {
    WORLD.with_borrow_mut(|(world, known)| {
        if let Some((_, answer)) = known.iter().find(|(asked, _)| asked == request) {
            return answer.clone();
        }
        let answer = world.answer(request).unwrap();
        known.push((request.clone(), answer.clone()));
        answer
    })
}

/// Walks every order of steps this deep, and returns how many there were.
fn walk(life: &Life, depth: usize) -> usize {
    if depth == 0 {
        life.clone().end();
        return 1;
    }
    let steps = life.steps().into_iter();
    let walked = steps.map(|step| {
        let mut next = life.clone();
        next.does(step);
        next.check();
        walk(&next, depth - 1)
    });
    walked.sum()
}

const SEND: Step = Step::Send { interrupts: false };
const SIDE: Step = Step::Go(1);
const LOST: Step = Step::Lose {
    of: 0,
    arrived: true,
};

/// What the walks begin with.
fn beginnings() -> [Life; 17] {
    use Step::*;
    let sent = [Write, SEND];
    let lost = [Write, SEND, LOST];
    let read_side = [SIDE, Read(0), Read(0)];
    let answering = [Start(0), Say(0, None), Commit(0, None), Say(0, None)];
    let steps = [
        vec![Write],
        sent.to_vec(),
        // Beside an answer.
        [&sent[..], &answering, &sent].concat(),
        lost.to_vec(),
        [&lost[..], &[Edit]].concat(),
        [&lost[..], &[Clear]].concat(),
        // To a sub-agent whose turns couldn't be read, and to one whose could.
        [&[SIDE, Miss(0)], &lost[..], &[Go(0), Write]].concat(),
        [&read_side, &lost[..], &[Go(0), Write]].concat(),
        // The same words to both.
        [&read_side[..], &[Echo, SEND, LOST, Go(0), Echo, SEND]].concat(),
        // Beside what is written since, and with the same words after it.
        [&sent[..], &[Write, LOST]].concat(),
        [
            &[Echo, SEND, Write, LOST, Passes][..],
            &[Clear, Echo, SEND, Write, LOST],
        ]
        .concat(),
        // In a session that goes, where something is written, was refused, and may have arrived.
        [&sent[..], &[Write, Vanish(0), Refuse(0), Read(0)]].concat(),
        [
            &read_side[..],
            &lost[..],
            &[Go(0), Echo, Vanish(0), Go(2), Go(0), Read(0)],
        ]
        .concat(),
        // Into a new session.
        [&[Go(3)], &sent[..], &[Make]].concat(),
        // With a session ahead that was left before it was read, on the way back to a message.
        [&sent[..], &[Go(2), Back]].concat(),
        [&read_side, &lost[..], &[Go(2), Go(0), Back, Back]].concat(),
        // Cut off.
        [&sent[..], &[Start(0), Say(0, None), Break(0)]].concat(),
    ];
    steps.map(|steps| Life::new().after(&steps))
}

#[test]
fn nothing_written_is_lost_or_sent_twice_in_any_order_of_what_happens() {
    let walked = beginnings().map(|life| walk(&life, 2));
    let count: usize = walked.iter().sum();
    assert!(count > 3_000, "only {count} were walked");
}

/// The words that were lost are written once more, come back into the draft, and are cleared there. Then the person takes
/// the lost ones in, which are the same: these did just come back, and why is told beside them. A long walk found it.
#[test]
fn words_that_just_came_back_are_that_message_still_where_they_are_taken_in() {
    use Step::*;
    let again = Stop { arrived: false };
    let steps = [
        Echo, SEND, Write, LOST, Passes, Clear, Echo, SEND, again, Clear,
    ];
    let mut life = Life::new().after(&steps);
    life.does(TakeIn(0));
    life.check();
    assert_eq!(life.state.draft(), ECHO);
    assert_eq!(life.offer(false), Some(Err(Refusal::CameBack)));
    assert!(life.state.returned().is_some());
    life.does(Passes);
    assert!(matches!(life.offer(false), Some(Ok(_))));
}

/// The same words are lost on one side and given up there, and then lost on a side again. Each may have arrived, and be
/// seen at once, late, or not for a while.
#[test]
fn what_was_given_up_is_no_sign_of_what_is_lost_after_it() {
    use Step::*;
    let ways: [&[Step]; 4] = [
        // It never arrived, waits, is taken by an answer that nobody hears, or was taken by one.
        &[Lose {
            of: 0,
            arrived: false,
        }],
        &[LOST],
        &[LOST, Unheard(0)],
        &[LOST, Unheard(0), Notice { of: 0, keeps: true }],
    ];
    let forgets: [&[Step]; 4] = [
        &[Clear, Write],
        &[Clear, Write, Clear],
        &[Clear, Write, SEND, Queue(0)],
        &[Passes, SEND, Queue(0)],
    ];
    let mut count = 0;
    for (first, then) in [(0, 1), (1, 0), (0, 0), (1, 1)] {
        for (way, forget, last) in orders(&ways, &forgets) {
            for settles in 0..8 {
                let mut life = Life::new().settled(&[SIDE], true).settled(&[Go(0)], true);
                if first == 1 {
                    life = life.settled(&[SIDE], true);
                }
                life = life.settled(&[Echo, SEND], false);
                life = life.settled(way, settles & 1 > 0);
                if life.state.draft().is_empty() {
                    // It was seen to arrive, so there is nothing to give up.
                    continue;
                }
                life = life.settled(forget, settles & 2 > 0);
                if first != then {
                    life = life.settled(&[Go(then)], settles & 4 > 0);
                }
                if !life.state.draft().is_empty() {
                    continue;
                }
                life = life.settled(&[Echo, SEND], false);
                // An answer that lingers takes nothing more.
                let last = if life.homes[0].lingers {
                    &last[..1]
                } else {
                    last
                };
                life = life.settled(last, true);
                life.end();
                count += 1;
            }
        }
    }
    assert!(count > 800, "only {count} were walked");
}

type Order<'a> = (&'a [Step], &'a [Step], &'a [Step]);

fn orders<'a>(ways: &[&'a [Step]], forgets: &[&'a [Step]]) -> Vec<Order<'a>> {
    let mut orders = Vec::new();
    for way in ways {
        for forget in forgets {
            orders.extend(ways.iter().map(|last| (*way, *forget, *last)));
        }
    }
    orders
}

/// Longer ones than can all be walked. 6,000 of 50 steps passed on 2026-12-23, in two minutes.
#[test]
fn nothing_written_is_lost_or_sent_twice_in_a_long_walk() {
    let beginnings = beginnings();
    walks(600, beginnings.len(), 100, |beginning, draws| {
        let mut life = beginnings[beginning].clone();
        for draw in draws {
            let mut steps = life.steps();
            // Going about is much of what can happen, and least of what matters, and a session goes seldom.
            if !draw.is_one_in(4, "goes") {
                steps.retain(|step| {
                    !matches!(step, Step::Go(_) | Step::Back | Step::Forward)
                        || life.here().is_none()
                });
            }
            if !draw.is_one_in(8, "vanishes") {
                steps.retain(|step| !matches!(step, Step::Vanish(_)));
            }
            if steps.is_empty() {
                continue;
            }
            life.does(draw.pick(&steps));
            life.check();
        }
        life.end();
    });
}
