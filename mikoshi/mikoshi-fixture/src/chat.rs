//! Mikoshi's sessions, rules, and events, as the service at `ce3a365` writes them, with what a session has had since
//! `0f778cb`: its name, and that it doesn't expire.

use crate::answers::{SHARE, occurrence};

/// A session in [`SHARE`].
pub const SESSION: &str = "01a28f20-0000-7000-8000-000000000001";
/// Another.
pub const OTHER: &str = "01a28f20-0000-7000-8000-000000000002";
/// A sub-agent of the first.
pub const AGENT: &str = "01a28f20-0000-7000-8000-00000000000a";
/// An id for whatever else needs one, by its number.
pub fn numbered(number: u32) -> String {
    format!("01a28f20-0000-7000-8000-1{number:011}")
}

/// When whatever is made here was made.
pub const TIME: &str = "2026-12-19T16:03:28.196709Z";

fn text(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

/// A session as a list has it, which has no name yet.
pub fn session(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","context_id":"{SHARE}","name":null,"saved":false,"created_at":"{TIME}","active_at":"{TIME}","expires_at":null}}"#
    )
}

/// One as the list of every context's has it: `session` as a list has it, the ids and names from the root to its context,
/// and whether it waits for a decision.
pub fn conversation(session: &str, path: &[(&str, &str)], needs_decision: bool) -> String {
    let step = |(id, name): &(&str, &str)| format!(r#"{{"id":"{id}","name":{}}}"#, text(name));
    let path: Vec<String> = path.iter().map(step).collect();
    let (session, path) = (session.strip_suffix('}').unwrap(), path.join(","));
    format!(r#"{session},"path":[{path}],"needs_decision":{needs_decision}}}"#)
}

/// What a session holds.
#[derive(Debug, Clone, Default)]
pub struct Held {
    /// Its [`turn`]s.
    pub turns: Vec<String>,
    /// The [`queued`] messages.
    pub queued: Vec<String>,
    /// The [`pending`] calls.
    pub pending: Vec<String>,
    /// Its [`child`] sessions.
    pub children: Vec<String>,
}

/// A session with what it holds.
pub fn transcript(id: &str, held: &Held) -> String {
    let mut json = session(id);
    json.pop();
    let list = |items: &[String]| items.join(",");
    json + &format!(
        r#","turns":[{}],"queued":[{}],"pending":[{}],"children":[{}]}}"#,
        list(&held.turns),
        list(&held.queued),
        list(&held.pending),
        list(&held.children)
    )
}

/// A turn of these items.
pub fn turn(seq: u32, items: &[String]) -> String {
    let items = items.join(",");
    format!(r#"{{"seq":{seq},"items":[{items}],"created_at":"{TIME}","citations":[]}}"#)
}

/// A person's message, as a turn holds it.
pub fn asked(said: &str) -> String {
    let said = text(said);
    format!(
        r#"{{"type":"message","role":"user","content":[{{"type":"input_text","text":{said}}}]}}"#
    )
}

/// The agent's words, as a turn holds them.
pub fn answered(said: &str) -> String {
    let said = text(said);
    format!(
        r#"{{"id":"msg_1","type":"message","role":"assistant","status":"completed","content":[{{"type":"output_text","text":{said},"annotations":[]}}]}}"#
    )
}

/// A call, as a turn holds it.
pub fn called(call: &str, name: &str, arguments: &str) -> String {
    let arguments = text(arguments);
    format!(
        r#"{{"type":"function_call","call_id":"{call}","name":"{name}","arguments":{arguments}}}"#
    )
}

/// What a call gave, as a turn holds it.
pub fn returned(call: &str, output: &str) -> String {
    let output = text(output);
    format!(r#"{{"type":"function_call_output","call_id":"{call}","output":{output}}}"#)
}

/// What the call that starts a sub-agent gives, which is at once.
pub fn launched(agent: &str, target: &str) -> String {
    format!(r#"{{"subagent_id":"{agent}","target":"{target}","name":"Survey","status":"running"}}"#)
}

/// What a sub-agent that ended tells the main agent, as a turn holds it.
pub fn reported(agent: &str, target: &str, item: &str, content: &str) -> String {
    let content = text(content);
    format!(
        r#"{{"type":"subagent_result","subagent_id":"{agent}","target":"{target}","name":"Survey","status":"finished","item_id":"{item}","content":{content}}}"#
    )
}

/// A message that waits.
pub fn queued(id: &str, said: &str) -> String {
    let said = text(said);
    format!(r#"{{"id":"{id}","text":{said},"interrupt":false,"queued_at":"{TIME}"}}"#)
}

/// A call that waits for a decision.
pub fn pending(id: &str, call: &str, name: &str, arguments: &str) -> String {
    let arguments = text(arguments);
    format!(r#"{{"id":"{id}","call_id":"{call}","name":"{name}","arguments":{arguments}}}"#)
}

/// A sub-agent over `target`, which `call` started.
pub fn child(id: &str, call: &str, target: &str, status: &str) -> String {
    let ended = match status {
        "running" | "paused" => "null".to_owned(),
        _ => format!(r#""{TIME}""#),
    };
    format!(
        r#"{{"id":"{id}","call_id":"{call}","turn":1,"target":"{target}","name":"Survey","status":"{status}","item_id":null,"started_at":"{TIME}","ended_at":{ended}}}"#
    )
}

/// A sub-agent with its turns.
pub fn child_transcript(child: &str, turns: &[String]) -> String {
    let turns = turns.join(",");
    format!(
        r#"{},"turns":[{turns}]}}"#,
        child.strip_suffix('}').unwrap()
    )
}

/// The data of a `message_started` event.
pub fn took(id: &str, said: &str) -> String {
    let said = text(said);
    format!(r#"{{"id":"{id}","text":{said}}}"#)
}

/// The data of a `text_delta` event.
pub fn delta(said: &str) -> String {
    let said = text(said);
    format!(r#"{{"delta":{said}}}"#)
}

/// The data of a `tool_result` event.
pub fn result(call: &str, name: &str, output: &str) -> String {
    let output = text(output);
    format!(r#"{{"call_id":"{call}","name":"{name}","output":{output}}}"#)
}

/// The data of an event that also names a sub-agent.
pub fn by(agent: &str, data: &str) -> String {
    format!(r#"{},"agent":"{agent}"}}"#, data.strip_suffix('}').unwrap())
}

/// The data of a `turn_committed` event that cites an item by `h1`, when one is given.
pub fn committed(item: Option<&str>) -> String {
    let cited = item.map(|item| {
        let occurrence = occurrence(item, "output");
        format!(r#"{{"handle":"h1","occurrences":[{occurrence}]}}"#)
    });
    format!(
        r#"{{"call":1,"citations":[{}]}}"#,
        cited.unwrap_or_default()
    )
}

/// The data of a `subagent_started` event.
pub fn started(agent: &str, call: &str, target: &str) -> String {
    format!(r#"{{"agent":"{agent}","call_id":"{call}","target":"{target}","name":"Survey"}}"#)
}

/// The data of an `interaction_required` event.
pub fn interactions(pending: &[String]) -> String {
    format!(r#"{{"interactions":[{}]}}"#, pending.join(","))
}

/// A rule of `context`'s, for a whole tool.
pub fn rule(id: &str, context: &str, tool: &str, effect: &str) -> String {
    format!(
        r#"{{"id":"{id}","context_id":"{context}","tool":"{tool}","effect":"{effect}","created_at":"{TIME}"}}"#
    )
}

/// A context's rules.
pub fn rules(own: &[String], inherited: &[String]) -> String {
    let (own, inherited) = (own.join(","), inherited.join(","));
    format!(r#"{{"rules":[{own}],"inherited":[{inherited}]}}"#)
}

/// The agent's tools, three of them.
pub const TOOLS: &str = r#"{"tools":[{"name":"search","default":"allow"},{"name":"extract","default":"allow"},{"name":"list","default":"allow"},{"name":"start_subagent","default":"ask","key":"target"}]}"#;

/// An event of the relay's, as JSON.
pub fn happened(id: &str, kind: &str, subject: &str, data: &str) -> String {
    format!(
        r#"{{"specversion":"1.0","id":"{id}","source":"mikoshi","type":"{kind}","subject":"{subject}","time":"{TIME}","datacontenttype":"application/json","data":{data}}}"#
    )
}

/// The event of a turn that was kept.
pub fn turn_happened(id: &str, session: &str) -> String {
    let data = format!(
        r#"{{"session_id":"{session}","took_ms":12,"usage":{{"input_tokens":1,"output_tokens":1,"total_tokens":2,"cached_tokens":0,"reasoning_tokens":0}},"model":"m","tool_calls":[],"citations":[],"text":"","truncated":false}}"#
    );
    happened(id, "mikoshi.chat.turn.committed", SHARE, &data)
}
