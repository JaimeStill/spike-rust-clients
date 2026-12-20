//! A made-up session, and the conversation in it.

use crate::contexts::name_of;
use mikoshi_domain::chat::Transcript as Read;
use mikoshi_domain::chat::turn::{Author, Part};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{SessionId, SubagentId};
use mikoshi_fixture::answers::{SHARE, problem};
use mikoshi_fixture::chat::{Held, SESSION, answered, asked, transcript, turn};
use mikoshi_state::location::Location;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::Transcript;
use native_markdown::Speaker;
use native_sdk::error::Error as ServiceError;

/// The context it's in, by its number.
const IN: u64 = 7;

/// What is said in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Talk {
    /// A question and its answer.
    #[default]
    Some,
    /// Several, some with long words.
    Long,
    /// This many answers, which differ from each other.
    Many(usize),
    /// Nothing yet.
    Empty,
    /// The service never answers.
    Silent,
    /// It can't be reached.
    Broken,
}

/// What the transcript shows: whose side of which session, and each message in it.
pub struct Shown {
    of: (SessionId, Option<SubagentId>),
    /// The number that the state gives a thread whenever its text does something else than grow.
    edition: u64,
    messages: Vec<(Speaker, String)>,
}

pub fn location() -> Option<Location> {
    Some(Location::Session {
        context: name_of(IN)?,
        session: SESSION.parse().ok()?,
        agent: None,
    })
}

/// What the service answers when the session is read, or `None` while it doesn't.
pub fn read(talk: Talk) -> Option<Result<Read, Error>> {
    use crate::app::{ANSWER, LONG, QUESTION, numbered};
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
        Talk::Empty => Vec::new(),
        Talk::Silent => return None,
        Talk::Broken => {
            let trouble = ServiceError::Network("the service can't be reached".to_owned());
            return Some(Err(Error::Service(trouble)));
        }
    };
    let turns = (1..).zip(turns);
    let held = Held {
        turns: turns
            .map(|(seq, (question, answer))| turn(seq, &[asked(question), answered(answer)]))
            .collect(),
        ..Held::default()
    };
    let json = transcript(SESSION, &held);
    let json = json.replace(SHARE, &name_of(IN)?.to_string());
    Some(serde_json::from_str(&json).map_err(|error| {
        let trouble = ServiceError::Network(error.to_string());
        Error::Service(trouble)
    }))
}

/// A refusal, as the service writes one.
pub fn refused(status: u16, detail: &str) -> Error {
    let (_, body) = problem(status, detail, "");
    Error::Service(match serde_json::from_str(&body) {
        Ok(problem) => ServiceError::Refused(problem),
        Err(error) => ServiceError::Network(error.to_string()),
    })
}

/// Brings the transcript to what the state has. What has grown is added to, so that an answer that streams costs
/// only what is new of it, and a person keeps their place and what they have selected.
pub fn follow<I: Clone + PartialEq + std::hash::Hash>(
    state: &State,
    shown: &mut Option<Shown>,
    transcript: &mut Transcript<I>,
    empty: impl FnOnce() -> Transcript<I>,
) {
    let View::Session(view) = state.view() else {
        return;
    };
    let chat = state.shown_chat();
    let Some(thread) = chat.and_then(|chat| chat.thread().shown()) else {
        return;
    };
    let of = (view.session, view.agent);
    let edition = thread.edition();
    let lane = thread.lane(view.agent);
    let parts = lane.into_iter().flat_map(|lane| {
        let kept = lane.turns().iter().flatten().flat_map(|turn| &turn.parts);
        kept.flatten().chain(lane.arriving())
    });
    let messages = parts.filter_map(|part| match part {
        Part::Said { by, text, .. } => Some((
            match by {
                Author::Person => Speaker::Person,
                _ => Speaker::Answer,
            },
            text.as_str(),
        )),
        _ => None,
    });
    let messages: Vec<(Speaker, &str)> = messages.collect();
    let grows = shown.as_ref().is_some_and(|shown| {
        let mut both = shown.messages.iter().zip(&messages);
        let is_same = shown.edition == edition;
        shown.of == of
            && shown.messages.len() <= messages.len()
            && both.all(|((speaker, before), (now, text))| {
                speaker == now && (is_same || text.starts_with(before.as_str()))
            })
    });
    if !grows {
        *transcript = empty();
        *shown = None;
    }
    let shown = shown.get_or_insert_with(|| Shown {
        of,
        edition,
        messages: Vec::new(),
    });
    shown.edition = edition;
    for (index, (speaker, text)) in messages.into_iter().enumerate() {
        if index == shown.messages.len() {
            transcript.add(speaker);
            shown.messages.push((speaker, String::new()));
        }
        let before = &mut shown.messages[index].1;
        if let Some(more) = text.get(before.len()..).filter(|more| !more.is_empty()) {
            transcript.push(index, more);
            before.push_str(more);
        }
    }
}
