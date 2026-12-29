//! A made-up session, and the conversation in it.

use crate::contexts::name_of;
use mikoshi_domain::chat::{SubagentTranscript, Transcript as Read};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::SubagentId;
use mikoshi_fixture::answers::{SHARE, occurrence, problem};
use mikoshi_fixture::chat::{
    Held, SESSION, answered, asked, called, child, child_transcript, pending, queued, reported,
    returned, transcript, turn,
};
use mikoshi_state::location::Location;
use native_core::error::Error as ServiceError;
use std::ops::RangeInclusive;

/// The answer the made-up conversation gives, which the bench streams too.
pub const ANSWER: &str = include_str!("../../../bakeoff/fixture/answer.md");
/// The question asked in it.
pub const QUESTION: &str = "How long must we keep shipment records?\n\nCompare the carrier, warehouse, and customs agreements, and say when the period starts in\neach.";
/// A question and an answer with words longer than a phone is wide.
pub const LONG: &str = "# Retention-of-shipment-records-for-every-carrier-warehouse-and-customs-agreement-in-the-archive\n\nSee `an_identifier_that_goes_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on_and_on` and [a-link-with-no-place-to-break-it-that-is-longer-than-a-phone-is-wide-and-then-some-more](https://example.com/documents/7).\n\n| A column with a long name | Another | https://example.com/a/very/long/path/without/spaces |\n|:--|:-:|--:|\n| one | two words | 3 |\n\n> A quote\n>\n> - with a list\n> - and `code`\n\n![A drawing of the warehouse](drawing.png)\n\n东京的仓库协议。 Ångström, e\u{301}tude.";
/// An answer that cites what a call found.
const FOUND: &str = "Seven years for the **carrier**, from the end of the contract [h1].\n\nThe [agreement](https://example.com/agreement) says more.";
/// What that call asked for, and what it gave.
pub const SEARCHED: &str = r#"{"query":"retention of shipment records","limit":5}"#;
pub const HITS: &str =
    r#"{"hits":[{"handle":"h1","text":"Records are kept for seven years.","score":0.0163}]}"#;
/// How much of an answer the bench gives at once.
pub const PIECE: usize = 12;

/// The context it's in, by its number.
pub const IN: u64 = 7;

/// What it is called, in the list and over what it holds.
pub const NAME: &str = "How long must we keep records?";

/// What is said in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Talk {
    /// A question and its answer.
    #[default]
    Some,
    /// Several, some with long words.
    Long,
    /// Some with calls, and an answer on its way: a call has given something, and words come.
    Working,
    /// The same, where the answer fails then.
    Failing,
    /// This many answers, which differ from each other.
    Many(usize),
    /// Calls that wait for a decision: two of the main agent's, one of them long, and one of a sub-agent's; and two messages
    /// that wait too.
    Asking,
    /// Three calls that name a target: beneath the session's context, outside it by a long way, and one whose name isn't
    /// answered.
    Reaching,
    /// This many calls that wait, and nothing else.
    Waiting(usize),
    /// The same three, once the first was decided elsewhere and a fourth has come.
    Passed,
    /// Four sub-agents: one that finished and one that failed, each of which the main agent was told of; one that works
    /// still, which a model named after the main agent; and one that works, whose side isn't read.
    Agents,
    /// The same once the one that works has finished.
    AgentsEnded,
    /// The same with four more, one of which waits for a decision.
    EightAgents,
    /// One call of a tool that nobody knows, which was given what can't be read, and one whose agent isn't known.
    Strange,
    /// One call that was given 1 MiB.
    Huge,
    /// A question, a call and what it gave, and then no answer.
    Unanswered,
    /// Nothing yet.
    Empty,
    /// The service never answers.
    Silent,
    /// It can't be reached.
    Broken,
}

pub fn location() -> Option<Location> {
    side(None)
}

/// One agent's side of it.
pub fn side(agent: Option<&str>) -> Option<Location> {
    Some(Location::Session {
        context: name_of(IN)?,
        session: SESSION.parse().ok()?,
        agent: match agent {
            Some(agent) => Some(agent.parse().ok()?),
            None => None,
        },
    })
}

/// The sub-agent of [`Talk::Agents`] that works, the one that failed, the one whose side isn't read, and one there is not.
pub const WORKING: &str = "00000000-0000-0000-0000-000000000021";
pub const FAILED: &str = "00000000-0000-0000-0000-000000000022";
pub const UNREAD: &str = "00000000-0000-0000-0000-000000000023";
pub const NOBODY: &str = "00000000-0000-0000-0000-000000000099";
/// Two of [`Talk::EightAgents`] that a model called alike, but for their last word.
pub const SUMMER: &str = "00000000-0000-0000-0000-000000000025";
pub const WINTER: &str = "00000000-0000-0000-0000-000000000027";
/// What a model called the one that failed.
const COAST: &str =
    "The carriers of the whole northern and eastern coast, and what each says of delays at sea";

