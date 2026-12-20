//! An answer by two agents, as a client hears it and as the service keeps it.

use std::collections::BTreeMap;

use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::thread::{Lane, Thread};
use mikoshi_domain::chat::turn::Part;
use mikoshi_domain::chat::{NewMessage, SubagentTranscript, Transcript};
use mikoshi_domain::id::{ContextId, SessionId, SubagentId};
use mikoshi_fixture::chat::{
    AGENT, Held, SESSION, answered, asked, called, child, child_transcript, launched, numbered,
    queued, returned, transcript, turn,
};

use super::{SHARE, TOUR};

pub fn share() -> ContextId {
    SHARE.parse().unwrap()
}

pub fn id() -> SessionId {
    SESSION.parse().unwrap()
}

pub fn message(text: &str) -> NewMessage {
    NewMessage::new(text).unwrap()
}

pub fn agent() -> SubagentId {
    AGENT.parse().unwrap()
}

pub fn parse<T: serde::de::DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).unwrap()
}

pub fn text(agent: Option<SubagentId>, delta: &str) -> Update {
    Update::Text {
        agent,
        delta: delta.to_owned(),
    }
}

pub fn took(agent: Option<SubagentId>, number: u32, text: &str) -> Update {
    Update::Took {
        agent,
        message: numbered(number).parse().unwrap(),
        text: text.to_owned(),
    }
}

pub fn committed(agent: Option<SubagentId>) -> Update {
    Update::Committed {
        agent,
        citations: Vec::new(),
    }
}

/// The service's side of one answer: after each update, what a read of it gives.
#[derive(Clone, Default)]
pub struct Kept {
    pub main: Vec<String>,
    pub worker: Vec<String>,
    pub has_worker: bool,
    /// The messages no turn holds yet, whether an answer took them or not.
    pub waiting: Vec<(u32, &'static str)>,
    /// Those that an answer took.
    pub taken: Vec<u32>,
}

impl Kept {
    /// What a read gives. While the service hasn't noticed that its reader is gone, it leaves out the
    /// messages that were taken.
    pub fn read(&self, has_noticed: bool) -> (Transcript, Option<SubagentTranscript>) {
        let waiting = self.waiting.iter();
        let shown = waiting.filter(|(number, _)| has_noticed || !self.taken.contains(number));
        let child = child(AGENT, "call-1", TOUR, "running");
        let held = Held {
            turns: self.main.clone(),
            queued: shown
                .map(|(number, text)| queued(&numbered(*number), text))
                .collect(),
            pending: Vec::new(),
            children: self.has_worker.then(|| child.clone()).into_iter().collect(),
        };
        let worker = child_transcript(&child, &self.worker);
        (
            parse(&transcript(SESSION, &held)),
            self.has_worker.then(|| parse(&worker)),
        )
    }
}

/// An answer by two agents at once, which takes three messages. Each word is said once.
pub fn answer() -> Vec<(Update, Kept)> {
    const START: &str = r#"{"target":"share/tour","instruction":"survey","name":"Survey"}"#;
    let output = launched(AGENT, TOUR);
    let mut kept = Kept {
        main: vec![turn(1, &[asked("before"), answered("long ago")])],
        waiting: vec![(1, "ask1"), (2, "ask2"), (3, "ask3")],
        ..Kept::default()
    };
    let mut steps = Vec::new();
    let mut step = |kept: &Kept, update| steps.push((update, kept.clone()));
    kept.taken.push(1);
    step(&kept, took(None, 1, "ask1"));
    step(&kept, text(None, "one "));
    step(&kept, text(None, "two"));
    let call = parse(&called("call-1", "start_subagent", START));
    step(&kept, Update::Called { agent: None, call });
    kept.has_worker = true;
    step(
        &kept,
        Update::Started {
            agent: agent(),
            call: parse("\"call-1\""),
            target: TOUR.parse().unwrap(),
            name: Some("Survey".to_owned()),
        },
    );
    step(&kept, text(Some(agent()), "three "));
    step(
        &kept,
        Update::Returned {
            agent: None,
            call: parse("\"call-1\""),
            output: output.clone(),
        },
    );
    step(&kept, text(Some(agent()), "four"));
    kept.main.push(turn(
        2,
        &[
            asked("ask1"),
            answered("one two"),
            called("call-1", "start_subagent", START),
            returned("call-1", &output),
        ],
    ));
    kept.waiting.remove(0);
    step(&kept, committed(None));
    kept.worker
        .push(turn(1, &[asked("survey"), answered("three four")]));
    step(&kept, committed(Some(agent())));
    kept.taken.push(2);
    step(&kept, took(None, 2, "ask2"));
    step(&kept, text(None, "five "));
    kept.taken.push(3);
    step(&kept, took(Some(agent()), 3, "ask3"));
    step(&kept, text(None, "six"));
    step(&kept, text(Some(agent()), "seven"));
    kept.worker
        .push(turn(2, &[asked("ask3"), answered("seven")]));
    kept.waiting.pop();
    step(&kept, committed(Some(agent())));
    kept.main
        .push(turn(3, &[asked("ask2"), answered("five six")]));
    kept.waiting.clear();
    step(&kept, committed(None));
    step(&kept, text(None, "seen"));
    kept.main.push(turn(4, &[answered("seen")]));
    step(&kept, committed(None));
    step(&kept, Update::Ended(Ending::Done));
    steps
}

/// How often each word is said, and how often it waits in the queue.
pub fn words(thread: &Thread) -> BTreeMap<String, usize> {
    let mut words = BTreeMap::new();
    let mut say = |text: &str| {
        for word in text.split_whitespace() {
            *words.entry(word.to_owned()).or_default() += 1;
        }
    };
    let said = |lane: &Lane, say: &mut dyn FnMut(&str)| {
        let kept = lane.turns().iter().flatten().flat_map(|turn| &turn.parts);
        for part in kept.flatten().chain(lane.arriving()) {
            if let Part::Said { text, .. } = part {
                say(text);
            }
        }
    };
    said(thread.lane(None).unwrap(), &mut say);
    for worker in thread.workers() {
        said(worker.lane(), &mut say);
    }
    for waiting in thread.queued().iter().flatten() {
        say(&waiting.message.text);
    }
    words
}

/// The words the updates told, which are all there is to lose.
pub fn told(updates: &[(Update, Kept)]) -> Vec<String> {
    let texts = updates.iter().filter_map(|(update, _)| match update {
        Update::Text { delta, .. } => Some(delta.clone()),
        Update::Took { text, .. } => Some(text.clone()),
        _ => None,
    });
    let texts: Vec<String> = texts.collect();
    let words = texts.iter().flat_map(|text| text.split_whitespace());
    words.map(str::to_owned).collect()
}

pub fn opened(kept: &Kept) -> Thread {
    Thread::new(kept.read(true).0)
}

pub fn before() -> Kept {
    let mut kept = answer().remove(0).1;
    kept.taken.clear();
    kept
}
