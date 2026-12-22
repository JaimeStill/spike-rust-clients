//! Sessions and rules in memory, and what a client hears of them.

use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::turn::Part;
use mikoshi_domain::chat::{NewMessage, Queued, Session, SubagentTranscript, Transcript};
use mikoshi_domain::entry::{Entry, Unreadable};
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{self, Event, Happening};
use mikoshi_domain::id::{ContextId, InteractionId, RuleId, SessionId, SubagentId};
use mikoshi_domain::rules::{NewRule, Rule, RuleSet, Tool};
use mikoshi_fixture::answers::PDF;
use mikoshi_fixture::chat::{
    self as fixture, AGENT, Held, OTHER, SESSION, TOOLS, answered, asked, called, child,
    child_transcript, launched, numbered, pending, queued, reported, returned, turn,
};
use mikoshi_fixture::sessions::{Kept, Sessions};
use mikoshi_state::command::{Address, Command};
use mikoshi_state::request::{Heard, Listen, Source};
use mikoshi_state::state::State;
use native_core::page::{At, Page, PageRequest};

use super::{PAGE, PSYOPS, SHARE, TOUR, context, gone, item, refused};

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
pub fn plain() -> SessionId {
    numbered(3).parse().unwrap()
}

pub fn agent() -> SubagentId {
    AGENT.parse().unwrap()
}

pub fn paused() -> SubagentId {
    numbered(20).parse().unwrap()
}

/// The main agent's call that waits, and the sub-agent's.
pub fn calls() -> [InteractionId; 2] {
    [31, 32].map(|number| numbered(number).parse().unwrap())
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

pub struct Chats {
    pub sessions: Sessions,
    pub workers: Vec<(SubagentId, String, Vec<String>)>,
    pub rules: Vec<Rule>,
    /// The number of the last rule made.
    made: u32,
}

fn rule(number: u32, on: ContextId, tool: &str) -> Rule {
    let rule = fixture::rule(&numbered(number), &on.to_string(), tool, "ask");
    parse(&rule)
}

impl Chats {
    pub fn new() -> Self {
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
        // A call that waits names its target by its id, whatever the model wrote.
        let target = context(SHARE).to_string();
        let second_start = START.replace("share/tour", &target);
        let waits = Held {
            turns: vec![turn(1, &asks)],
            pending: vec![
                pending(&numbered(31), "call-6", "start_subagent", &second_start),
                pending(&numbered(32), "call-5/c1", "list", "{}"),
            ],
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
        Self {
            sessions: Sessions {
                all: vec![
                    kept(self::quiet(), quiet),
                    waits,
                    kept(self::plain(), plain),
                ],
                made: 100,
            },
            workers: vec![
                (agent(), done, vec![worked.clone()]),
                (paused(), stopped, vec![halted]),
            ],
            rules: vec![
                rule(51, context(PSYOPS), "extract"),
                rule(52, context(SHARE), "search"),
            ],
            made: 100,
        }
    }

    pub fn read(&self, on: ContextId, id: SessionId) -> Result<Transcript, Error> {
        let kept = self.sessions.find(&on.to_string(), &id.to_string());
        Ok(parse(&kept.map_err(refused)?.json()))
    }

    /// Every session, the newest first.
    pub fn ids(&self) -> impl Iterator<Item = SessionId> {
        self.sessions.all.iter().map(|it| it.id.parse().unwrap())
    }

    pub fn held(&mut self, id: SessionId) -> &mut Held {
        self.sessions.held(&id.to_string())
    }

    pub fn page(&self, on: ContextId, page: &PageRequest) -> Page<Entry<Session, SessionId>> {
        let from = match &page.at {
            At::After(cursor) => cursor.parse().unwrap(),
            _ => 0,
        };
        let size = page.size.map_or(PAGE.get(), |size| size.get().into());
        let all = self.sessions.of(&on.to_string());
        let to = (from + size).min(all.len());
        Page {
            items: all[from..to]
                .iter()
                .map(|it| Ok(parse(&it.row())))
                .collect(),
            size,
            more: to < all.len(),
            next: (to < all.len()).then(|| to.to_string()),
            page: None,
            total: None,
        }
    }

    pub fn subagent(&self, _: SessionId, id: SubagentId) -> Result<SubagentTranscript, Error> {
        let found = self.workers.iter().find(|(known, ..)| *known == id);
        let (_, child, turns) = found.ok_or_else(gone)?;
        Ok(parse(&child_transcript(child, turns)))
    }

    /// Makes another session, the newest.
    pub fn make(&mut self) -> Session {
        parse(&self.sessions.create(&context(PSYOPS).to_string()).row())
    }

    pub fn save(&mut self, id: SessionId, is_saved: bool) {
        let id = id.to_string();
        for session in &mut self.sessions.all {
            if session.id == id {
                session.is_saved = is_saved;
            }
        }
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
