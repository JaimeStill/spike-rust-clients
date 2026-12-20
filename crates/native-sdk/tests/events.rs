//! Event streams: one read as it arrives, and one followed across reconnects.

mod support;

use std::net::Shutdown;
use std::time::{Duration, Instant};

use native_sdk::client::{Options, Reply};
use native_sdk::error::Error;
use native_sdk::events::{Event, EventStream, Follow, Reconnect};
use native_sdk::problem::Problem;
use support::{
    SOON, Service, answer, end, json, open_events, problem, runtime, send, wait_for_close,
};

const QUICK: Reconnect = Reconnect {
    attempts: 3,
    delay: Duration::from_millis(10),
};

fn event(name: &str, data: &str, id: Option<&str>) -> Event {
    Event {
        name: name.into(),
        data: data.into(),
        id: id.map(str::to_owned),
    }
}

fn follow(service: &Service, after: Option<&str>) -> Follow {
    let query = [("start", "end")];
    let follow = service.client().follow(&["events"], &query, after, QUICK);
    follow.unwrap_or_else(|error| panic!("{error}"))
}

async fn ask(service: &Service) -> EventStream {
    let client = service.client();
    match client.post_for_events::<()>(&["messages"], "hello").await {
        Ok(Reply::Events(events)) => events,
        other => panic!("{other:?}"),
    }
}

