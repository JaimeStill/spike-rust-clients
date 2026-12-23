//! A made-up session, and the conversation in it.

use crate::contexts::name_of;
use mikoshi_domain::chat::Transcript as Read;
use mikoshi_domain::error::Error;
use mikoshi_fixture::answers::{SHARE, occurrence, problem};
use mikoshi_fixture::chat::{Held, SESSION, answered, asked, called, returned, transcript, turn};
use mikoshi_state::location::Location;
use native_core::error::Error as ServiceError;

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
            .map(|(seq, (question, answer))| {
                if answer != FOUND {
                    return turn(seq, &[asked(question), answered(answer)]);
                }
                let thought = r#"{"type":"reasoning","content":[{"type":"text","text":"The agreements first."}]}"#;
                let parts = [
                    asked(question),
                    thought.to_owned(),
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
