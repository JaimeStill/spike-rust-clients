//! Requests, answers, refusals, timeouts, and cancellation, against a service on loopback.

use crate::support;

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::support::{
    SOON, Service, answer, eventually, json, json_and_stay, once, problem, read, runtime,
    wait_for_close,
};
use native_core::error::Error;
use native_core::request::Access;
use native_fixture::server::{Connection, respond_and_stay};
use native_http::client::{Client, Options};
use native_http::events::{EventStream, Follow};
use native_http::page::Pages;
use native_http::runtime::End;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Named {
    name: String,
}

fn named(name: &str) -> Named {
    Named { name: name.into() }
}

fn brief() -> Options {
    Options {
        request_timeout: Duration::from_millis(200),
        ..Options::default()
    }
}

#[test]
fn reads_typed_json() {
    let service = Service::scripted(&[|stream| json(stream, r#"{"name":"Café","extra":1}"#)]);
    let read = runtime().block_on(service.client().get::<Named>(&["contexts", "1"], &[]));
    assert_eq!(read, Ok(named("Café")));
    let request = service.received();
    assert_eq!(request.line, "GET /api/contexts/1");
    assert_eq!(request.header("content-type"), None);
}

#[test]
fn an_id_cannot_change_the_route_or_the_query() {
    let service = Service::scripted(&[|stream| json(stream, "null")]);
    let query = [("text", "a&b=c é"), ("type", "x"), ("type", "y")];
    let read = service.client();
    let read = read.get::<()>(&["items", "a/../b?c#d%"], &query);
    assert_eq!(runtime().block_on(read), Ok(()));
    assert_eq!(
        service.received().line,
        "GET /api/items/a%2F..%2Fb%3Fc%23d%25?text=a%26b%3Dc%20%C3%A9&type=x&type=y"
    );
}

#[test]
fn a_segment_that_would_climb_or_vanish_is_never_sent() {
    let service = Service::scripted(&[|stream| json(stream, "null")]);
    for segment in ["", ".", ".."] {
        let client = service.client();
        let read = runtime().block_on(client.get::<()>(&["items", segment], &[]));
        assert!(
            matches!(read, Err(Error::Request(_))),
            "{segment:?}: {read:?}"
        );
    }
    assert!(service.is_quiet());
}

#[test]
fn writes_json_and_reads_the_answer() {
    let service = Service::scripted(&[|stream| {
        answer(stream, "201 Created", "application/json", r#"{"name":"b"}"#)
    }]);
    let (runtime, client) = (runtime(), service.client());
    let posted = runtime.block_on(client.post::<Named>(&["contexts"], &named("a"), &once()));
    assert_eq!(posted, Ok(named("b")));
    let request = service.received();
    assert_eq!(request.line, "POST /api/contexts");
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(request.body, r#"{"name":"a"}"#);

    let put = runtime.block_on(client.put::<Named>(&["contexts", "1"], &named("c"), &once()));
    assert_eq!(put, Ok(named("b")));
    assert_eq!(service.received().line, "PUT /api/contexts/1");
}

#[test]
fn unit_is_no_body_both_ways() {
    let service = Service::scripted(&[|stream| answer(stream, "204 No Content", "", "")]);
    let (runtime, client) = (runtime(), service.client());
    assert_eq!(
        runtime.block_on(client.post::<()>(&["retry"], &(), &once())),
        Ok(())
    );
    let request = service.received();
    assert_eq!((request.header("content-type"), &*request.body), (None, ""));

    let deleted =
        runtime.block_on(client.delete::<()>(&["contexts", "1"], &[("confirm", "3")], &once()));
    assert_eq!(deleted, Ok(()));
    assert_eq!(service.received().line, "DELETE /api/contexts/1?confirm=3");
}

#[test]
fn a_refusal_carries_its_problem_and_the_members_it_adds() {
    let service = Service::scripted(&[|stream| {
        problem(
            stream,
            "409 Conflict",
            r#"{"type":"urn:x","status":200,"title":"Conflict","detail":"4 below","descendants":4}"#,
        );
    }]);
    let client = service.client();
    let refused = runtime().block_on(client.delete::<()>(&["contexts", "1"], &[], &once()));
    let Err(error @ Error::Refused(problem)) = &refused else {
        panic!("{refused:?}");
    };
    assert_eq!((&*problem.kind, problem.status), ("urn:x", 409));
    assert_eq!(problem.member("descendants"), Some(4));
    assert_eq!(problem.member::<String>("descendants"), None);
    assert_eq!(problem.member::<u32>("absent"), None);
    assert_eq!(error.in_log().to_string(), "409 Conflict: 4 below");
}

#[test]
fn a_refusal_without_a_problem_document_is_still_one() {
    let service = Service::scripted(&[
        |stream| answer(stream, "502 Bad Gateway", "text/html", "<h1>proxy</h1>"),
        |stream| problem(stream, "503 Service Unavailable", "{broken"),
        |stream| problem(stream, "404 Not Found", r#"{"detail":"gone"}"#),
    ]);
    let (runtime, client) = (runtime(), service.client());
    let mut seen = Vec::new();
    for _ in 0..3 {
        match runtime.block_on(client.get::<()>(&["x"], &[])) {
            Err(Error::Refused(problem)) => {
                seen.push((problem.status, problem.title, problem.detail))
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        seen,
        [
            (502, "Bad Gateway".into(), None),
            (503, "Service Unavailable".into(), None),
            (404, "Not Found".into(), Some("gone".into())),
        ]
    );
}

#[test]
fn a_redirect_is_not_followed() {
    let service = Service::scripted(&[|stream| {
        _ = stream.write_all(
            b"HTTP/1.1 307 Temporary Redirect\r\nlocation: /elsewhere\r\ncontent-length: 0\r\n\r\n",
        );
    }]);
    let posted = runtime().block_on(service.client().post::<()>(&["x"], &named("a"), &once()));
    assert!(matches!(posted, Err(Error::Refused(problem)) if problem.status == 307));
    service.received();
    assert!(service.is_quiet());
}

#[test]
fn an_answer_of_the_wrong_kind_says_so() {
    let service = Service::scripted(&[
        |stream| answer(stream, "200 OK", "text/html", "<h1>sign in</h1>"),
        |stream| json(stream, r#"{"name":7}"#),
        |stream| json(stream, ""),
    ]);
    let (runtime, client) = (runtime(), service.client());
    for expected in ["text/html", "invalid type: integer", "invalid type: null"] {
        match runtime.block_on(client.get::<Named>(&["x"], &[])) {
            Err(Error::Decode {
                status: 200,
                detail,
            }) => {
                assert!(detail.contains(expected), "{detail}");
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_write_that_breaks_is_not_sent_again() {
    let service = Service::scripted(&[|_| {}]);
    let posted = runtime().block_on(service.client().post::<()>(&["x"], &named("a"), &once()));
    assert!(matches!(posted, Err(Error::Network(_))), "{posted:?}");
    service.received();
    assert!(service.is_quiet());
}

#[test]
fn nobody_listening_is_a_network_error() {
    let address = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let client = Client::new(
        &format!("http://{address}"),
        Access::ReadWrite,
        Options::default(),
    )
    .unwrap();
    match runtime().block_on(client.get::<()>(&["x"], &[])) {
        Err(error @ Error::Network(_)) => {
            let said = error.in_log().to_string();
            assert!(said.starts_with("can't connect to the service ("), "{said}");
            assert!(
                said.contains("refused") && !said.contains("client error"),
                "{said}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// The words are for a person, whether it breaks before the answer or in it. What the library says of it follows.
#[test]
fn a_connection_that_breaks_is_told_in_plain_words() {
    let service = Service::scripted(&[
        |_| {},
        |stream| {
            _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\nContent-Type: application/json\r\n\r\n{",
            );
        },
    ]);
    let client = service.client();
    for _ in 0..2 {
        match runtime().block_on(client.get::<u32>(&["x"], &[])) {
            Err(error @ Error::Network(_)) => {
                let said = error.in_log().to_string();
                assert!(
                    said.starts_with("the connection to the service broke ("),
                    "{said}"
                );
                assert!(!said.contains("client error"), "{said}");
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_slow_answer_times_out_before_its_headers_and_inside_its_body() {
    let service = Service::scripted(&[wait_for_close, |stream| {
        _ = stream.write_all(
            b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 9\r\n\r\n{",
        );
        wait_for_close(stream);
    }]);
    let (runtime, client) = (runtime(), service.client_with(Access::ReadWrite, brief()));
    let before = Instant::now();
    for _ in 0..2 {
        assert_eq!(
            runtime.block_on(client.get::<u32>(&["x"], &[])),
            Err(Error::Timeout)
        );
    }
    assert!(before.elapsed() < SOON);
}

#[test]
fn dropping_a_task_closes_its_connection() {
    let service = Service::scripted(&[wait_for_close]);
    let (runtime, client) = (runtime(), service.client());
    let task = runtime.spawn(async move {
        _ = client.get::<()>(&["slow"], &[]).await;
    });
    service.received();
    assert!(task.end().is_none() && service.is_serving());
    drop(task);
    service.served();
}

#[test]
fn dropping_the_runtime_cancels_what_runs_on_it() {
    let service = Service::scripted(&[wait_for_close]);
    let (runtime, client) = (runtime(), service.client());
    let task = runtime.spawn(async move {
        _ = client.get::<()>(&["slow"], &[]).await;
    });
    service.received();
    drop(runtime);
    service.served();
    eventually(|| task.end() == Some(End::Cancelled));
}

#[test]
fn a_task_tells_a_panic_from_an_end() {
    let runtime = runtime();
    let finished = runtime.spawn(async {});
    let panicked = runtime.spawn(async { panic!("on purpose") });
    eventually(|| finished.end() == Some(End::Finished));
    eventually(|| panicked.end() == Some(End::Panicked));
}

#[test]
fn a_connection_is_kept_for_the_next_request() {
    let service = Service::scripted(&[|stream| {
        json_and_stay(stream, "1");
        read(stream);
        json(stream, "2");
    }]);
    let (runtime, client) = (runtime(), service.client());
    // A connection is kept a moment after its answer was read, so the very next request can miss it.
    eventually(|| runtime.block_on(client.get::<u32>(&["x"], &[])) == Ok(2));
}

#[test]
fn a_write_is_not_sent_again_when_a_kept_connection_dies() {
    let runtime = runtime();
    // A write can miss the kept connection, and is then answered on one of its own. Each attempt has
    // a service and a client of its own, so that a miss leaves nothing behind for the next.
    eventually(|| {
        let service = Service::dying_on_reuse("1");
        let client = service.client();
        assert_eq!(runtime.block_on(client.get::<u32>(&["x"], &[])), Ok(1));
        let posted = runtime.block_on(client.post::<u32>(&["x"], "a", &once()));
        let arrived: Vec<String> = service.arrived().into_iter().map(|it| it.line).collect();
        assert_eq!(arrived, ["GET /api/x", "POST /api/x"]);
        match posted {
            Err(Error::Network(_)) => true,
            missed => {
                assert_eq!(missed, Ok(1));
                false
            }
        }
    });
}

/// As behind a proxy that has just closed a connection it kept. The service never has the write, which nobody here can know.
#[test]
fn a_write_into_a_connection_that_is_being_closed_is_told_as_broken_and_not_sent_again() {
    let runtime = runtime();
    // A write can miss the kept connection here too.
    eventually(|| {
        let has_met = Arc::new(AtomicBool::new(false));
        let meets = Arc::clone(&has_met);
        let service = Service::tearing(
            |_| None,
            move |_, stream| {
                respond_and_stay(stream, 200, "1");
                // It closes once the next request is at the door, unread.
                if stream.peek(&mut [0]).is_ok_and(|it| it > 0) {
                    meets.store(true, Ordering::SeqCst);
                }
                Connection::Closes
            },
        );
        let client = service.client();
        assert_eq!(runtime.block_on(client.get::<u32>(&["x"], &[])), Ok(1));
        let posted = runtime.block_on(client.post::<u32>(&["x"], "a", &once()));
        let arrived = service.arrived().into_iter().skip(1);
        let arrived: Vec<String> = arrived.map(|it| it.line).collect();
        match posted {
            Err(Error::Network(_)) => {
                assert_eq!(arrived, Vec::<String>::new());
                true
            }
            missed => {
                let has_met = has_met.load(Ordering::SeqCst);
                assert!(!has_met, "it was sent again, by another connection");
                assert_eq!(
                    (missed, &arrived[..]),
                    (Ok(1), &["POST /api/x".to_owned()][..])
                );
                false
            }
        }
    });
}

#[test]
fn an_answer_is_read_up_to_its_limit() {
    let service = Service::scripted(&[|stream| json(stream, r#""12345678""#)]);
    let runtime = runtime();
    for (answer_limit, expected) in [
        (10, Ok("12345678".to_owned())),
        (9, Err(Error::TooLarge { limit: 9 })),
    ] {
        let client = service.client_with(
            Access::ReadWrite,
            Options {
                answer_limit,
                ..Options::default()
            },
        );
        assert_eq!(
            runtime.block_on(client.get::<String>(&["x"], &[])),
            expected
        );
    }
}

#[test]
fn an_endless_refusal_is_cut_and_still_a_refusal() {
    let service = Service::scripted(&[|stream| {
        let head = "HTTP/1.1 502 Bad Gateway\r\ncontent-type: application/problem+json\r\n\r\n";
        support::write(stream, head);
        while stream.write_all(&[b' '; 1 << 10]).is_ok() {}
    }]);
    match runtime().block_on(service.client().get::<()>(&["x"], &[])) {
        Err(Error::Refused(problem)) => assert_eq!(problem.status, 502),
        other => panic!("{other:?}"),
    }
    service.served();
}

#[test]
fn unit_takes_any_success_unread() {
    let service = Service::scripted(&[
        |stream| json(stream, r#"{"id":1}"#),
        |stream| answer(stream, "200 OK", "text/html", "<h1>done</h1>"),
    ]);
    let (runtime, client) = (runtime(), service.client());
    for _ in 0..2 {
        assert_eq!(
            runtime.block_on(client.post::<()>(&["x"], "a", &once())),
            Ok(())
        );
    }
}

#[test]
fn one_limit_covers_a_post_and_the_answer_that_is_not_a_stream() {
    let service = Service::scripted(&[|stream| {
        std::thread::sleep(Duration::from_millis(600));
        let head =
            "HTTP/1.1 202 Accepted\r\ncontent-type: application/json\r\ncontent-length: 1\r\n\r\n";
        support::write(stream, head);
        std::thread::sleep(Duration::from_millis(600));
        support::write(stream, "7");
    }]);
    let client = service.client_with(
        Access::ReadWrite,
        Options {
            request_timeout: Duration::from_millis(1000),
            ..Options::default()
        },
    );
    let reply = runtime().block_on(client.post_for_events::<u32>(&["x"], "a", &once()));
    assert!(matches!(reply, Err(Error::Timeout)), "{reply:?}");
}

#[test]
fn plain_http_stays_on_this_machine_unless_allowed() {
    let make = |url: &str, allow_plain_http| {
        let options = Options {
            allow_plain_http,
            ..Options::default()
        };
        Client::new(url, Access::ReadOnly, options).map(|_| ())
    };
    for local in [
        "http://localhost:1",
        "http://LOCALHOST",
        "http://127.9.9.9/api",
        "http://[::1]:1",
    ] {
        assert_eq!(make(local, false), Ok(()), "{local}");
    }
    for away in [
        "http://example.com",
        "http://192.0.2.1",
        "http://localhost.example.com",
        "http://[2001:db8::1]",
    ] {
        assert!(matches!(make(away, false), Err(Error::Setup(_))), "{away}");
        assert_eq!(make(away, true), Ok(()), "{away}");
    }
    assert_eq!(make("https://example.com", false), Ok(()));
}

/// Fails to compile when a public future can't move to another thread, which `Runtime::spawn` needs.
#[allow(dead_code, reason = "it is compiled, and never run")]
fn every_future_is_send(
    client: &Client,
    pages: &mut Pages<u32>,
    follow: &mut Follow,
    events: &mut EventStream,
) {
    fn send(_: impl Send) {}
    send(client.get::<u32>(&[], &[]));
    send(client.post::<u32>(&[], "", &once()));
    send(client.put::<u32>(&[], "", &once()));
    send(client.delete::<u32>(&[], &[], &once()));
    send(client.post_for_events::<u32>(&[], "", &once()));
    send(pages.next());
    send(follow.next());
    send(events.next());
}

#[test]
fn a_base_url_is_checked_when_the_client_is_made() {
    for url in [
        "",
        "example.com/api",
        "ftp://example.com",
        "http://",
        "http://h/?q=1",
        "http://h/#f",
    ] {
        let made = Client::new(url, Access::ReadWrite, Options::default());
        assert!(matches!(made, Err(Error::Setup(_))), "{url:?}");
    }
}

/// Whatever else is wrong with it.
#[test]
fn a_base_url_that_holds_a_secret_is_refused_without_a_word_of_it() {
    for url in [
        "http://me:secret@h",
        "me:secret@h",
        "ftp://me:secret@h",
        "http://me:secret@h/a b",
        "http://me:secret@h:port",
        "http://h/?key=secret",
        "http://h/#secret",
        "http://secret.example",
    ] {
        match Client::new(url, Access::ReadWrite, Options::default()) {
            Err(error) => {
                let said = format!("{} {error:?}", error.in_log());
                assert!(!said.contains("secret"), "{said}");
            }
            Ok(_) => panic!("{url} was taken"),
        }
    }
}

#[test]
fn a_service_has_one_id_for_every_way_to_write_its_address() {
    let id = |url: &str| {
        let client = Client::new(url, Access::ReadOnly, Options::default());
        client.unwrap().service()
    };
    let one = id("https://example.com/api");
    for same in [
        "https://example.com/api/",
        "HTTPS://Example.COM:443/api",
        "https://example.com:443/api",
    ] {
        assert_eq!(id(same), one, "{same}");
    }
    for other in [
        "https://example.com",
        "https://example.com/API",
        "https://example.com:80/api",
        "https://example.org/api",
        "https://example.com.org/api",
    ] {
        assert_ne!(id(other), one, "{other}");
    }
    assert_eq!(id("http://localhost:80"), id("http://localhost"));
    assert_ne!(id("http://localhost:443"), id("http://localhost"));
    let is_name = |byte: u8| byte.is_ascii_hexdigit();
    assert!(one.len() == 64 && one.bytes().all(is_name), "{one}");
}