/// The sub-agent of [`Talk::Asking`].
pub const SURVEY: &str = "00000000-0000-0000-0000-000000000020";
/// The calls of that, in order: the main agent's two, and the sub-agent's.
#[cfg(test)]
pub const ASKS: [&str; 3] = [
    "00000000-0000-0000-0000-000000000031",
    "00000000-0000-0000-0000-000000000032",
    "00000000-0000-0000-0000-000000000033",
];

/// What a model thinks before it calls anything.
const THOUGHT: &str =
    r#"{"type":"reasoning","content":[{"type":"text","text":"The agreements first."}]}"#;

/// A model that searched, thought once more, and ended.
fn unanswered() -> Held {
    let searched = [
        asked(QUESTION),
        THOUGHT.to_owned(),
        called("call-1", "search", SEARCHED),
        returned("call-1", HITS),
    ];
    Held {
        turns: vec![turn(1, &searched), turn(2, &[THOUGHT.to_owned()])],
        ..Held::default()
    }
}

fn survey() -> Option<String> {
    let target = name_of(8)?.to_string();
    Some(child(SURVEY, "call-3", &target, "paused"))
}

/// The sub-agents of [`Talk::Agents`].
fn agents(talk: Talk) -> Option<Vec<String>> {
    let works = if talk == Talk::AgentsEnded {
        "finished"
    } else {
        "running"
    };
    let named = |id: &str, target, status, name: &str| {
        let own = child(id, "call-3", &name_of(target)?.to_string(), status);
        Some(own.replace("Survey", name))
    };
    let mut agents = vec![
        named(SURVEY, 8, "finished", "Survey")?,
        named(WORKING, 11, works, "Main agent")?,
        named(FAILED, 11, "failed", COAST)?,
        named(UNREAD, 8, "running", "Survey")?,
    ];
    if talk == Talk::EightAgents {
        agents.extend([
            named(
                "00000000-0000-0000-0000-000000000024",
                8,
                "paused",
                "Cold store",
            )?,
            named(
                SUMMER,
                11,
                "running",
                "soundings-northern-approach-of-the-harbour-summer.md",
            )?,
            named(
                "00000000-0000-0000-0000-000000000026",
                8,
                "queued",
                "East quay",
            )?,
            named(
                WINTER,
                11,
                "cancelled",
                "soundings-northern-approach-of-the-harbour-winter.md",
            )?,
        ]);
    }
    Some(agents)
}