fn refused(error: Error) -> Problem {
    match error {
        Error::Refused(problem) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn reads_an_answer_as_it_streams() {
    let service = Service::new(&[|stream| {
        open_events(stream);
        for piece in [
            &b"event: delta\nda"[..],
            b"ta: caf\xC3",
            b"\xA9 \xF0\x9F",
            b"\x98\x80\r",
            b"\ndata: two\r\n",
            b"\r\n: keepalive\n\n",
            b"data: last\n\ndata: cut short",
        ] {
            send(stream, piece);
            std::thread::sleep(Duration::from_millis(5));
        }
        end(stream);
    }]);
    runtime().block_on(async {
        let mut events = ask(&service).await;
        let first = event("delta", "café 😀\ntwo", None);
        assert_eq!(events.next().await, Ok(Some(first)));
        assert_eq!(
            events.next().await,
            Ok(Some(event("message", "last", None)))
        );
        assert_eq!(events.next().await, Ok(None));
        assert_eq!(events.next().await, Ok(None));
    });
    let request = service.received();
    assert_eq!(request.line, "POST /api/messages HTTP/1.1");
    assert_eq!(request.body, r#""hello""#);
    assert!(
        request
            .header("accept")
            .unwrap()
            .contains("text/event-stream")
    );
    assert!(service.is_quiet());
}

#[test]
fn an_event_arrives_before_the_stream_goes_on() {
    let service = Service::new(&[|stream| {
        open_events(stream);
        send(stream, "data: now\n\n");
        wait_for_close(stream);
    }]);
    runtime().block_on(async {
        let mut events = ask(&service).await;
        assert_eq!(events.next().await, Ok(Some(event("message", "now", None))));
    });
}

#[test]
fn a_post_may_be_answered_without_a_stream() {
    let service = Service::new(&[|stream| answer(stream, "202 Accepted", "application/json", "7")]);
    let client = service.client();
    let reply = runtime().block_on(client.post_for_events::<u32>(&["messages"], "hello"));
    assert!(matches!(reply, Ok(Reply::Answer(7))), "{reply:?}");
}

#[test]
fn an_answer_that_breaks_fails_and_is_not_asked_for_again() {
    let service = Service::new(&[|stream| {
        open_events(stream);
        send(stream, "data: a\n\n");
    }]);
    runtime().block_on(async {
        let mut events = ask(&service).await;
        assert!(events.next().await.unwrap().is_some());
        assert!(matches!(events.next().await, Err(Error::Network(_))));
    });
    service.received();
    assert!(service.is_quiet());
}

#[test]
fn dropping_an_answer_closes_its_connection() {
    let service = Service::new(&[|stream| {
        open_events(stream);
        send(stream, "data: a\n\n");
        wait_for_close(stream);
    }]);
    let runtime = runtime();
    let mut events = runtime.block_on(ask(&service));
    assert!(runtime.block_on(events.next()).is_ok());
    assert!(service.is_serving());
    drop(events);
    service.served();
}

#[test]
fn resumes_after_the_last_event_when_the_stream_breaks_or_ends() {
    let service = Service::new(&[
        |stream| {
            open_events(stream);
            send(
                stream,
                "id: 1:1:0:0\ndata: a\n\nid: 1:2:0:0\ndata: b\n\nid: 1:3:0:0\ndata: cut",
            );
            _ = stream.shutdown(Shutdown::Both);
        },
        |stream| {
            open_events(stream);
            send(stream, "id: 1:3:0:0\ndata: c\n\n");
            end(stream);
        },
        |stream| {
            open_events(stream);
            send(stream, "id: 1:4:0:0\ndata: d\n\n");
            wait_for_close(stream);
        },
    ]);
    let mut events = follow(&service, None);
    runtime().block_on(async {
        for expected in ["a", "b", "c", "d"] {
            assert_eq!(events.next().await.unwrap().data, expected);
        }
    });
    assert_eq!(events.cursor(), Some("1:4:0:0"));
    let sent: Vec<_> = (0..3).map(|_| service.received()).collect();
    for request in &sent {
        assert_eq!(request.line, "GET /api/events?start=end HTTP/1.1");
        assert_eq!(request.header("accept"), Some("text/event-stream"));
    }
    let cursors: Vec<_> = sent.iter().map(|it| it.header("last-event-id")).collect();
    assert_eq!(cursors, [None, Some("1:2:0:0"), Some("1:3:0:0")]);
}

#[test]
fn waits_out_a_busy_service_and_gives_up_after_its_attempts() {
    let service = Service::new(&[
        |stream| problem(stream, "503 Service Unavailable", "{}"),
        |stream| problem(stream, "429 Too Many Requests", "{}"),
        |stream| {
            open_events(stream);
            send(stream, "id: 1\ndata: a\n\n");
            end(stream);
        },
        |stream| problem(stream, "503 Service Unavailable", r#"{"detail":"busy"}"#),
    ]);
    let mut events = follow(&service, None);
    runtime().block_on(async {
        assert_eq!(events.next().await.unwrap().data, "a");
        let failure = refused(events.next().await.unwrap_err());
        assert_eq!(failure.to_string(), "busy");
    });
    let sent = std::iter::repeat_with(|| service.received()).take(5);
    assert_eq!(sent.last().unwrap().header("last-event-id"), Some("1"));
    assert!(service.is_quiet());
}

#[test]
fn a_cursor_the_service_does_not_know_ends_the_read() {
    const UNKNOWN: support::Script = |stream| {
        let body = r#"{"type":"urn:standards-lab:problem:unknown-cursor","title":"Bad Request"}"#;
        problem(stream, "400 Bad Request", body);
    };
    let service = Service::new(&[UNKNOWN]);
    let mut events = follow(&service, Some("9:9:0:0"));
    let failure = runtime().block_on(events.next()).unwrap_err();
    assert_eq!(failure, Error::UnknownCursor("9:9:0:0".into()));
    assert_eq!(service.received().header("last-event-id"), Some("9:9:0:0"));
    assert!(service.is_quiet());

    let mut events = follow(&service, None);
    let failure = runtime().block_on(events.next()).unwrap_err();
    assert_eq!(refused(failure).status, 400);
}

#[test]
fn a_refusal_that_will_not_pass_is_not_retried() {
    let service = Service::new(&[
        |stream| problem(stream, "404 Not Found", "{}"),
        |stream| json(stream, "{}"),
    ]);
    let mut events = follow(&service, None);
    runtime().block_on(async {
        assert_eq!(refused(events.next().await.unwrap_err()).status, 404);
        assert!(matches!(events.next().await, Err(Error::Decode { .. })));
    });
    service.received();
    service.received();
    assert!(service.is_quiet());
}

#[test]
fn an_event_without_a_cursor_of_its_own_ends_the_read() {
    let service = Service::new(&[
        |stream| {
            open_events(stream);
            send(stream, "data: a\n\n");
            wait_for_close(stream);
        },
        |stream| {
            open_events(stream);
            send(stream, "id: 1\ndata: a\n\ndata: b\n\n");
            wait_for_close(stream);
        },
    ]);
    let mut events = follow(&service, None);
    runtime().block_on(async {
        assert!(matches!(events.next().await, Err(Error::Decode { .. })));
        assert_eq!(events.next().await.unwrap().data, "a");
        assert!(matches!(events.next().await, Err(Error::Decode { .. })));
    });
}

#[test]
fn a_silent_stream_is_resumed_and_a_keepalive_is_not_silence() {
    let service = Service::new(&[
        |stream| {
            open_events(stream);
            send(stream, "id: 1\ndata: a\n\n");
            for _ in 0..8 {
                std::thread::sleep(Duration::from_millis(100));
                send(stream, ":\n\n");
            }
            send(stream, "id: 2\ndata: b\n\n");
            wait_for_close(stream);
        },
        |stream| {
            open_events(stream);
            send(stream, "id: 3\ndata: c\n\n");
            wait_for_close(stream);
        },
    ]);
    let options = Options {
        idle_timeout: Duration::from_millis(400),
        ..Options::default()
    };
    let client = service.client_with(options);
    let mut events = client.follow(&["events"], &[], None, QUICK).unwrap();
    let before = Instant::now();
    runtime().block_on(async {
        for expected in ["a", "b", "c"] {
            assert_eq!(events.next().await.unwrap().data, expected);
        }
    });
    assert!(before.elapsed() < SOON);
    service.received();
    assert_eq!(service.received().header("last-event-id"), Some("2"));
}

#[test]
fn the_stream_sets_the_wait_before_a_reconnect() {
    let service = Service::new(&[
        |stream| {
            open_events(stream);
            send(stream, "retry: 300\nid: 1\ndata: a\n\n");
            end(stream);
        },
        |stream| {
            open_events(stream);
            send(stream, "id: 2\ndata: b\n\n");
            wait_for_close(stream);
        },
    ]);
    let mut events = follow(&service, None);
    runtime().block_on(async {
        events.next().await.unwrap();
        let before = Instant::now();
        assert_eq!(events.next().await.unwrap().data, "b");
        assert!(before.elapsed() >= Duration::from_millis(290));
    });
}
