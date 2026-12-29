//! Sessions and rules in memory, and what a client hears of them.

use std::sync::{Arc, Mutex};

use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::turn::Part;
use mikoshi_domain::chat::{NewMessage, Pending, Queued, Session, SessionName, SubagentTranscript};
use mikoshi_domain::entry::{Entry, Unreadable};
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{self, Event, Happening};
use mikoshi_domain::id::{ContextId, InteractionId, ItemId, RuleId, SessionId, SubagentId};
use mikoshi_domain::items::Item;
use mikoshi_domain::rules::{NewRule, Rule, RuleSet, Tool};
use mikoshi_fixture::answers::PDF;
use mikoshi_fixture::chat::{
    self as fixture, AGENT, Held, OTHER, SESSION, TOOLS, answered, asked, called, child,
    child_transcript, launched, numbered, pending, queued, reported, returned, turn,
};
use mikoshi_fixture::sessions::{Kept, Sessions};
use mikoshi_state::command::{Address, Change, Command, Field, Refusal};
use mikoshi_state::drafts::UnsentId;
use mikoshi_state::focus::{Act, Focus, InView};
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::request::{Heard, Listen, Source, Trouble};
use mikoshi_state::state::State;

use super::{ANALYSIS, PSYOPS, SHARE, TOUR, World, context, detail, gone, item, refusal};

/// What the model wrote to start a sub-agent.
const START: &str = r#"{"target":"share/tour","instruction":"survey","name":"Survey"}"#;

pub fn parse<T: serde::de::DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).unwrap()
}

/// A session with an answer, a sub-agent that ended, and a citation.
pub fn quiet() -> SessionId {
    SESSION.parse().unwrap()
}

/// A session with two calls that wait for a decision, one of them a sub-agent's.
pub fn waiting() -> SessionId {
    OTHER.parse().unwrap()
}

/// A session with one answer and nothing else.
/// The change that gives a session this name.
pub fn renames(session: SessionId, name: &str) -> Change {
    let name = SessionName::new(name).unwrap();
    Change::RenameSession(context(PSYOPS), session, name)
}

/// Gives a session this name, as another client does.
pub fn call(world: &World, session: SessionId, name: &str) {
    let mut sessions = world.store.sessions.lock().unwrap();
    let id = session.to_string();
    let mut all = sessions.all.iter_mut();
    all.find(|it| it.id == id).unwrap().name = Some(name.to_owned());
}

/// Has something have happened last in a session at this time, by which the list of all is ordered.
pub fn is_active(world: &World, session: SessionId, at: &str) {
    let mut sessions = world.store.sessions.lock().unwrap();
    let id = session.to_string();
    let mut all = sessions.all.iter_mut();
    all.find(|it| it.id == id).unwrap().active = at.to_owned();
}

pub fn plain() -> SessionId {
    numbered(3).parse().unwrap()
}

pub fn agent() -> SubagentId {
    AGENT.parse().unwrap()
}

pub fn paused() -> SubagentId {
    numbered(20).parse().unwrap()
}

/// One of [`calls`], as it waits from the first.
pub fn ask_of(call: InteractionId) -> Pending {
    let asks = asks().map(|it| parse::<Pending>(&it));
    asks.into_iter().find(|it| it.id == call).unwrap()
}

/// The two of [`calls`]. One that waits names its target by its id, whatever the model wrote.
fn asks() -> [String; 2] {
    let target = context(SHARE).to_string();
    let start = START.replace("share/tour", &target);
    [
        pending(&numbered(31), "call-6", "start_subagent", &start),
        pending(&numbered(32), "call-5/c1", "list", "{}"),
    ]
}

/// The main agent's call that waits, and the sub-agent's.
pub fn calls() -> [InteractionId; 2] {
    [31, 32].map(|number| numbered(number).parse().unwrap())
}

/// Which call one that waits is of all that the state has seen.
pub fn number(state: &State, call: InteractionId) -> CallNumber {
    let chat = state.shown_chat().unwrap();
    chat.number(chat.waits_with(call).unwrap()).unwrap()
}

pub fn message(text: &str) -> NewMessage {
    NewMessage::new(text).unwrap()
}

pub fn here(session: SessionId) -> Address {
    Address::Session(context(PSYOPS), session)
}

pub fn chat_path(session: SessionId) -> String {
    format!("/contexts/{}/chat/{session}", context(PSYOPS))
}

pub fn say(address: Address, text: &str) -> Command {
    Command::Say(address, message(text))
}

/// Runs each of these, and answers everything it leads to.
pub fn run_all(world: &World, state: &mut State, commands: impl IntoIterator<Item = Command>) {
    for command in commands {
        world.run(state, command);
    }
}

pub struct Chats {
    /// The store's.
    pub sessions: Arc<Mutex<Sessions>>,
    pub workers: Vec<(SubagentId, String, Vec<String>)>,
    pub rules: Vec<Rule>,
    /// Each analysis an answer was saved as, by its session and its turn.
    pub analyses: Vec<(SessionId, u32, ItemId, String)>,
    /// The number of the last rule made.
    made: u32,
}

