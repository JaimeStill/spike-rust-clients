//! What the sub-agents of a session are called and how each stands: the one place that says it, for the choice of agent,
//! the lines of the conversation, the notices, and what is told.

use std::fmt;

use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::turn::SubagentStatus;
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::SubagentId;

use crate::chat::Chat;
use crate::handed::shown;

/// What the main agent is called.
pub(crate) const MAIN: &str = "Main agent";
/// What one is called alone that has no name, and one that can't be read.
const NAMELESS: &str = "Without a name";
const UNREADABLE: &str = "Can't be read";
/// How much of a name shows, in characters.
const LONGEST: usize = 60;

/// What a sub-agent is called, as `Sub-agent “Survey”` in a line of its own.
///
/// A model gives the name, so it can say anything. It stands after our word "sub-agent", which the main agent never has,
/// and in quotation marks that it can't close itself, with a mark for each character that hides or turns others. What is
/// ours stands outside them: the number that tells one from another of the same name, and that one has no name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentName {
    is_of: Of,
    /// Which of those that are called the same, from 1.
    number: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Of {
    /// By this name, as it shows.
    Named(String),
    Nameless,
    Unreadable,
}

impl AgentName {
    /// By the name it was `given`, where nothing else is known of it.
    pub fn given(given: Option<&str>) -> Self {
        let given = given.map(str::trim).filter(|it| !it.is_empty());
        let is_of = given.map_or(Of::Nameless, |given| Of::Named(one(given)));
        Self { is_of, number: 1 }
    }

    /// It alone, where the control that shows it says that it is an agent's: neither our word nor quotation marks. One that
    /// reads as what we would say of another agent keeps both, so that nobody takes it for that.
    pub fn alone(&self) -> String {
        let name = match &self.is_of {
            Of::Named(name) if reads_as_ours(name) => return self.to_string(),
            Of::Named(name) => name.clone(),
            Of::Nameless => NAMELESS.to_owned(),
            Of::Unreadable => UNREADABLE.to_owned(),
        };
        numbered(name, self.number)
    }

    /// The part after "sub-agent".
    pub fn own(&self) -> String {
        let own = match &self.is_of {
            Of::Named(name) => format!("\u{201c}{name}\u{201d}"),
            Of::Nameless => "without a name".to_owned(),
            Of::Unreadable => "that can't be read".to_owned(),
        };
        numbered(own, self.number)
    }

    /// The same in the middle of a sentence.
    pub fn within(&self) -> String {
        format!("sub-agent {}", self.own())
    }
}

impl fmt::Display for AgentName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sub-agent {}", self.own())
    }
}

/// Whether a name that a model gave is what we call another agent, or ends as one that we have [`numbered`].
fn reads_as_ours(name: &str) -> bool {
    let ours = [MAIN, NAMELESS, UNREADABLE];
    let own = name.to_lowercase();
    let number = name.strip_suffix(')').and_then(|it| it.rsplit_once('('));
    let is_number = |(_, it): (&str, &str)| !it.is_empty() && it.chars().all(char::is_numeric);
    ours.iter().any(|it| it.to_lowercase() == own) || number.is_some_and(is_number)
}

/// With which of those that are called the same it is, but for the first.
fn numbered(name: String, number: usize) -> String {
    match number {
        1 => name,
        number => format!("{name} ({number})"),
    }
}

/// A name as it stands in quotation marks. Its own double ones become single, as in a quotation within another.
fn one(given: &str) -> String {
    let within = |it| match it {
        '\u{201c}' | '\u{201f}' | '\u{301d}' => '\u{2018}',
        '"' | '\u{201d}' | '\u{201e}' | '\u{301e}' | '\u{301f}' | '\u{ff02}' | '\u{2033}' => {
            '\u{2019}'
        }
        it => it,
    };
    let whole: Vec<char> = marked_strictly(given).chars().map(within).collect();
    let mut name: String = whole.iter().take(LONGEST).collect();
    if whole.len() > LONGEST {
        name.push('\u{2026}');
    }
    name
}

/// Each sub-agent of a session with what it is called, those that can't be read last. The others are in the order they were
/// started, so a later one changes no name that was given before.
pub(crate) fn names(thread: &Thread) -> Vec<(SubagentId, AgentName)> {
    let workers = thread.workers().iter().map(|it| it.subagent());
    let workers = workers.map(|it| (it.id, AgentName::given(it.name.as_deref())));
    let unread = thread.unreadable().iter().filter_map(|it| it.id);
    let unread = unread.map(|id| {
        let is_of = Of::Unreadable;
        (id, AgentName { is_of, number: 1 })
    });
    let mut names: Vec<(SubagentId, AgentName)> = Vec::new();
    for (id, mut name) in workers.chain(unread) {
        name.number += names
            .iter()
            .filter(|(_, it)| it.is_of == name.is_of)
            .count();
        names.push((id, name));
    }
    names
}

/// What one of them is called. `None` where the session has no such one.
pub(crate) fn name(thread: &Thread, agent: SubagentId) -> Option<AgentName> {
    let mut names = names(thread).into_iter();
    names.find(|(id, _)| *id == agent).map(|(_, name)| name)
}

/// The service's word for how a sub-agent stands, or that it is queued where its calls are decided and it waits for others
/// to end.
pub(crate) fn status(thread: &Thread, agent: SubagentId) -> Option<String> {
    let own = thread.worker(agent)?.subagent();
    Some(if thread.is_queued(agent) {
        "queued".to_owned()
    } else {
        shown(own.status.as_str())
    })
}

/// How an agent stands, in words: a sub-agent by its [`status`], and either that a call of it waits for
/// a decision, which is why one is paused, so that is all that is said then. Of the main one nothing else is said here.
pub(crate) fn stands(chat: &Chat, agent: Option<SubagentId>) -> String {
    let status = agent.and_then(|agent| status(chat.thread().shown()?, agent));
    let waits = !chat.asks(agent).is_empty() || !chat.asks_later(agent).is_empty();
    let status = status.filter(|it| !waits || *it != SubagentStatus::Paused.as_str());
    let waits = waits.then(|| "decision waiting".to_owned());
    let said: Vec<String> = status.into_iter().chain(waits).collect();
    said.join(" \u{b7} ")
}
