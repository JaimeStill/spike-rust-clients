//! Event streams: one read as it arrives, and one followed across reconnects.

use crate::support;

use std::io::Write;
use std::net::Shutdown;
use std::task::Poll;
use std::time::{Duration, Instant};

use crate::support::{
    SOON, Service, answer, end, follow_with, json, once, open_events, poll_once, problem, runtime,
    send, wait_for_close,
};
use native_core::error::Error;
use native_core::events::{Event, Reconnect, Step};
use native_core::problem::Problem;
use native_core::request::Access;
use native_http::client::{Options, Reply};
use native_http::events::{EventStream, Follow};

const QUICK: Reconnect = Reconnect {
    attempts: 3,
    delay: Duration::from_millis(10),
    longest_delay: Duration::from_secs(1),
};

fn event(name: &str, data: &str, id: Option<&str>) -> Event {
    Event {
        name: name.into(),
        data: data.into(),
        id: id.map(str::to_owned),
    }
}

fn follow(service: &Service, after: Option<&str>) -> Follow {
    follow_with(service, after, QUICK)
}

async fn ask_with(service: &Service, options: Options) -> EventStream {
    let client = service.client_with(Access::ReadWrite, options);
    match client
        .post_for_events::<()>(&["messages"], "hello", &once())
        .await
    {
        Ok(Reply::Events(events)) => events,
        other => panic!("{other:?}"),
    }
}

async fn ask(service: &Service) -> EventStream {
    ask_with(service, Options::default()).await
}