fn rule(number: u32, on: ContextId, tool: &str) -> Rule {
    let rule = fixture::rule(&numbered(number), &on.to_string(), tool, "ask");
    parse(&rule)
}

impl Chats {
    /// These, with a few sessions put among the store's.
    pub fn new(sessions: Arc<Mutex<Sessions>>) -> Self {
        let tour = context(TOUR).to_string();
        let done = child(AGENT, "call-1", &tour, "finished");
        let done = done.replace(r#""item_id":null"#, &format!(r#""item_id":"{}""#, item(2)));
        let stopped = child(&numbered(20), "call-5", &tour, "paused");
        let worked = turn(1, &[asked("survey"), answered("surveyed")]);
        let halted = turn(1, &[asked("survey"), called("c1", "list", "{}")]);
        let cited = format!(
            r#""citations":[{{"handle":"h1","occurrences":[{}]}}]"#,
            mikoshi_fixture::answers::occurrence(PDF, "output")
        );
        let first = [
            asked("Who was there?"),
            called("call-1", "start_subagent", START),
            returned("call-1", &launched(AGENT, &tour)),
        ];
        let report = reported(AGENT, &tour, &item(2).to_string(), "surveyed");
        let second = turn(2, &[report, answered("A ghost.")]);
        let second = second.replace(r#""citations":[]"#, &cited);
        let quiet = Held {
            turns: vec![turn(1, &first), second],
            children: vec![done.clone()],
            ..Held::default()
        };
        let asks = [
            asked("Hello?"),
            called("call-5", "start_subagent", START),
            called("call-6", "start_subagent", &START.replace("/tour", "")),
            returned("call-5", &launched(&numbered(20), &tour)),
        ];
        let waits = Held {
            turns: vec![turn(1, &asks)],
            pending: self::asks().to_vec(),
            children: vec![stopped.clone()],
            queued: vec![queued(&numbered(40), "And then?")],
        };
        let plain = Held {
            turns: vec![turn(1, &[asked("One more"), answered("Yes.")])],
            ..Held::default()
        };
        let place = context(PSYOPS).to_string();
        let kept = |id: SessionId, held| Kept::new(&id.to_string(), &place, held);
        let waits = Kept {
            is_saved: true,
            ..kept(waiting(), waits)
        };
        *sessions.lock().unwrap() = Sessions {
            all: vec![
                kept(self::quiet(), quiet),
                waits,
                kept(self::plain(), plain),
            ],
            made: 100,
            ..Sessions::default()
        };
        Self {
            sessions,
            workers: vec![
                (agent(), done, vec![worked.clone()]),
                (paused(), stopped, vec![halted]),
            ],
            rules: vec![
                rule(51, context(PSYOPS), "extract"),
                rule(52, context(SHARE), "search"),
            ],
            analyses: Vec::new(),
            made: 100,
        }
    }

    /// Saves an answer, each time as another analysis. The first is one that the store has.
    pub fn save_answer(&mut self, id: SessionId, seq: u32, name: Option<&str>) -> Item {
        let mut made = detail(item(ANALYSIS)).item;
        if !self.analyses.is_empty() {
            made.id = item(200 + u32::try_from(self.analyses.len()).unwrap());
        }
        made.name = name.map_or(format!("answer-{seq}.md"), str::to_owned);
        self.analyses.push((id, seq, made.id, made.name.clone()));
        made
    }

    /// What an answer was saved as, the newest first.
    pub fn saved_as(&self, id: SessionId, seq: u32) -> Vec<(ItemId, String)> {
        let own = self.analyses.iter().rev();
        let own = own.filter(|(of, turn, ..)| (*of, *turn) == (id, seq));
        own.map(|(.., item, name)| (*item, name.clone())).collect()
    }

    /// Every session.
    pub fn ids(&self) -> Vec<SessionId> {
        let sessions = self.sessions.lock().unwrap();
        sessions
            .all
            .iter()
            .map(|it| it.id.parse().unwrap())
            .collect()
    }

    /// Has a sub-agent stand like this from now on, as the service tells it of a session and of the sub-agent alike.
    pub fn stands(&mut self, agent: SubagentId, status: &str) {
        let id = agent.to_string();
        let mut sessions = self.sessions.lock().unwrap();
        let children = sessions.all.iter_mut().flat_map(|it| &mut it.held.children);
        let own = self.workers.iter_mut().map(|(_, child, _)| child);
        for child in children.chain(own).filter(|it| it.contains(&id)) {
            let (before, rest) = child.split_once(r#""status":""#).unwrap();
            let (_, after) = rest.split_once('"').unwrap();
            *child = format!(r#"{before}"status":"{status}"{after}"#);
        }
    }

    /// Has the transcript of each sub-agent call it by another name than "Survey".
    pub fn rename_agents(&mut self, name: &str) {
        for (_, child, _) in &mut self.workers {
            *child = child.replace("Survey", name);
        }
    }

    pub fn subagent(&self, _: SessionId, id: SubagentId) -> Result<SubagentTranscript, Error> {
        let found = self.workers.iter().find(|(known, ..)| *known == id);
        let (_, child, turns) = found.ok_or_else(gone)?;
        Ok(parse(&child_transcript(child, turns)))
    }

    /// Makes another session, the newest.
    pub fn make(&mut self) -> Session {
        let mut sessions = self.sessions.lock().unwrap();
        parse(&sessions.create(&context(PSYOPS).to_string()).row())
    }

    pub fn ruled(&self, id: ContextId) -> (RuleSet, Vec<Entry<Tool, String>>, Vec<ContextId>) {
        #[derive(serde::Deserialize)]
        struct Tools {
            tools: Vec<Tool>,
        }
        let tools: Tools = parse(TOOLS);
        let (own, inherited): (Vec<Rule>, Vec<Rule>) = self
            .rules
            .iter()
            .cloned()
            .partition(|rule| rule.context == id);
        let rules = self.rules.iter();
        let named = rules.flat_map(|rule| rule.targets().chain([rule.context]));
        let named = named.collect();
        let rules = RuleSet {
            own: own.into_iter().map(Ok).collect(),
            inherited: inherited.into_iter().map(Ok).collect(),
        };
        (rules, tools.tools.into_iter().map(Ok).collect(), named)
    }

    pub fn add_rule(&mut self, on: ContextId, new: &NewRule) -> Rule {
        self.made += 1;
        let mut added = rule(self.made, on, &new.tool);
        added.effect = new.effect.clone();
        if let Some((argument, values)) = &new.only {
            added.argument = Some(argument.clone());
            added.values.clone_from(values);
        }
        self.rules.push(added.clone());
        added
    }

    pub fn has_rule(&self, id: RuleId) -> bool {
        self.rules.iter().any(|rule| rule.id == id)
    }

    pub fn remove_rule(&mut self, id: RuleId) {
        self.rules.retain(|rule| rule.id != id);
    }
}

pub fn text(agent: Option<SubagentId>, delta: &str) -> Heard {
    Heard::Update(Update::Text {
        agent,
        delta: delta.to_owned(),
    })
}

pub fn took(number: u32, said: &str) -> Heard {
    Heard::Update(Update::Took {
        agent: None,
        message: numbered(number).parse().unwrap(),
        text: said.to_owned(),
    })
}

pub fn committed() -> Heard {
    Heard::Update(Update::Committed {
        agent: None,
        citations: Vec::new(),
    })
}

pub fn ended(ending: Ending) -> Heard {
    Heard::Update(Update::Ended(ending))
}

pub fn waits(number: u32, said: &str) -> Queued {
    parse(&queued(&numbered(number), said))
}

pub fn happened(what: Happening) -> Heard {
    Heard::Events(events::Heard::Event(Ok(Event {
        id: "e".to_owned(),
        time: None,
        what,
    })))
}

/// An event that can't be read.
pub fn damaged() -> Heard {
    Heard::Events(events::Heard::Event(Err(Unreadable {
        id: None,
        reason: "no type".to_owned(),
    })))
}

/// The answers the state listens to, the oldest first.
pub fn posts(state: &State) -> Vec<Listen> {
    let listens = state.listens().into_iter();
    let is_post = |it: &Listen| matches!(it.source, Source::Message(..) | Source::Decisions(..));
    listens.filter(is_post).collect()
}

pub fn the_events(state: &State) -> Listen {
    let mut listens = state.listens().into_iter();
    listens.find(|it| it.source == Source::Events).unwrap()
}

pub fn hear(state: &mut State, listen: &Listen, heard: impl IntoIterator<Item = Heard>) {
    for heard in heard {
        assert!(state.is_ready(listen, &heard), "{heard:?}");
        state.hear(listen, heard);
    }
}

/// Everything one side of a session says, kept or not, with `|` between its parts.
pub fn said(state: &State, session: SessionId, agent: Option<SubagentId>) -> String {
    let chat = state.chat(session).unwrap();
    let lane = chat.thread().shown().unwrap().lane(agent).unwrap();
    let kept = lane.turns().iter().flatten().flat_map(|turn| &turn.parts);
    let parts = kept.flatten().chain(lane.arriving());
    let texts = parts.filter_map(|part| match part {
        Part::Said { text, .. } => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("|")
}

/// The last message is refused, for this.
pub fn refuse(state: &mut State, why: &str) {
    let post = posts(state).pop().unwrap();
    let refused = Heard::Refused(Trouble::Failed(refusal(422, why)));
    hear(state, &post, [refused]);
}

/// The command of a button of the message that lies beside the draft at this place.
pub fn act(state: &State, index: usize, act: Act) -> Result<Command, Refusal> {
    let id = state.unsent().nth(index).unwrap().id();
    let button = state.control(&Focus::View(InView::Unsent(id, act)));
    button.unwrap().kind.click().unwrap().clone()
}

/// A message that some client was refused while another was written.
pub fn an_unsent(world: &World) -> UnsentId {
    let mut state = world.open(&chat_path(quiet()));
    let write = Command::Write(Field::Message, "next".to_owned());
    for command in [say(here(quiet()), "hello"), write] {
        state.run(command).unwrap();
    }
    refuse(&mut state, "no");
    state.unsent().next().unwrap().id()
}
