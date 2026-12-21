//! A made-up session, and the conversation in it.

use crate::contexts::name_of;
use mikoshi_domain::chat::Transcript as Read;
use mikoshi_domain::error::Error;
use mikoshi_fixture::answers::{SHARE, problem};
use mikoshi_fixture::chat::{Held, SESSION, answered, asked, transcript, turn};
use mikoshi_state::location::Location;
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

