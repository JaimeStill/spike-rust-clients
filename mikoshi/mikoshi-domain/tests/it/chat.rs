//! Sessions: what is sent, what comes back, and what an answer tells.

use native_fixture::server::once;
use std::net::TcpStream;
use std::sync::mpsc::channel;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::support::chat::{id, message, share};
use crate::support::{PDF, ROOT, SHARE, Service, TOUR, item, page, problem, wait_for_close};
use mikoshi_domain::chat::answer::{AnswerStream, Ending, Reason, Update};
use mikoshi_domain::chat::thread::{Thread, Told};
use mikoshi_domain::chat::turn::{Author, Part};
use mikoshi_domain::chat::{
    Decided, Decision, Lasts, NewMessage, NoRule, Pending, Reply, Said, Session, SessionName,
    Sessions, Sought,
};
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::hidden::marked;
use mikoshi_domain::id::{ContextId, SubagentId};
use mikoshi_domain::operation::Operation;
use mikoshi_domain::rules::{Effect, NewRule, Tool};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::chat::{
    AGENT, Held, OTHER, SESSION, TIME, answered, asked, by, called, child, child_transcript,
    committed, conversation, delta, interactions, numbered, pending, queued, reported, result,
    returned, session, started, took, transcript, turn,
};
use mikoshi_fixture::server::{SOON, end, event, open_events, respond, send};
use mikoshi_fixture::sessions::Kept;
use mikoshi_fixture::store::Store;
use native_core::error::Error as ServiceError;
use native_core::page::{At, PageRequest};
use native_core::request::Access;
use native_http::client::Options;

/// Every update of an answer that `script` writes.
fn updates(script: fn(&mut TcpStream)) -> Vec<Update> {
    let service = Service::handled(move |_, stream| script(stream));
    service.wait(async {
        let mut answer = asked_of(&service).await;
        let mut updates = Vec::new();
        while let Some(update) = answer.next().await {
            updates.push(update);
        }
        updates
    })
}

async fn asked_of(service: &Service) -> AnswerStream {
    let sessions = Sessions::new(service.client());
    match sessions.send(share(), id(), &message("hi"), &once()).await {
        Ok(Reply::Answer(answer)) => answer,
        other => panic!("{other:?}"),
    }
}

/// Two that nothing named, of one day, are told apart.
#[test]
fn a_session_is_called_by_its_name_or_else_when_it_was_made() {
    let made = |name: Option<&str>, at: &str| {
        let own = session(SESSION).replace(TIME, at);
        Session {
            name: name.map(str::to_owned),
            ..serde_json::from_str(&own).unwrap()
        }
    };
    let (noon, later) = ("2026-12-26T12:00:00Z", "2026-12-26T16:03:28Z");
    let kolkata = Zone::named("Asia/Kolkata").unwrap();
    for (name, at, zone, called) in [
        (
            None,
            noon,
            &Zone::UTC,
            "Chat of Dec 26, 2026, 12:00\u{a0}PM",
        ),
        (
            None,
            later,
            &Zone::UTC,
            "Chat of Dec 26, 2026, 4:03\u{a0}PM",
        ),
        (None, later, &kolkata, "Chat of Dec 26, 2026, 9:33\u{a0}PM"),
        (Some("Tapes"), later, &Zone::UTC, "Tapes"),
        // What turns the text after it is marked, as in every other name.
        (
            Some("a\u{202e}b"),
            later,
            &Zone::UTC,
            marked("a\u{202e}b").as_str(),
        ),
    ] {
        assert_eq!(made(name, at).called(zone), called);
    }
    assert_ne!(marked("a\u{202e}b"), "a\u{202e}b");
}

