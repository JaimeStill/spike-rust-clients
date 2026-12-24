//! A sub-agent at work, on this experiment's own Mikoshi and no other: that what is told of it live is what a read says
//! afterwards, and what the service does with a message to one that has ended, on which `Refusal::Ended` and
//! `NoticeKey::PassedOn` rest.
//!
//! ```sh
//! mise run stack:status
//! cargo nextest run -p mikoshi-state --test it --run-ignored only -E "test(/^live_agents::/)"
//! ```
//!
//! It puts two small questions to the agent, one after the other, in a context it makes, and removes that again, with the
//! analysis that the sub-agent saved, by their ids.

use std::time::{Duration, Instant};

use crate::support::live::{Cleanup, ItemCleanup, client};
use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::thread::Thread;
use mikoshi_domain::chat::turn::{Part, SubagentStatus};
use mikoshi_domain::chat::{NewMessage, Reply, Sessions};
use mikoshi_domain::contexts::{Contexts, Name, NewContext};
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_domain::rules::{Effect, NewRule, Rules};
use mikoshi_fixture::server::runtime;
use native_core::request::Access;
use native_fixture::server::once;

/// The longest that a small answer may take. The client itself gives up on one that says nothing for a while.
const ANSWER: Duration = Duration::from_secs(180);

/// Sends a message, and has `thread` take each thing its answer tells. Returns all of them.
fn say(
    thread: &mut Thread,
    on: ContextId,
    session: SessionId,
    message: &NewMessage,
) -> Vec<Update> {
    let sessions = Sessions::new(client(Access::ReadWrite));
    let until = Instant::now() + ANSWER;
    runtime().block_on(async {
        let write = once();
        let sent = sessions.send(on, session, message, &write).await;
        let Ok(Reply::Answer(mut answer)) = sent else {
            panic!("it is answered, as nothing else is under way");
        };
        thread.goes_on();
        let mut told = Vec::new();
        while let Some(update) = answer.next().await {
            thread.take(update.clone());
            told.push(update);
            assert!(Instant::now() < until, "no end yet: {told:?}");
        }
        told
    })
}

/// All that the main agent's side has in it, without what is told by a read alone: the agent's thoughts.
fn shown(thread: &Thread) -> Vec<Part> {
    let turns = thread
        .lane(None)
        .map(|lane| lane.turns())
        .unwrap_or_default();
    let turns = turns.iter().flatten();
    let parts = turns.flat_map(|turn| &turn.parts).flatten().cloned();
    parts
        .filter(|part| !matches!(part, Part::Thought(_)))
        .collect()
}

#[test]
#[ignore = "it needs this experiment's own Mikoshi running, and asks its agent"]
fn a_sub_agent_s_answer_is_the_same_live_and_after_a_read() {
    let contexts = Contexts::new(client(Access::ReadWrite));
    let rules = Rules::new(client(Access::ReadWrite));
    let sessions = Sessions::new(client(Access::ReadWrite));
    let make = |parent, name: String| {
        let new = NewContext {
            parent,
            name: Name::new(name).unwrap(),
            filter: None,
        };
        let made = runtime().block_on(contexts.create(&new, &once()));
        made.unwrap().id()
    };
    let name = format!("mikoshi-state-agents-{}", std::process::id());
    let on = make(ContextId::ROOT, name);
    let _cleanup = Cleanup(on);
    let target = make(on, "harbor".to_owned());
    let allow = NewRule {
        tool: "start_subagent".to_owned(),
        only: None,
        effect: Effect::Allow,
    };
    let added = runtime().block_on(rules.add(on, &allow, &once()));
    added.unwrap();
    let session = runtime().block_on(sessions.create(on, &once())).unwrap();
    let id = session.id;
    let mut thread = Thread::started(session);

    let question = format!(
        "Start one sub-agent over the context {target}, named Survey, with the instruction: Reply \
         with the single word Seen and call no tool. When its result arrives, answer with that \
         word alone."
    );
    let first = NewMessage::new(question).unwrap();
    let told = say(&mut thread, on, id, &first);
    let items = told.iter().filter_map(|it| match it {
        Update::Finished { item, .. } => item.map(ItemCleanup),
        _ => None,
    });
    let items: Vec<_> = items.collect();
    assert_eq!(told.last(), Some(&Update::Ended(Ending::Done)));
    assert_eq!(items.len(), 1, "it saved what it found: {told:?}");
    let read = || Thread::new(runtime().block_on(sessions.find(on, id)).unwrap());
    let kept = read();
    let live = shown(&thread);
    let reports = live.iter().filter(|it| matches!(it, Part::Reported(_)));
    assert_eq!(reports.count(), 1);
    assert_eq!(live, shown(&kept));
    let worker = kept.workers()[0].subagent();
    assert_eq!(worker.status, SubagentStatus::Finished);
    assert_eq!(
        thread.worker(worker.id).unwrap().subagent().status,
        worker.status
    );

    // It has ended, so the main agent takes what is sent to it.
    let late = NewMessage::new("Thank you. Answer with the word Done alone.").unwrap();
    let told = say(&mut thread, on, id, &late.to(Some(worker.id)));
    let redirected = Update::Redirected {
        agent: worker.id,
        status: SubagentStatus::Finished,
    };
    assert_eq!(told[0], redirected);
    assert_eq!(shown(&thread), shown(&read()));
}