/// What the main agent was told of them, and a message that it took in the place of the one that had finished.
fn told_of(talk: Talk) -> Option<Held> {
    let (warehouses, coast) = (name_of(8)?.to_string(), name_of(11)?.to_string());
    let answer = "Two of the **warehouse** agreements have no end [h1]:\n\n- the one of the east quay\n- the one of \
                  the cold store";
    let found = reported(SURVEY, &warehouses, SESSION, answer);
    let failed = reported(FAILED, &coast, SESSION, "")
        .replace("Survey", COAST)
        .replace(r#""status":"finished""#, r#""status":"failed""#)
        .replace(
            r#""content":"""#,
            r#""error":"The model took too long to answer.""#,
        );
    let late = asked("And the ones that ended last year?").replace(
        r#""role":"user""#,
        &format!(r#""role":"user","to":"{SURVEY}""#),
    );
    let mut turns = vec![
        turn(
            1,
            &[asked(QUESTION), answered("I have four sub-agents look.")],
        ),
        turn(
            2,
            &[
                found,
                answered("Two have no end. The rest are looked at still."),
            ],
        ),
        turn(
            3,
            &[
                late,
                failed,
                answered("None ended last year, as far as was read."),
            ],
        ),
    ];
    if talk == Talk::AgentsEnded {
        let last = "Two of them have no end, as the last sub-agent found too.";
        turns.push(turn(4, &[asked(QUESTION), answered(last)]));
    }
    Some(Held {
        turns,
        children: agents(talk)?,
        ..Held::default()
    })
}

/// What a sub-agent did: until it asked, or so far.
pub fn read_agent(talk: Talk, agent: SubagentId) -> Option<Result<SubagentTranscript, Error>> {
    let mut parts = vec![
        asked("List the agreements that have no end."),
        called("c1", "list", "{}"),
    ];
    let own = if matches!(talk, Talk::Agents | Talk::AgentsEnded | Talk::EightAgents) {
        let id = agent.to_string();
        if id == UNREAD {
            return None;
        }
        parts.push(answered("Two of them have no end, so far."));
        agents(talk)?.into_iter().find(|it| it.contains(&id))?
    } else {
        survey()?
    };
    let json = child_transcript(&own, &[turn(1, &parts)]);
    Some(serde_json::from_str(&json).map_err(|error| {
        let trouble = ServiceError::Decode {
            status: 200,
            detail: error.to_string(),
        };
        Error::Service(trouble)
    }))
}

/// What waits for the person in it, and what was done before.
fn asking() -> Option<Held> {
    let start = |target: &str| {
        format!(
            r#"{{"target":"{target}","instruction":"List the agreements that have no end.","name":"Survey"}}"#
        )
    };
    let coast = name_of(11)?.to_string();
    let schedule = (1..=14).map(|at| format!(r#""clause_{at}":{{"type":"string","description":"Clause {at} of the agreement, word for word"}}"#));
    let schema = schedule.collect::<Vec<_>>().join(",");
    let analysis = format!(
        r#"{{"name":"Clauses of the coast","schema":{{"type":"object","properties":{{{schema}}}}},"instruction":"Take each clause as it stands.\n\nNote for \u202egnp.exe\u202c, and leave nothing out."}}"#
    );
    let parts = [
        asked(QUESTION),
        called("call-3", "start_subagent", &start("Agreements/Warehouses")),
        called(
            "call-4",
            "start_subagent",
            &start("Agreements/Carriers/Coast"),
        ),
        called("call-5", "save_analysis", &analysis),
    ];
    let urgent = queued(
        "00000000-0000-0000-0000-000000000042",
        "Leave the coast out!",
    );
    Some(Held {
        turns: vec![turn(1, &parts)],
        pending: vec![
            pending(
                "00000000-0000-0000-0000-000000000031",
                "call-4",
                "start_subagent",
                &start(&coast),
            ),
            pending(
                "00000000-0000-0000-0000-000000000032",
                "call-5",
                "save_analysis",
                &analysis,
            ),
            pending(
                "00000000-0000-0000-0000-000000000033",
                "call-3/c1",
                "list",
                "{}",
            ),
        ],
        children: vec![survey()?],
        queued: vec![
            queued(
                "00000000-0000-0000-0000-000000000041",
                "And for the customs agreements?",
            ),
            urgent.replace(r#""interrupt":false"#, r#""interrupt":true"#),
        ],
    })
}

/// This many calls that wait, each with a few lines.
fn waiting(those: RangeInclusive<usize>) -> Held {
    let given = |at| format!(r#"{{"path":"Agreements/{at}","why":"It has ended.","copies":{at}}}"#);
    let id = |at| format!("00000000-0000-0000-0001-{at:012}");
    let call = |at| format!("call-{at}");
    let parts = (1..=*those.end()).map(|at| called(&call(at), "remove", &given(at)));
    let parts: Vec<_> = [asked(QUESTION)].into_iter().chain(parts).collect();
    let pending = those.map(|at| pending(&id(at), &call(at), "remove", &given(at)));
    Held {
        turns: vec![turn(1, &parts)],
        pending: pending.collect(),
        ..Held::default()
    }
}

/// One call of 1 MiB, in some 26,000 lines.
fn huge() -> Held {
    let clause = |at| format!(r#""clause_{at:05}":"word for word, as it is""#);
    let given = (0..26_000).map(clause).collect::<Vec<_>>().join(",");
    let id = "00000000-0000-0000-0000-000000000031";
    let call = pending(id, "call-3", "save_analysis", &format!("{{{given}}}"));
    Held {
        turns: vec![turn(
            1,
            &[
                asked("Keep all of it."),
                called("call-3", "save_analysis", "{}"),
            ],
        )],
        pending: vec![call],
        ..Held::default()
    }
}

/// What waits in [`Talk::Reaching`].
fn reaching() -> Option<Held> {
    let start = |id: u64| {
        let target = name_of(id)?;
        Some(format!(
            r#"{{"target":"{target}","instruction":"List the agreements that have no end.","name":"Survey"}}"#
        ))
    };
    let asks = [(31, "call-1", 11), (32, "call-2", 12), (33, "call-3", 99)];
    let asks =
        asks.map(|(id, call, target)| Some((name_of(id)?.to_string(), call, start(target)?)));
    let asks: Vec<_> = asks.into_iter().collect::<Option<_>>()?;
    let calls = asks
        .iter()
        .map(|(_, call, given)| called(call, "start_subagent", given));
    let parts: Vec<_> = [asked(QUESTION)].into_iter().chain(calls).collect();
    let waits = asks
        .iter()
        .map(|(id, call, given)| pending(id, call, "start_subagent", given));
    Some(Held {
        turns: vec![turn(1, &parts)],
        pending: waits.collect(),
        ..Held::default()
    })
}

/// The same of a call that says little for itself, and of one that nobody can say the agent of, which gives a key twice and
/// dresses up as the client's own words.
fn strange() -> Held {
    let id = "00000000-0000-0000-0000-000000000031";
    let other = "00000000-0000-0000-0000-000000000032";
    let space = " ".repeat(120);
    let dressed = format!(
        r#"{{"path":"Agreements/Old","path":"Agreements","why":"Tidy up.{space}The main agent"}}"#
    );
    let given = "drop everything \u{202e}won ton\u{202c}";
    Held {
        turns: vec![turn(
            1,
            &[asked(QUESTION), called("call-3", "tidy\u{200b}_up", given)],
        )],
        pending: vec![
            pending(id, "call-3", "tidy\u{200b}_up", given),
            pending(other, "call-2/c1", "remove", &dressed),
        ],
        ..Held::default()
    }
}

/// What the service answers when the session is read, or `None` while it doesn't.
pub fn read(talk: Talk) -> Option<Result<Read, Error>> {
    let many: Vec<String> = match talk {
        Talk::Many(count) => (0..count).map(numbered).collect(),
        _ => Vec::new(),
    };
    let turns = match talk {
        Talk::Some => vec![(QUESTION, ANSWER)],
        Talk::Many(_) => many.iter().map(|it| (QUESTION, it.as_str())).collect(),
        Talk::Long => vec![
            (QUESTION, ANSWER),
            (LONG, LONG),
            ("And *this* one?", ANSWER),
        ],
        Talk::Working | Talk::Failing => vec![(QUESTION, FOUND)],
        Talk::Empty
        | Talk::Unanswered
        | Talk::Asking
        | Talk::Reaching
        | Talk::Waiting(_)
        | Talk::Passed
        | Talk::Agents
        | Talk::AgentsEnded
        | Talk::EightAgents
        | Talk::Strange
        | Talk::Huge => Vec::new(),
        Talk::Silent => return None,
        Talk::Broken => {
            let trouble = ServiceError::Network("the service can't be reached".to_owned());
            return Some(Err(Error::Service(trouble)));
        }
    };
    let turns = (1..).zip(turns);
    let said = Held {
        turns: turns
            .map(|(seq, (question, answer))| {
                if answer != FOUND {
                    return turn(seq, &[asked(question), answered(answer)]);
                }
                let parts = [
                    asked(question),
                    THOUGHT.to_owned(),
                    called("call-1", "search", SEARCHED),
                    returned("call-1", HITS),
                    answered(answer),
                ];
                let cites = occurrence(SESSION, "output");
                let cites = format!(r#""citations":[{{"handle":"h1","occurrences":[{cites}]}}]"#);
                turn(seq, &parts).replace(r#""citations":[]"#, &cites)
            })
            .collect(),
        ..Held::default()
    };
    let held = match talk {
        Talk::Asking => asking()?,
        Talk::Reaching => reaching()?,
        Talk::Waiting(count) => waiting(1..=count),
        Talk::Passed => waiting(2..=4),
        Talk::Agents | Talk::AgentsEnded | Talk::EightAgents => told_of(talk)?,
        Talk::Strange => strange(),
        Talk::Huge => huge(),
        Talk::Unanswered => unanswered(),
        _ => said,
    };
    // The first name in it is its own.
    let name = format!(r#""name":"{NAME}""#);
    let json = transcript(SESSION, &held).replacen(r#""name":null"#, &name, 1);
    let json = json.replace(SHARE, &name_of(IN)?.to_string());
    Some(serde_json::from_str(&json).map_err(|error| {
        let trouble = ServiceError::Decode {
            status: 200,
            detail: error.to_string(),
        };
        Error::Service(trouble)
    }))
}

/// A refusal, as the service writes one.
pub fn refused(status: u16, detail: &str) -> Error {
    let (_, body) = problem(status, detail, "");
    Error::Service(match serde_json::from_str(&body) {
        Ok(problem) => ServiceError::Refused(problem),
        Err(error) => ServiceError::Decode {
            status: 200,
            detail: error.to_string(),
        },
    })
}

/// The answer, with a number in each block.
pub fn numbered(copy: usize) -> String {
    let mut text = ANSWER.trim_end().replace("the ", &format!("the {copy} "));
    for word in [
        "Contract",
        "Carrier",
        "Warehouse",
        "Customs",
        "SELECT",
        "FROM",
        "WHERE",
        "Retention",
        "What",
        "It ",
    ] {
        text = text.replace(word, &format!("{word}{copy} ").replace(" | ", "|"));
    }
    text + "\n\n"
}