#[test]
fn a_session_is_read_with_everything_in_it() {
    let held = Held {
        turns: vec![turn(
            1,
            &[
                asked("who?"),
                r#"{"type":"reasoning","summary":[{"type":"summary_text","text":"hm"}]}"#.into(),
                answered("a ghost [h1]"),
                called("call-1", "search", r#"{"query":"ghost"}"#),
                returned("call-1", r#"{"hits":[]}"#),
                r#"{"type":"function_call_output","call_id":"c","output":[{"type":"input_text","text":"x"}]}"#.into(),
                format!(r#"{{"type":"subagent_result","subagent_id":"{AGENT}","target":"{TOUR}","name":"Survey","status":"finished","item_id":"{PDF}","content":"it is"}}"#),
                format!(r#"{{"type":"message","role":"user","content":[{{"type":"input_text","text":"late"}}],"to":"{AGENT}"}}"#),
                r#"{"type":"message","role":"user","content":[{"type":"input_text","text":"see"},{"type":"input_image"}]}"#.into(),
                r#"{"type":"hologram"}"#.into(),
            ],
        )],
        queued: vec![queued(&numbered(1), "wait")],
        pending: vec![
            pending(&numbered(2), "call-2", "start_subagent", &format!(r#"{{"target":"{TOUR}"}}"#)),
            pending(&numbered(3), "call-1/call-9", "list", "{}")
                .replace(r#""{}"}"#, r#""{}","decision":"approve"}"#),
        ],
        children: vec![child(AGENT, "call-1", TOUR, "paused")],
    };
    let service = Service::answering([(200, transcript(SESSION, &held))]);
    let read = service
        .wait(Sessions::new(service.client()).find(share(), id()))
        .unwrap();
    assert_eq!(
        service.line(),
        format!("GET /api/contexts/{SHARE}/sessions/{SESSION}")
    );
    let turn = read.turns[0].as_ref().unwrap();
    let shown: Vec<String> = turn
        .parts
        .iter()
        .map(|part| match part.as_ref().unwrap() {
            Part::Said { by, text, to, .. } => format!("{} {text} {}", by.as_str(), to.is_some()),
            Part::Called(call) => format!("{} {} {}", call.id, call.name, call.arguments),
            Part::Returned { call, output } => format!("{call} {output}"),
            Part::Thought(text) => text.clone(),
            Part::Reported(outcome) => outcome.content.clone().unwrap(),
            Part::Unknown(kind) => format!("unknown {kind}"),
        })
        .collect();
    assert_eq!(
        shown,
        [
            "user who? false",
            "hm",
            "assistant a ghost [h1] false",
            r#"call-1 search {"query":"ghost"}"#,
            r#"call-1 {"hits":[]}"#,
            r#"c [{"type":"input_text","text":"x"}]"#,
            "it is",
            "user late true",
            "user see\n\n[input_image] false",
            "unknown hologram",
        ]
    );
    let [first, second] = &read.pending[..] else {
        panic!("{:?}", read.pending);
    };
    let (first, second) = (first.as_ref().unwrap(), second.as_ref().unwrap());
    let tool = |name: &str, key: Option<&str>| Tool {
        name: name.to_owned(),
        default: Effect::Ask,
        key: key.map(str::to_owned),
    };
    let rule = |tool: &str, only: Option<(&str, &str)>| NewRule {
        tool: tool.to_owned(),
        only: only.map(|(key, value)| (key.to_owned(), vec![value.to_owned()])),
        effect: Effect::Allow,
    };
    let start = tool("start_subagent", Some("target"));
    let on_target = rule("start_subagent", Some(("target", TOUR)));
    assert_eq!(first.always(&start), Ok(on_target));
    let keyless = tool("start_subagent", None);
    assert_eq!(first.always(&keyless), Ok(rule("start_subagent", None)));
    assert_eq!(second.always(&tool("list", None)), Ok(rule("list", None)));
    let keyed = tool("list", Some("target"));
    let none = NoRule::NoValue("target".to_owned());
    assert_eq!(second.always(&keyed), Err(none));
    let thread = Thread::new(read);
    let asks: Vec<&str> = thread.asks().map(|it| it.call.id.as_str()).collect();
    assert_eq!(asks, ["call-2"], "one that was decided isn't asked again");
    assert_eq!(thread.opening(), Some("who?"));
    let waits = Told {
        sure: 0,
        unclear: 1,
        is_all: true,
    };
    assert_eq!(thread.told(&message("wait")), waits);
}

#[test]
fn what_cannot_be_read_in_a_session_costs_its_own_place() {
    let held = Held {
        turns: vec![
            r#"{"seq":1,"items":3}"#.into(),
            turn(
                2,
                &[
                    r#"{"type":"function_call","call_id":"c"}"#.into(),
                    answered("on"),
                ],
            ),
            turn(3, &[]).replace(r#""citations":[]"#, r#""citations":[{"handle":"h1"}]"#),
        ],
        queued: vec![r#"{"id":"x"}"#.into(), queued(&numbered(1), "wait")],
        pending: vec![r#"{"call_id":"c"}"#.into()],
        children: vec![format!(r#"{{"id":"{AGENT}"}}"#)],
    };
    let service = Service::answering([(200, transcript(SESSION, &held))]);
    let read = service
        .wait(Sessions::new(service.client()).find(share(), id()))
        .unwrap();
    assert_eq!(read.turns[0].as_ref().unwrap_err().id, Some(1));
    let parts = &read.turns[1].as_ref().unwrap().parts;
    assert_eq!(parts[0].as_ref().unwrap_err().id.as_deref(), Some("c"));
    assert!(parts[1].is_ok());
    let cited = &read.turns[2].as_ref().unwrap().citations[0];
    assert_eq!(cited.as_ref().unwrap_err().id.as_deref(), Some("h1"));
    assert!(read.queued[0].is_err() && read.queued[1].is_ok());
    let thread = Thread::new(read);
    assert_eq!(thread.lane(None).unwrap().next_seq(), 4);
    assert_eq!(thread.unreadable()[0].id, Some(AGENT.parse().unwrap()));
    assert_eq!(thread.unreadable_asks().count(), 1);
}

/// Who is about to delete a session is to know of a call that waits, so one that can't be read counts too.
#[test]
fn a_session_waits_where_a_call_does_that_nobody_has_decided_or_that_cant_be_read() {
    let waiting = pending(&numbered(2), "call-9", "list", "{}");
    let decided = waiting.replace(r#""{}"}"#, r#""{}","decision":"approve"}"#);
    assert_ne!(decided, waiting);
    let cases = [
        (vec![], false),
        (vec![decided.clone()], false),
        (vec![decided, waiting], true),
        (vec![r#"{"call_id":"c"}"#.to_owned()], true),
    ];
    for (pending, waits) in cases {
        let held = Held {
            pending,
            ..Held::default()
        };
        let service = Service::answering([(200, transcript(SESSION, &held))]);
        let read = service.wait(Sessions::new(service.client()).find(share(), id()));
        assert_eq!(read.unwrap().waits(), waits, "{:?}", held.pending);
    }
}

#[test]
fn an_answer_tells_each_thing_it_does() {
    let heard = updates(|stream| {
        open_events(stream);
        let ask = pending(&numbered(2), "call-1/call-9", "list", "{}");
        for (name, data) in [
            ("message_started", took(&numbered(1), "hi")),
            ("text_delta", delta("caf\u{e9} \u{1f600}")),
            ("tool_call", called("call-1", "start_subagent", "{}")),
            ("subagent_started", started(AGENT, "call-1", TOUR)),
            ("tool_result", result("call-1", "start_subagent", "{}")),
            ("turn_committed", committed(Some(PDF))),
            ("text_delta", by(AGENT, &delta("deep"))),
            (
                "subagent_paused",
                by(AGENT, &interactions(std::slice::from_ref(&ask))),
            ),
            ("subagent_finished", by(AGENT, r#"{"status":"vanished"}"#)),
            ("message_redirected", by(AGENT, r#"{"status":"failed"}"#)),
            ("interaction_required", interactions(&[ask])),
        ] {
            event(stream, name, &data);
        }
        end(stream);
    });
    let names: Vec<String> = heard.iter().map(|it| format!("{it:?}")).collect();
    let starts = [
        "Took",
        "Text",
        "Called",
        "Started",
        "Returned",
        "Committed",
        "Text",
        "Paused",
        "Finished",
        "Redirected",
        "Ended(Asks",
    ];
    assert_eq!(heard.len(), starts.len(), "{heard:#?}");
    for (name, start) in std::iter::zip(&names, starts) {
        assert!(name.starts_with(start), "{name} isn't {start}");
    }
    let agent = AGENT.parse().unwrap();
    assert_eq!(
        heard[6],
        Update::Text {
            agent: Some(agent),
            delta: "deep".into()
        }
    );
    let mut thread = Thread::started(serde_json::from_str(&session(SESSION)).unwrap());
    for update in heard {
        if matches!(update, Update::Finished { .. }) {
            let worker = thread.worker(agent).unwrap();
            let waits: Vec<_> = worker.waits_with().map(|it| it.call.id.as_str()).collect();
            assert_eq!(waits, ["call-1/call-9"]);
            assert_eq!(thread.asks().count(), 0, "not while the answer goes on");
        }
        thread.take(update);
    }
    assert_eq!(thread.asks().count(), 1);
    assert_eq!(thread.lane(None).unwrap().citations()[0].handle, "h1");
}

#[test]
fn an_update_that_is_damaged_or_unknown_never_hides_the_next() {
    let heard = updates(|stream| {
        open_events(stream);
        event(stream, "text_delta", "not json");
        event(stream, "text_delta", r#"{"delta":4}"#);
        event(stream, "aura_shift", "{}");
        event(
            stream,
            "turn_committed",
            r#"{"citations":[{"handle":"h1"},3]}"#,
        );
        event(stream, "text_delta", &delta("still here"));
        event(stream, "done", "not json");
        event(stream, "text_delta", &delta("too late"));
        end(stream);
    });
    for (update, name) in heard.iter().zip(["text_delta", "text_delta", "aura_shift"]) {
        assert!(
            matches!(update, Update::Unreadable(it) if it.id.as_deref() == Some(name)),
            "{update:?}"
        );
    }
    assert!(matches!(&heard[3], Update::Committed { citations, .. } if citations.len() == 2));
    assert!(matches!(&heard[4], Update::Text { delta, .. } if delta == "still here"));
    assert_eq!(heard[5..], [Update::Ended(Ending::Done)]);
}

#[test]
fn an_answer_always_ends_once_and_says_how() {
    let last = |script| updates(script).pop().unwrap();
    let failed = last(|stream| {
        open_events(stream);
        event(stream, "error", r#"{"reason":"max_calls","message":"m"}"#);
        end(stream);
    });
    let message = "m".to_owned();
    let reason = Reason::MaxCalls;
    assert_eq!(failed, Update::Ended(Ending::Failed { reason, message }));
    let closed = last(|stream| {
        open_events(stream);
        event(stream, "text_delta", &delta("a"));
        end(stream);
    });
    assert_eq!(closed, Update::Ended(Ending::Cut(None)));
    let broken = last(|stream| {
        open_events(stream);
        event(stream, "text_delta", &delta("a"));
        send(stream, "event: text_delta\ndata: {\"del");
    });
    assert!(
        matches!(
            broken,
            Update::Ended(Ending::Cut(Some(Error::Service(ServiceError::Network(_)))))
        ),
        "{broken:?}"
    );
    let unreadable = last(|stream| {
        open_events(stream);
        event(stream, "interaction_required", "[]");
    });
    assert!(
        matches!(
            unreadable,
            Update::Ended(Ending::Cut(Some(Error::Service(
                ServiceError::Decode { .. }
            ))))
        ),
        "{unreadable:?}"
    );
}

#[test]
fn a_silent_answer_and_one_event_too_large_both_end_it() {
    let options = |idle, limit| Options {
        idle_timeout: Duration::from_millis(idle),
        event_limit: limit,
        ..Options::default()
    };
    for (idle, limit, expected) in [
        (50, 1 << 20, ServiceError::Timeout),
        (5000, 64, ServiceError::TooLarge { limit: 64 }),
    ] {
        let service = Service::handled(|_, stream| {
            open_events(stream);
            event(stream, "text_delta", &delta("a"));
            std::thread::sleep(Duration::from_millis(100));
            event(stream, "text_delta", &delta(&"b".repeat(100)));
            wait_for_close(stream);
        });
        let sessions = Sessions::new(service.client_with(Access::ReadWrite, options(idle, limit)));
        service.wait(async {
            let sent = sessions.send(share(), id(), &message("hi"), &once()).await;
            let Ok(Reply::Answer(mut answer)) = sent else {
                panic!("{sent:?}");
            };
            assert!(matches!(answer.next().await, Some(Update::Text { .. })));
            let ended = Update::Ended(Ending::Cut(Some(expected.into())));
            assert_eq!(answer.next().await, Some(ended));
            assert_eq!(answer.next().await, None);
        });
    }
}

#[test]
fn dropping_an_answer_closes_its_connection() {
    let (closed, closes) = channel();
    let closed = Mutex::new(closed);
    let service = Service::handled(move |_, stream| {
        open_events(stream);
        event(stream, "text_delta", &delta("a"));
        wait_for_close(stream);
        _ = closed.lock().unwrap().send(());
    });
    service.wait(async {
        let mut answer = asked_of(&service).await;
        assert!(matches!(answer.next().await, Some(Update::Text { .. })));
        assert!(closes.try_recv().is_err());
        drop(answer);
    });
    assert_eq!(closes.recv_timeout(SOON), Ok(()));
}

#[test]
fn a_message_is_sent_as_written_once_and_may_have_to_wait() {
    static WAITS: OnceLock<String> = OnceLock::new();
    let waits = WAITS.get_or_init(|| queued(&numbered(1), " two\nlines "));
    let service = Service::handled(move |_, stream| respond(stream, 202, waits));
    let sessions = Sessions::new(service.client());
    let agent = Some(AGENT.parse().unwrap());
    let sent = message(" two\nlines ").to(agent).interrupting();
    let reply = service.wait(sessions.send(share(), id(), &sent, &once()));
    let Ok(Reply::Queued(waiting)) = reply else {
        panic!("{reply:?}");
    };
    assert_eq!(waiting.text, " two\nlines ");
    let received = service.received();
    assert_eq!(
        received.line,
        format!("POST /api/contexts/{SHARE}/sessions/{SESSION}/messages")
    );
    assert_eq!(
        received.body,
        format!(r#"{{"text":" two\nlines ","interrupt":true,"to":"{AGENT}"}}"#)
    );
    assert!(service.is_done());
    for blank in ["", " \n\t"] {
        assert!(matches!(NewMessage::new(blank), Err(Error::Invalid(_))));
    }
}

#[test]
fn a_send_with_no_answer_is_not_sent_again() {
    let service = Service::handled(|_, _| {});
    let sessions = Sessions::new(service.client());
    let sent = service.wait(sessions.send(share(), id(), &message("hi"), &once()));
    assert!(matches!(
        sent,
        Err(Error::Service(ServiceError::Network(_)))
    ));
    service.received();
    assert!(service.is_quiet());
}

#[test]
fn decisions_are_sent_all_at_once_in_the_services_words() {
    let service = Service::handled(|_, stream| {
        open_events(stream);
        event(stream, "done", "{}");
        end(stream);
    });
    let call = |id: &str| serde_json::from_str(&format!("{id:?}")).unwrap();
    let approve = |always| Decision::Approve { always };
    let deny = |note: &str| Decision::Deny { note: note.into() };
    let decisions: Vec<Decided> = [
        ("a", approve(false)),
        ("b/c", approve(true)),
        ("d", deny("no")),
        ("e", deny("  ")),
    ]
    .map(|(id, decision)| Decided {
        ask: numbered(1).parse().unwrap(),
        call: call(id),
        decision,
    })
    .into();
    service.wait(async {
        let sessions = Sessions::new(service.client());
        let mut answer = sessions
            .decide(share(), id(), &decisions, &once())
            .await
            .unwrap();
        assert_eq!(answer.next().await, Some(Update::Ended(Ending::Done)));
        assert_eq!(answer.next().await, None);
    });
    assert_eq!(
        service.received().body,
        r#"{"decisions":[{"call_id":"a","decision":"approve"},{"call_id":"b/c","decision":"approve","always":true},{"call_id":"d","decision":"deny","note":"no"},{"call_id":"e","decision":"deny"}]}"#
    );
}

#[test]
fn sessions_are_listed_made_saved_and_their_answers_kept() {
    let service = Service::answering([
        (200, page(&[session(SESSION), r#"{"id":4}"#.into()])),
        (201, session(SESSION)),
        (204, String::new()),
        (204, String::new()),
        (201, item(PDF, "answer-2.md")),
        (
            200,
            child_transcript(
                &child(AGENT, "call-1", TOUR, "finished"),
                &[turn(1, &[answered("x")])],
            ),
        ),
        problem(404, "the session does not exist", ""),
    ]);
    let sessions = Sessions::new(service.client());
    service.wait(async {
        let page = sessions.page(share(), &PageRequest::default()).await;
        let page = page.unwrap();
        assert!(page.items[0].is_ok() && page.items[1].is_err());
        assert_eq!(sessions.create(share(), &once()).await.unwrap().id, id());
        sessions
            .set_saved(share(), id(), true, &once())
            .await
            .unwrap();
        sessions
            .set_saved(share(), id(), false, &once())
            .await
            .unwrap();
        let saved = sessions
            .save_answer(share(), id(), 2, None, &once())
            .await
            .unwrap();
        assert_eq!(saved.name, "answer-2.md");
        let agent = AGENT.parse().unwrap();
        let read = sessions.subagent(share(), id(), agent).await.unwrap();
        assert!(read.subagent.status.is_ended());
        let Part::Said { by, .. } = read.turns[0].as_ref().unwrap().parts[0].as_ref().unwrap()
        else {
            panic!("{read:?}");
        };
        assert_eq!(*by, Author::Agent);
        assert!(sessions.find(share(), id()).await.unwrap_err().is_gone());
    });
    let base = format!("/api/contexts/{SHARE}/sessions");
    let lines: Vec<String> = service.arrived().into_iter().map(|it| it.line).collect();
    assert_eq!(
        lines,
        [
            format!("GET {base}"),
            format!("POST {base}"),
            format!("PUT {base}/{SESSION}/saved"),
            format!("DELETE {base}/{SESSION}/saved"),
            format!("POST {base}/{SESSION}/analyses"),
            format!("GET {base}/{SESSION}/children/{AGENT}"),
            format!("GET {base}/{SESSION}"),
        ]
    );
}

/// Which agent's a call is, by what of the session was read.
#[test]
fn a_call_that_waits_is_of_the_agent_whose_turns_hold_it() {
    let agent = |number| numbered(number).parse::<SubagentId>().unwrap();
    let main = |calls: &[&str]| {
        let calls: Vec<_> = calls.iter().map(|id| called(id, "list", "{}")).collect();
        turn(1, &calls)
    };
    let thread = |turns: Vec<String>, waits: &[&str]| {
        let held = Held {
            turns,
            pending: (30..)
                .zip(waits)
                .map(|(at, id)| pending(&numbered(at), id, "list", "{}"))
                .collect(),
            children: vec![
                child(&numbered(20), "call-5", TOUR, "paused"),
                child(&numbered(21), "call-5/x", TOUR, "paused"),
            ],
            ..Held::default()
        };
        Thread::new(serde_json::from_str(&transcript(SESSION, &held)).unwrap())
    };
    let read = |thread: &mut Thread, number: u32, start: &str, parts: &[String]| {
        let own = child(&numbered(number), start, TOUR, "paused");
        let own = child_transcript(&own, &[turn(1, parts)]);
        thread.fill(serde_json::from_str(&own).unwrap());
    };
    let whose = |thread: &Thread| {
        let ask = thread.asks().next().unwrap();
        thread.asker(ask).map(|it| it.agent)
    };
    // The main agent's own, named as another's.
    let own = thread(vec![main(&["call-5/x/y"])], &["call-5/x/y"]);
    assert_eq!(whose(&own), Some(None));
    assert_eq!(own.askers_to_read(), []);
    let context = own.asker(own.asks().next().unwrap()).unwrap().context;
    assert_eq!(context, own.session().context);
    // One that has its output waits no more, so a new one of that name is another agent's.
    let answered = main(&["call-5/x/y"]).replace(
        "}],\"created_at\"",
        &format!("}},{}],\"created_at\"", returned("call-5/x/y", "{}")),
    );
    let mut nested = thread(vec![answered], &["call-5/x/y"]);
    assert_eq!(whose(&nested), None);
    // Both sub-agents could have made it, so both are read.
    assert_eq!(nested.askers_to_read(), [agent(20), agent(21)]);
    read(&mut nested, 21, "call-5/x", &[called("y", "list", "{}")]);
    assert_eq!(whose(&nested), None, "the other isn't read yet");
    let mut both = nested.clone();
    read(&mut nested, 20, "call-5", &[called("z", "list", "{}")]);
    assert_eq!(whose(&nested), Some(Some(agent(21))));
    assert_eq!(nested.askers_to_read(), []);
    read(&mut both, 20, "call-5", &[called("x/y", "list", "{}")]);
    assert_eq!(whose(&both), None, "both made one");
    // A turn that can't be read may hold it.
    let damaged = r#"{"seq":1,"items":3}"#.to_owned();
    let mut hidden = thread(vec![damaged], &["call-5/z"]);
    read(&mut hidden, 20, "call-5", &[called("z", "list", "{}")]);
    assert_eq!(whose(&hidden), None);
    // A name that waits twice says nothing of either.
    let twice = thread(vec![main(&["call-6"])], &["call-6", "call-6"]);
    assert_eq!(whose(&twice), None);
}

/// What an answer said before it was cut off isn't kept, so a result in it is none: the call waits as before.
#[test]
fn a_result_that_was_cut_off_answers_no_call() {
    let held = Held {
        turns: vec![turn(1, &[called("call-6", "list", "{}")])],
        pending: vec![pending(&numbered(31), "call-6", "list", "{}")],
        ..Held::default()
    };
    let read = || serde_json::from_str(&transcript(SESSION, &held)).unwrap();
    let mut thread = Thread::new(read());
    thread.goes_on();
    thread.take(Update::Returned {
        agent: None,
        call: serde_json::from_str("\"call-6\"").unwrap(),
        output: "{}".to_owned(),
    });
    thread.cut();
    thread.renew(read());
    let ask = thread.asks().next().unwrap();
    let asker = thread.asker(ask).map(|it| it.agent);
    assert_eq!(asker, Some(None));
    assert!(thread.lane(None).unwrap().is_cut(), "its words still show");
}

/// The value of a tool's key is what the service would read, whose rule goes by it.
#[test]
fn a_call_s_values_are_read_as_the_service_reads_them() {
    let tool = |key: Option<&str>| Tool {
        name: "list".to_owned(),
        default: Effect::Ask,
        key: key.map(str::to_owned),
    };
    let ask = |given: &str| -> Pending {
        serde_json::from_str(&pending(&numbered(2), "c", "list", given)).unwrap()
    };
    for (given, value) in [
        (r#"{"page": "two  words"}"#, "two  words"),
        (r#"{"page": "caf\u00e9"}"#, "caf\u{e9}"),
        (r#"{"page": 2.0}"#, "2.0"),
        (
            "{\"page\": [ 1,\n {\"a b\" : \" \\u00e9 \\\" \"} ]}",
            "[1,{\"a b\":\" \\u00e9 \\\" \"}]",
        ),
        (
            r#"{"page": [{"a": 1}, {"a": 1}, ["a", "a"]]}"#,
            r#"[{"a":1},{"a":1},["a","a"]]"#,
        ),
    ] {
        let rule = ask(given).always(&tool(Some("page"))).unwrap();
        let only = Some(("page".to_owned(), vec![value.to_owned()]));
        assert_eq!(rule.only, only, "{given}");
        assert_eq!(ask(given).twice(), None);
    }
    // The service reads no value of arguments in which a key stands twice, wherever that is and however it is written.
    let other = numbered(9);
    for (given, key) in [
        (
            format!(r#"{{"target":"{TOUR}","target":"{other}"}}"#),
            "target",
        ),
        (
            format!(r#"{{"target":"{TOUR}","t\u0061rget":1}}"#),
            "target",
        ),
        (
            format!(r#"{{"target":"{TOUR}","in":[{{"a":1,"b":{{}},"a":2}}]}}"#),
            "a",
        ),
    ] {
        let ask = ask(&given);
        assert_eq!((ask.twice(), ask.target()), (Some(key), None), "{given}");
        let twice = Err(NoRule::Twice(key.to_owned()));
        assert_eq!(ask.always(&tool(Some("target"))), twice);
        assert!(ask.always(&tool(None)).is_ok(), "it reads none for it");
    }
    assert_eq!(
        ask("{} {}").always(&tool(Some("a"))),
        Err(NoRule::NoValue("a".to_owned()))
    );
}

#[test]
fn a_session_says_what_it_is_called_and_how_long_it_lasts() {
    let read = |json: String| -> Session { serde_json::from_str(&json).unwrap() };
    let new = read(session(SESSION));
    assert_eq!((new.name, new.lasts), (None, Lasts::UntilDeleted));
    let named = session(SESSION).replace(r#""name":null"#, r#""name":"Ghosts""#);
    assert_eq!(read(named).name.as_deref(), Some("Ghosts"));
    let dated = format!(r#""expires_at":"{TIME}""#);
    let dated = session(SESSION).replace(r#""expires_at":null"#, &dated);
    assert_eq!(read(dated).lasts, Lasts::Until(TIME.parse().unwrap()));
    let old = session(SESSION).replace(r#""name":null,"#, "");
    let old = read(old.replace(r#","expires_at":null"#, ""));
    assert_eq!((old.name, old.lasts), (None, Lasts::Unsaid));
}

#[test]
fn the_sessions_of_every_context_are_read_with_where_they_are() {
    let path = [(ROOT, "root"), (SHARE, "share")];
    let whole = conversation(&session(SESSION), &path, true);
    // Without what the list is for, a row is damaged, and says which it is.
    let bare = session(OTHER);
    let body = page(&[whole, bare]).replace(r#""more":false"#, r#""more":true,"next":"n""#);
    let service = Service::answering([(200, body), (200, page(&[]))]);
    let sessions = Sessions::new(service.client());
    service.wait(async {
        let first = PageRequest::default();
        let read = sessions.all(&Sought::default(), &first).await.unwrap();
        let [whole, bare] = &read.items[..] else {
            panic!("{read:?}");
        };
        let whole = whole.as_ref().unwrap();
        assert_eq!((whole.session.id, whole.needs_decision), (id(), true));
        let names: Vec<_> = whole.path.iter().map(|it| &*it.name).collect();
        assert_eq!(names, ["root", "share"]);
        assert_eq!(whole.path[1].id, share());
        assert_eq!(bare.as_ref().unwrap_err().id, Some(OTHER.parse().unwrap()));
        let next = first.following(&read).unwrap().unwrap();
        assert!(
            sessions
                .all(&Sought::default(), &next)
                .await
                .unwrap()
                .items
                .is_empty()
        );
    });
    assert_eq!(service.line(), "GET /api/sessions");
    assert_eq!(service.line(), "GET /api/sessions?cursor=n");
}

/// The service tells what it doesn't know of a request from what isn't there, and so does the client.
#[test]
fn sessions_are_looked_for_by_words_and_a_context() {
    let service = Service::answering([
        (200, page(&[])),
        (200, page(&[])),
        problem(400, "sessions take no filter", ""),
        problem(400, "query: cursor is malformed", ""),
        problem(404, "the context does not exist", ""),
        problem(400, "query size=0", ""),
    ]);
    let sessions = Sessions::new(service.client());
    let first = PageRequest::default();
    let next = PageRequest {
        at: At::After("n".to_owned()),
        size: None,
    };
    let sought = Sought::new(" Old\n\t100%  &\0 ", Some(share())).unwrap();
    service.wait(async {
        sessions.all(&sought, &first).await.unwrap();
        let all = Sought::new(" \n ", Some(ContextId::ROOT)).unwrap();
        assert!(all.is_all() && !sought.is_all());
        sessions.all(&all, &first).await.unwrap();
        let lacks = Err(Error::Lacks(Lack::FindConversations));
        assert_eq!(sessions.all(&sought, &first).await, lacks);
        let mut others = Vec::new();
        for (sought, page) in [(&sought, &next), (&sought, &first), (&all, &first)] {
            others.push(sessions.all(sought, page).await.unwrap_err());
        }
        assert!(!others.contains(&Error::Lacks(Lack::FindConversations)));
        let gone: Vec<_> = others.iter().map(Error::is_gone).collect();
        assert_eq!(gone, [false, true, false]);
    });
    let line = format!("GET /api/sessions?context={SHARE}&q=Old%20100%25%20%26");
    assert_eq!(service.line(), line);
    assert_eq!(service.line(), "GET /api/sessions");
}

/// A turn as the service finds it, by its passage as it wrote that.
fn found(passage: &str) -> String {
    let passage = serde_json::Value::from(passage).to_string();
    format!(
        r#"{{"said_at":"{TIME}","session_id":"{SESSION}","seq":3,"context_id":"{SHARE}","name":null,"path":[{{"id":"{ROOT}","name":"root"}},{{"id":"{SHARE}","name":"share"}}],"role":"assistant","passage":{passage}}}"#
    )
}

#[test]
fn what_was_said_is_looked_for_by_words_and_a_context() {
    let whole = found("the **pier**");
    let damaged = whole.replace(r#""seq":3,"context_id""#, r#""seq":2,"was_in""#);
    let newer = whole
        .replace("assistant", "narrator")
        .replace(r#""name":null,"#, "");
    let body = page(&[whole, damaged, newer]);
    let more = body.replace(r#""more":false"#, r#""more":true,"next":"n""#);
    let service = Service::answering([
        (200, more),
        (200, page(&[])),
        problem(404, "", ""),
        problem(404, "the context does not exist", ""),
        problem(504, "the search took too long and was ended", ""),
        problem(400, "query: cursor is malformed", ""),
    ]);
    let sessions = Sessions::new(service.client());
    let first = PageRequest::default();
    let sought = Sought::new(" the  pier ", Some(share())).unwrap();
    service.wait(async {
        let read = sessions.said(&sought, &first).await.unwrap();
        let [whole, damaged, newer] = &read.items[..] else {
            panic!("{read:?}");
        };
        let whole = whole.as_ref().unwrap();
        assert_eq!(
            (whole.id.session, whole.context, whole.id.seq),
            (id(), share(), 3)
        );
        assert_eq!((&whole.by, &whole.name), (&Author::Agent, &None));
        assert_eq!(
            (&*whole.passage, &*whole.path[1].name),
            ("the pier", "share")
        );
        let own = damaged.as_ref().unwrap_err().id.unwrap();
        assert_eq!((own.session, own.seq), (id(), 2), "one of several");
        assert!(matches!(newer.as_ref().unwrap().by, Author::Unknown(_)));
        let next = first.following(&read).unwrap().unwrap();
        assert_eq!(sessions.said(&sought, &next).await.unwrap().items, []);

        let lacks = Err(Error::Lacks(Lack::FindSaid));
        assert_eq!(sessions.said(&sought, &first).await, lacks);
        let gone = sessions.said(&sought, &first).await.unwrap_err();
        let slow = sessions.said(&sought, &first).await.unwrap_err();
        let refused = sessions.said(&sought, &next).await.unwrap_err();
        let kinds = [&gone, &slow, &refused].map(|it| (it.is_gone(), it.took_too_long()));
        assert_eq!(kinds, [(true, false), (false, true), (false, false)]);
        // Nothing is sent for these, or the script would have no answer left.
        for (words, context) in [("", Some(share())), ("a \u{795e} \u{e9}", None)] {
            let short = Sought::new(words, context).unwrap();
            let refused = sessions.said(&short, &first).await;
            assert!(matches!(refused, Err(Error::Invalid(_))), "{refused:?}");
        }
    });
    let line = format!("GET /api/sessions/said?context={SHARE}&q=the%20pier");
    assert_eq!(service.line(), line);
    assert_eq!(service.line(), format!("{line}&cursor=n"));
}

/// The words a person typed, and what the service cut out of a message around them.
#[test]
fn a_passage_reads_as_what_was_said_does() {
    for (sent, shown) in [
        (
            "a plain question, 5 * 3 - 2?",
            "a plain question, 5 * 3 - 2?",
        ),
        (
            "For **seven** [years](https://a.b/c_d).",
            "For seven years.",
        ),
        (
            "The duty [h1] and the fee [ h2 , h13 ].",
            "The duty and the fee.",
        ),
        (
            "see [here] and [h1x], [hall]",
            "see [here] and [h1x], [hall]",
        ),
        (
            "## Dues ### Old ones ```rust let a = `b`; ``` end",
            "Dues Old ones let a = b; end",
        ),
        (
            "| Port | Fee | |---|:-:| | Kiel | 3 | --- after",
            "Port Fee Kiel 3 after",
        ),
        ("`__init__` and __all__", "__init__ and all"),
        // Halves, as a cut leaves them.
        (
            "\u{2026}bold** text and **more\u{2026}",
            "\u{2026}bold text and more\u{2026}",
        ),
        (
            "\u{2026}code` and `let a\u{2026}",
            "\u{2026}code and let a\u{2026}",
        ),
        (
            "\u{2026}h2, h3] text [h4, h\u{2026}",
            "\u{2026}text\u{2026}",
        ),
        ("\u{2026}h2] text [h4,\u{2026}", "\u{2026}text\u{2026}"),
        (
            "\u{2026}years](https://a.b) at [the pier](https://a\u{2026}",
            "\u{2026}years at the pier\u{2026}",
        ),
        (
            "\u{2026}at [the pier\u{2026}",
            "\u{2026}at the pier\u{2026}",
        ),
        (
            "\u{2026}**whole** and `whole`\u{2026}",
            "\u{2026}whole and whole\u{2026}",
        ),
        // A message that wasn't cut has no halves: these are a person's own.
        ("open [ and ** and a`", "open [ and ** and a`"),
        ("\u{2026}", "\u{2026}"),
        ("", ""),
    ] {
        let said: Said = serde_json::from_str(&found(sent)).unwrap();
        assert_eq!(said.passage, shown, "{sent}");
    }
    // More than any service that keeps its word sends.
    let said: Said = serde_json::from_str(&found(&"[ ".repeat(1_000_000))).unwrap();
    assert!(said.passage.chars().count() <= 1_001 && said.passage.ends_with('\u{2026}'));
}

#[test]
fn the_words_that_were_looked_for_are_marked_where_they_stand() {
    let marked = |words: &str, text: &str| {
        let mut shown = text.to_owned();
        let sought = Sought::new(words, None).unwrap();
        for place in sought.places_in(text).into_iter().rev() {
            shown.insert(place.end, '>');
            shown.insert(place.start, '<');
        }
        shown
    };
    for (words, shown) in [
        ("pier NOON", "At <noon> by the <pier>, the <Pier>s."),
        ("pier a", "a <pier>"),
        ("harbor bor or", "the <harbor>, <or> so"),
        ("har bor", "the <harbor>"),
        (
            "\u{5e7d}\u{970a}",
            "\u{53e4}\u{3044}<\u{5e7d}\u{970a}>\u{5c4b}",
        ),
        ("", "nothing"),
    ] {
        let plain = shown.replace(['<', '>'], "");
        assert_eq!(marked(words, &plain), shown, "{words}");
    }
}

/// The stand-in finds what the service does, as far as the state's tests rest on it.
#[test]
fn the_stand_in_finds_what_was_said_the_latest_first_and_cuts_it() {
    let store = Store::new(2, |it| it);
    let said = |seq, at: &str, items: &[String]| turn(seq, items).replace(TIME, at);
    let held = |turns: Vec<String>| Held {
        turns,
        ..Held::default()
    };
    let first = held(vec![
        said(
            1,
            "2026-12-19T10:00:00Z",
            &[asked("Where is the Pier?"), returned("c1", "pier")],
        ),
        said(
            2,
            "2026-12-19T12:00:00Z",
            &[answered("The pier\n is by the lake.")],
        ),
        said(3, "2026-12-19T13:00:00Z", &[returned("c1", "pier")]),
        said(
            4,
            "2026-12-19T14:00:00Z",
            &[
                reported(AGENT, TOUR, PDF, "survey"),
                asked("redirected").replace("}]}", &format!(r#"}}],"to":"{AGENT}"}}"#)),
                answered(&format!(
                    "{}quay {}",
                    "before ".repeat(50),
                    "after ".repeat(50)
                )),
            ],
        ),
    ]);
    let second = held(vec![said(1, "2026-12-19T11:00:00Z", &[asked("a pier")])]);
    {
        let mut sessions = store.sessions.lock().unwrap();
        sessions.all.push(Kept::new(SESSION, SHARE, first));
        sessions.all.push(Kept::new(OTHER, TOUR, second));
    }
    let service = store.clone().serve(|_, _| false);
    let sessions = Sessions::new(service.client());
    let look = |words: &str, context: Option<ContextId>| {
        let sought = Sought::new(words, context).unwrap();
        service.wait(async {
            let (mut found, mut page) = (Vec::new(), PageRequest::default());
            loop {
                let read = sessions.said(&sought, &page).await?;
                assert_eq!(read.total, None);
                let turns = read.items.iter().map(|it| it.as_ref().unwrap());
                found.extend(
                    turns.map(|it| (it.id.session.to_string(), it.id.seq, it.passage.clone())),
                );
                match page.following(&read).unwrap() {
                    Some(next) => page = next,
                    None => return Ok::<_, Error>(found),
                }
            }
        })
    };
    let answer = (SESSION.to_owned(), 2, "The pier is by the lake.".to_owned());
    let other = (OTHER.to_owned(), 1, "a pier".to_owned());
    let question = (SESSION.to_owned(), 1, "Where is the Pier?".to_owned());
    let all = vec![answer.clone(), other.clone(), question];
    assert_eq!(look("PIER", None).unwrap(), all);
    let tour = Some(TOUR.parse().unwrap());
    assert_eq!(look("pier", tour).unwrap(), [other]);
    assert_eq!(look("pier", Some(share())).unwrap(), all, "beneath it too");
    assert_eq!(look("lake pier", None).unwrap(), [answer]);
    let (_, _, cut) = &look("quay", None).unwrap()[0];
    let words = |it: &str, count| format!("{it} ").repeat(count);
    let shown = format!(
        "\u{2026}{}quay {}\u{2026}",
        words("before", 8),
        words("after", 22)
    );
    assert_eq!(*cut, shown.replace(" \u{2026}", "\u{2026}"));
    assert_eq!(look("redirected", None).unwrap().len(), 1);
    assert_eq!(look("survey", None).unwrap(), [], "a sub-agent's");
    let set = |change: fn(&mut mikoshi_fixture::sessions::Sessions)| {
        change(&mut store.sessions.lock().unwrap());
    };
    set(|it| it.is_slow = true);
    assert!(look("pier", None).unwrap_err().took_too_long());
    set(|it| it.finds_no_words = true);
    assert_eq!(look("pier", None), Err(Error::Lacks(Lack::FindSaid)));
}

#[test]
fn what_is_looked_for_is_as_long_as_the_service_takes() {
    let most = "é".repeat(200);
    assert_eq!(Sought::new(&most, None).unwrap().words(), most);
    assert!(Sought::new(&(most + "x"), None).is_err());
}

#[test]
fn a_session_is_renamed_and_deleted() {
    let named = session(SESSION).replace(r#""name":null"#, r#""name":"Old ghosts""#);
    let service = Service::answering([
        (200, named),
        (204, String::new()),
        problem(409, "another answer holds the session", ""),
        problem(404, "the session does not exist", ""),
    ]);
    let sessions = Sessions::new(service.client());
    let name = SessionName::new("  Old\n\t ghosts ").unwrap();
    service.wait(async {
        let renamed = sessions.rename(share(), id(), &name, &once()).await;
        assert_eq!(renamed.unwrap().name.as_deref(), Some("Old ghosts"));
        assert_eq!(sessions.delete(share(), id(), &once()).await, Ok(()));
        let busy = sessions.delete(share(), id(), &once()).await.unwrap_err();
        assert!(!busy.is_gone(), "{busy}");
        assert!(
            busy.to_string()
                .ends_with("another answer holds the session."),
            "{busy}"
        );
        let gone = sessions.delete(share(), id(), &once()).await.unwrap_err();
        assert!(Operation::DeleteSession.was_done(&gone), "{gone}");
    });
    let path = format!("/api/contexts/{SHARE}/sessions/{SESSION}");
    let put = service.received();
    assert_eq!(put.line, format!("PUT {path}"));
    assert_eq!(put.body, r#"{"name":"Old ghosts"}"#);
    assert_eq!(service.line(), format!("DELETE {path}"));
}

#[test]
fn a_session_name_is_what_the_service_takes() {
    for blank in ["", " \n\t "] {
        assert!(SessionName::new(blank).is_err(), "{blank:?}");
    }
    let most = "é".repeat(200);
    assert_eq!(SessionName::new(&most).unwrap().as_str(), most);
    let error = SessionName::new(&(most + "x")).unwrap_err();
    let told = "A name can have 200 characters at the most, and this has 201.";
    assert_eq!(error.to_string(), told);
}

/// An older service answers as `net/http` does for a path that it hasn't got, or has by other methods alone. That says nothing of
/// the session, so that nobody takes one for deleted.
#[test]
fn an_older_service_is_told_from_a_session_that_is_gone() {
    let service = Service::answering([
        problem(404, "", ""),
        problem(405, "", ""),
        problem(405, "", ""),
    ]);
    let sessions = Sessions::new(service.client());
    service.wait(async {
        let all = sessions
            .all(&Sought::default(), &PageRequest::default())
            .await;
        assert_eq!(all.unwrap_err(), Error::Lacks(Lack::Conversations));
        let name = SessionName::new("a").unwrap();
        let renamed = sessions.rename(share(), id(), &name, &once()).await;
        assert_eq!(renamed.unwrap_err(), Error::Lacks(Lack::RenameSession));
        let error = sessions.delete(share(), id(), &once()).await.unwrap_err();
        assert_eq!(error, Error::Lacks(Lack::DeleteSession));
        assert!(!error.is_gone() && !error.is_transient());
        assert!(!Operation::DeleteSession.was_done(&error));
    });
}

#[test]
fn a_read_only_client_renames_and_deletes_no_session() {
    let service = Service::answering([(204, "")]);
    let sessions = Sessions::new(service.client_with(Access::ReadOnly, Options::default()));
    let read_only = Error::Service(ServiceError::ReadOnly);
    let name = SessionName::new("a").unwrap();
    let renamed = service.wait(sessions.rename(share(), id(), &name, &once()));
    assert_eq!(renamed.unwrap_err(), read_only);
    let deleted = service.wait(sessions.delete(share(), id(), &once()));
    assert_eq!(deleted.unwrap_err(), read_only);
    assert!(service.is_done());
}