fn refused(error: Error) -> Problem {
    match error {
        Error::Refused(problem) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn reads_an_answer_as_it_streams() {
    let service = Service::scripted(&[|stream| {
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
    assert_eq!(request.line, "POST /api/messages");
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
    let service = Service::scripted(&[|stream| {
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
    let service =
        Service::scripted(&[|stream| answer(stream, "202 Accepted", "application/json", "7")]);
    let client = service.client();
    let reply = runtime().block_on(client.post_for_events::<u32>(&["messages"], "hello", &once()));
    assert!(matches!(reply, Ok(Reply::Answer(7))), "{reply:?}");
}

#[test]
fn an_answer_that_breaks_fails_and_is_not_asked_for_again() {
    let service = Service::scripted(&[|stream| {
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
    let service = Service::scripted(&[|stream| {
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
    let service = Service::scripted(&[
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
        assert_eq!(request.line, "GET /api/events?start=end");
        assert_eq!(request.header("accept"), Some("text/event-stream"));
    }
    let cursors: Vec<_> = sent.iter().map(|it| it.header("last-event-id")).collect();
    assert_eq!(cursors, [None, Some("1:2:0:0"), Some("1:3:0:0")]);
}

#[test]
fn waits_out_a_busy_service_and_gives_up_after_its_attempts() {
    let service = Service::scripted(&[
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
        assert_eq!(failure.to_string(), "Service Unavailable: busy");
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
    let service = Service::scripted(&[UNKNOWN]);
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
    let service = Service::scripted(&[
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
    let service = Service::scripted(&[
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

fn idle_for(milliseconds: u64) -> Options {
    Options {
        idle_timeout: Duration::from_millis(milliseconds),
        ..Options::default()
    }
}

#[test]
fn a_silent_stream_is_resumed_and_a_keepalive_is_not_silence() {
    let service = Service::scripted(&[
        |stream| {
            open_events(stream);
            send(stream, "id: 1\ndata: a\n\n");
            for _ in 0..24 {
                std::thread::sleep(Duration::from_millis(50));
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
    let client = service.client_with(Access::ReadWrite, idle_for(1000));
    let mut events = client.follow(&["events"], &[], None, QUICK).unwrap();
    runtime().block_on(async {
        for expected in ["a", "b", "c"] {
            assert_eq!(events.next().await.unwrap().data, expected);
        }
    });
    service.received();
    assert_eq!(service.received().header("last-event-id"), Some("2"));
}

#[test]
fn silence_is_counted_across_cancelled_reads() {
    let service = Service::scripted(&[|stream| {
        open_events(stream);
        wait_for_close(stream);
    }]);
    let runtime = runtime();
    let mut events = runtime.block_on(ask_with(&service, idle_for(300)));
    let before = Instant::now();
    let read = loop {
        assert!(before.elapsed() < SOON);
        if let Poll::Ready(read) = poll_once(&runtime, events.next()) {
            break read;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(read, Err(Error::Timeout));
}

#[test]
fn a_wait_to_reconnect_is_counted_across_cancelled_reads() {
    let service = Service::scripted(&[|stream| problem(stream, "503 Service Unavailable", "{}")]);
    let runtime = runtime();
    let patient = Reconnect {
        delay: Duration::from_secs(1),
        ..QUICK
    };
    let mut events = follow_with(&service, None, patient);
    {
        let mut read = std::pin::pin!(events.next());
        while service.is_serving() {
            assert!(poll_once(&runtime, read.as_mut()).is_pending());
        }
        std::thread::sleep(Duration::from_millis(100));
        assert!(poll_once(&runtime, read.as_mut()).is_pending());
    }
    service.received();
    std::thread::sleep(Duration::from_secs(1));
    let before = Instant::now();
    let task = runtime.spawn(async move { _ = events.next().await });
    service.received();
    assert!(before.elapsed() < Duration::from_millis(500));
    drop(task);
}

#[test]
fn silence_is_counted_while_the_reader_is_away() {
    let service = Service::scripted(&[|stream| {
        open_events(stream);
        send(stream, "data: a\n\n");
        wait_for_close(stream);
    }]);
    let runtime = runtime();
    let mut events = runtime.block_on(ask_with(&service, idle_for(1000)));
    assert!(runtime.block_on(events.next()).is_ok());
    std::thread::sleep(Duration::from_millis(1200));
    let before = Instant::now();
    assert_eq!(runtime.block_on(events.next()), Err(Error::Timeout));
    assert!(before.elapsed() < Duration::from_millis(500));
}

#[test]
fn a_reader_that_was_away_is_not_silence() {
    let service = Service::scripted(&[|stream| {
        open_events(stream);
        send(stream, "data: a\n\n");
        std::thread::sleep(Duration::from_millis(50));
        send(stream, "data: b\n\n");
        std::thread::sleep(Duration::from_millis(50));
        send(stream, "data: c\n\n");
        wait_for_close(stream);
    }]);
    let runtime = runtime();
    let mut events = runtime.block_on(ask_with(&service, idle_for(1000)));
    let mut read = Vec::new();
    while read.len() < 3 {
        if let Poll::Ready(event) = poll_once(&runtime, events.next()) {
            read.push(event.unwrap().unwrap().data);
        }
        std::thread::sleep(Duration::from_millis(1200));
        if read.len() < 3 {
            read.push(runtime.block_on(events.next()).unwrap().unwrap().data);
        }
    }
    assert_eq!(read, ["a", "b", "c"]);
}

#[test]
fn cancelling_a_read_loses_no_event() {
    let service = Service::scripted(&[|stream| {
        open_events(stream);
        for id in 1..=50 {
            let event = format!("id: {id}\ndata: {id}\n\n");
            let (start, rest) = event.split_at(id % event.len());
            if !start.is_empty() {
                send(stream, start);
                std::thread::sleep(Duration::from_millis(1));
            }
            send(stream, rest);
        }
        wait_for_close(stream);
    }]);
    let runtime = runtime();
    let mut events = follow(&service, None);
    let mut read = vec![runtime.block_on(events.next()).unwrap().data];
    let (before, mut cancelled) = (Instant::now(), 0);
    while read.len() < 50 {
        assert!(before.elapsed() < SOON);
        match poll_once(&runtime, events.next()) {
            Poll::Ready(event) => read.push(event.unwrap().data),
            Poll::Pending => cancelled += 1,
        }
    }
    let sent: Vec<_> = (1..=50).map(|id| id.to_string()).collect();
    assert_eq!(read, sent);
    assert!(cancelled > 0);
}

#[test]
fn dropping_a_follow_while_it_connects_closes_its_connection() {
    let service = Service::scripted(&[wait_for_close]);
    let runtime = runtime();
    let mut events = follow(&service, None);
    let task = runtime.spawn(async move { _ = events.next().await });
    service.received();
    assert!(service.is_serving());
    drop(task);
    service.served();
}

#[test]
fn dropping_a_follow_while_it_waits_sends_nothing_more() {
    let service = Service::scripted(&[|stream| problem(stream, "503 Service Unavailable", "{}")]);
    let patient = Reconnect {
        delay: Duration::from_millis(100),
        ..QUICK
    };
    let client = service.client();
    let mut events = client.follow(&["events"], &[], None, patient).unwrap();
    let runtime = runtime();
    let task = runtime.spawn(async move { _ = events.next().await });
    service.received();
    service.served();
    drop(task);
    assert!(service.is_quiet());
}

#[test]
fn an_event_over_the_limit_fails_after_the_ones_before_it() {
    let service = Service::scripted(&[|stream| {
        open_events(stream);
        send(stream, "id: 1\ndata: a\n\nid: 2\ndata: ");
        while stream.write_all(b"400\r\n").is_ok() {
            support::write(stream, [b'x'; 1 << 10]);
            support::write(stream, "\r\n");
        }
    }]);
    let client = service.client_with(
        Access::ReadWrite,
        Options {
            event_limit: 4 << 10,
            ..Options::default()
        },
    );
    let mut events = client.follow(&["events"], &[], None, QUICK).unwrap();
    runtime().block_on(async {
        assert_eq!(events.next().await.unwrap().data, "a");
        assert_eq!(events.next().await, Err(Error::TooLarge { limit: 4 << 10 }));
    });
    service.served();
}

#[test]
fn a_stream_that_only_opens_and_ends_is_given_up_on_at_a_bounded_pace() {
    let service = Service::scripted(&[|stream| {
        open_events(stream);
        send(stream, "retry: 0\n\n");
        end(stream);
    }]);
    let mut events = follow(&service, None);
    let before = Instant::now();
    let ended = runtime().block_on(events.next());
    assert!(matches!(ended, Err(Error::Network(_))), "{ended:?}");
    assert!(before.elapsed() >= Duration::from_millis(250 + 500));
    for _ in 0..QUICK.attempts {
        service.received();
    }
    assert!(service.is_quiet());
}

#[test]
fn a_stream_that_stays_open_with_nothing_to_send_uses_up_no_attempts() {
    const QUIET: support::Script = |stream| {
        open_events(stream);
        std::thread::sleep(Duration::from_millis(500));
        end(stream);
    };
    let service = Service::scripted(&[QUIET, QUIET, QUIET, QUIET, |stream| {
        open_events(stream);
        send(stream, "id: 1\ndata: a\n\n");
        wait_for_close(stream);
    }]);
    let reconnect = Reconnect {
        attempts: 2,
        delay: Duration::from_millis(10),
        longest_delay: Duration::from_millis(50),
    };
    let client = service.client();
    let mut events = client.follow(&["events"], &[], None, reconnect).unwrap();
    assert_eq!(runtime().block_on(events.next()).unwrap().data, "a");
}

#[test]
fn the_wait_doubles_up_to_its_longest() {
    let service = Service::scripted(&[|stream| problem(stream, "503 Service Unavailable", "{}")]);
    let (runtime, client) = (runtime(), service.client());
    let take = |attempts, longest_delay| {
        let reconnect = Reconnect {
            attempts,
            delay: Duration::from_millis(20),
            longest_delay,
        };
        let mut events = client.follow(&["events"], &[], None, reconnect).unwrap();
        let before = Instant::now();
        assert!(runtime.block_on(events.next()).is_err());
        before.elapsed()
    };
    assert!(take(5, SOON) >= Duration::from_millis(20 + 40 + 80 + 160));
    // Doubling without end, these would add up to more than 20 seconds.
    assert!(take(11, Duration::from_millis(20)) < SOON);
}

#[test]
fn an_event_starts_the_count_of_failures_again() {
    const ONE: support::Script = |stream| {
        open_events(stream);
        send(stream, format!("id: {:?}\ndata: a\n\n", Instant::now()));
        end(stream);
    };
    let service = Service::scripted(&[ONE]);
    let mut events = follow(&service, None);
    runtime().block_on(async {
        for _ in 0..QUICK.attempts * 2 {
            assert_eq!(events.next().await.unwrap().data, "a");
        }
    });
}

#[test]
fn a_follow_that_would_never_try_or_never_pause_is_refused() {
    let service = Service::scripted(&[|stream| json(stream, "null")]);
    for reconnect in [
        Reconnect {
            attempts: 0,
            ..QUICK
        },
        Reconnect {
            delay: Duration::ZERO,
            ..QUICK
        },
        Reconnect {
            longest_delay: Duration::ZERO,
            ..QUICK
        },
    ] {
        let made = service.client().follow(&["events"], &[], None, reconnect);
        assert!(matches!(made, Err(Error::Request(_))), "{made:?}");
    }
}

#[test]
fn the_stream_sets_the_wait_before_a_reconnect() {
    let service = Service::scripted(&[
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

#[test]
fn a_follower_is_told_each_time_the_stream_opens_and_where_from() {
    let service = Service::scripted(&[
        |stream| {
            open_events(stream);
            end(stream);
        },
        |stream| {
            open_events(stream);
            send(stream, "id: 1\ndata: a\n\n");
        },
        |stream| {
            open_events(stream);
            wait_for_close(stream);
        },
    ]);
    let mut follow = follow(&service, None);
    runtime().block_on(async {
        for step in [Step::Opened, Step::Reconnecting, Step::Opened] {
            assert_eq!(follow.step().await, Ok(step));
            assert_eq!(follow.cursor(), None);
        }
        let first = Step::Event(event("message", "a", Some("1")));
        assert_eq!(follow.step().await, Ok(first));
        assert_eq!(follow.step().await, Ok(Step::Reconnecting));
        assert_eq!(follow.step().await, Ok(Step::Opened));
        assert_eq!(follow.cursor(), Some("1"));
    });
}
