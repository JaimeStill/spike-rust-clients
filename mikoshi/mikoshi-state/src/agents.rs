//! What the sub-agents of a session are called and how each stands: the one place that says it, for the choice of agent,
//! the lines of the conversation, the notices, and what is told.
//!
//! A model gives the names. So one is shown with a mark for each character that hides or turns others, always after the
//! word "sub-agent", which the main agent never has, and no two of a session are alike.

use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::id::SubagentId;

use crate::chat::Chat;
use crate::handed::shown;

/// What one is called that has no name.
const NAMELESS: &str = "without a name";
/// How much of a name shows, in characters.
const LONGEST: usize = 60;

/// Each sub-agent of a session with what it is called, in the order they were started, to stand after "sub-agent". One
/// whose name another has too gets a number after it, so that a person can tell which of them they write to.
pub(crate) fn names(thread: &Thread) -> Vec<(SubagentId, String)> {
    let workers = thread.workers().iter().map(|it| it.subagent());
    let given: Vec<_> = workers
        .map(|it| (it.id, one(it.name.as_deref().unwrap_or_default())))
        .collect();
    let mut names: Vec<(SubagentId, String)> = Vec::with_capacity(given.len());
    for (id, name) in &given {
        let is_taken = |own: &String| names.iter().any(|(_, it)| it == own);
        let mut own = name.clone();
        let mut number = 1;
        // One that is itself called so by the model keeps its name, whichever comes first.
        while is_taken(&own) || number > 1 && given.iter().any(|(_, it)| *it == own) {
            number += 1;
            own = format!("{name} ({number})");
        }
        names.push((*id, own));
    }
    names
}

/// What one of them is called, to stand after "sub-agent". `None` where the session has no such one.
pub(crate) fn name(thread: &Thread, agent: SubagentId) -> Option<String> {
    let mut names = names(thread).into_iter();
    names.find(|(id, _)| *id == agent).map(|(_, name)| name)
}

fn one(given: &str) -> String {
    let given = given.trim();
    if given.is_empty() {
        return NAMELESS.to_owned();
    }
    let mut name: String = shown(given).chars().take(LONGEST).collect();
    if given.chars().nth(LONGEST).is_some() {
        name.push('\u{2026}');
    }
    name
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

/// How an agent stands, in words: a sub-agent by its [`status`], and either that a call of it waits for a decision. Of the main one nothing else is said here.
pub(crate) fn stands(chat: &Chat, agent: Option<SubagentId>) -> String {
    let status = agent.and_then(|agent| status(chat.thread().shown()?, agent));
    let waits = !chat.asks(agent).is_empty() || !chat.asks_later(agent).is_empty();
    let waits = waits.then(|| "decision waiting".to_owned());
    let said: Vec<String> = status.into_iter().chain(waits).collect();
    said.join(" \u{b7} ")
}
