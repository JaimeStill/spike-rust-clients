//! What happens in the service, across breaks, damage, and repeats.

use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::support::{PDF, SHARE, Service, TOUR, problem, runtime, wait_for_close};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::events::{Event, Events, Feed, Happening, Heard, KNOWN_TYPES, Put};
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_fixture::answers::DIGEST;
use mikoshi_fixture::chat::{OTHER, SESSION, happened, numbered, turn_happened};
use mikoshi_fixture::server::{end, open_events, respond, resumable, send};
use native_core::events::Reconnect;
use native_http::runtime::{Runtime, pause};

const QUICK: Reconnect = Reconnect {
    attempts: 2,
    delay: Duration::from_millis(1),
    longest_delay: Duration::from_millis(20),
};

fn feed(service: &Service) -> Feed {
    let feed = Events::new(service.client()).feed(QUICK);
    feed.unwrap_or_else(|error| panic!("{error}"))
}

fn next(runtime: &Runtime, feed: &mut Feed) -> Heard {
    runtime.block_on(feed.next())
}

fn event(heard: Heard) -> Entry<Event, String> {
    match heard {
        Heard::Event(event) => event,
        other => panic!("{other:?}"),
    }
}

/// The ids of the next events, by what tells them apart.
fn ids(runtime: &Runtime, feed: &mut Feed, count: usize) -> Vec<String> {
    let each = (0..count).map(|_| match event(next(runtime, feed)) {
        Ok(event) => event.id,
        Err(unreadable) => panic!("{unreadable}"),
    });
    each.collect()
}

const MISSED: Heard = Heard::Connected { missed: true };
const RESUMED: Heard = Heard::Connected { missed: false };

#[test]
fn each_event_says_what_happened() {
    let service = Service::handled(|_, stream| {
        open_events(stream);
        let put = format!(
            r#"{{"id":"{TOUR}","parent_id":"{SHARE}","name":"t","kind":"explicit","filter":null}}"#
        );
        let left = format!(r#"{{"id":"{TOUR}"}}"#);
        let made = format!(
            r#"{{"id":"{PDF}","type":"file","name":"a","media_type":"application/pdf","sha256":"{DIGEST}","size":1,"route":"pdf","kind":null,"duration":null}}"#
        );
        let gone = format!(r#"{{"id":"{PDF}"}}"#);
        let placed = format!(r#"{{"context_id":"{SHARE}","item_id":"{PDF}"}}"#);
        let content =
            format!(r#"{{"sha256":"{DIGEST}","profile":"p","outcome":"failed","error":"e"}}"#);
        let decided = format!(
            r#"{{"session_id":"{SESSION}","decision_id":"x","calls":[{{"interaction_id":"{TOUR}","tool":"extract","decision":"deny"}},{{"interaction_id":"{TOUR}","tool":"list","decision":"approve","rule_id":"{SHARE}"}}]}}"#
        );
        let session = format!(r#"{{"id":"{SESSION}","context_id":"{SHARE}","name":null}}"#);
        let ended = format!(r#"{{"id":"{SESSION}","context_id":"{SHARE}"}}"#);
        let asks = format!(
            r#"{{"session_id":"{SESSION}","calls":[{{"interaction_id":"{TOUR}","tool":"extract"}}]}}"#
        );
        let id = numbered(1);
        let removed =
            format!(r#"{{"id":"{id}","context_id":"{SHARE}","tool":"extract","effect":"deny"}}"#);
        for (index, (kind, subject, data)) in [
            ("mikoshi.context.moved", TOUR, put.as_str()),
            ("mikoshi.context.deleted", TOUR, &left),
            ("mikoshi.context.item.added", SHARE, &placed),
            ("mikoshi.context.item.removed", SHARE, &placed),
            ("mikoshi.item.created", PDF, &made),
            ("mikoshi.item.deleted", PDF, &gone),
            ("mikoshi.content.ingest.ended", DIGEST, &content),
            ("mikoshi.chat.interaction.decided", SESSION, &decided),
            ("mikoshi.chat.rule.removed", SHARE, &removed),
            ("mikoshi.chat.session.created", SHARE, &session),
            ("mikoshi.chat.session.renamed", SHARE, &session),
            ("mikoshi.chat.session.deleted", SHARE, &ended),
            ("mikoshi.chat.interaction.required", SESSION, &asks),
            ("mikoshi.database.reset", "database", r#""x""#),
            ("mikoshi.seance.held", SHARE, "{}"),
        ]
        .into_iter()
        .enumerate()
        {
            let is_asked_for = KNOWN_TYPES.contains(&kind);
            assert_eq!(is_asked_for, kind != "mikoshi.seance.held", "{kind}");
            let sent = happened(&index.to_string(), kind, subject, data);
            resumable(stream, &format!("1:{index}:0:0"), &sent);
        }
        resumable(stream, "1:99:0:0", &turn_happened("99", SESSION));
        wait_for_close(stream);
    });
    let runtime = runtime();
    let mut feed = feed(&service);
    assert_eq!(next(&runtime, &mut feed), MISSED);
    let line = service.line();
    assert!(line.ends_with("&start=end"), "{line}");
    for kind in KNOWN_TYPES {
        assert!(line.contains(&format!("type={kind}&")), "{kind}");
    }
    let (share, tour): (ContextId, ContextId) = (SHARE.parse().unwrap(), TOUR.parse().unwrap());
    let item = PDF.parse().unwrap();
    let session: SessionId = SESSION.parse().unwrap();
    let put = Happening::SessionPut {
        context: share,
        session,
    };
    let placed = Happening::Placed {
        item,
        context: share,
    };
    for expected in [
        Happening::ContextPut {
            context: tour,
            parent: Some(share),
            how: Put::Moved,
        },
        Happening::ContextDeleted(tour),
        placed.clone(),
        placed,
        Happening::ItemMade(item),
        Happening::ItemDeleted(item),
        Happening::Ingest(DIGEST.parse().unwrap()),
        Happening::Decided {
            session: SESSION.parse().unwrap(),
            rules: vec![SHARE.parse().unwrap()],
        },
        Happening::Rules(share),
        put.clone(),
        put,
        Happening::SessionDeleted {
            context: share,
            session,
        },
        Happening::Asks(session),
        Happening::Reset,
    ] {
        let event = event(next(&runtime, &mut feed)).unwrap();
        assert_eq!(event.what, expected);
    }
    let unknown = event(next(&runtime, &mut feed)).unwrap().what;
    assert!(matches!(unknown, Happening::Unknown(kind) if kind.as_str() == "mikoshi.seance.held"));
    let turn = event(next(&runtime, &mut feed)).unwrap().what;
    let session = SESSION.parse().unwrap();
    assert_eq!(
        turn,
        Happening::Turn {
            context: share,
            session
        }
    );
}

#[test]
fn a_damaged_event_is_told_of_and_hides_none_after_it() {
    let service = Service::handled(|_, stream| {
        open_events(stream);
        resumable(stream, "1", "not json");
        let damaged = happened("a", "mikoshi.chat.interaction.decided", SESSION, "{}");
        resumable(stream, "2", &damaged);
        resumable(stream, "3", &turn_happened("b", SESSION));
        wait_for_close(stream);
    });
    let runtime = runtime();
    let mut feed = feed(&service);
    assert_eq!(next(&runtime, &mut feed), MISSED);
    assert_eq!(event(next(&runtime, &mut feed)).unwrap_err().id, None);
    let damaged = event(next(&runtime, &mut feed)).unwrap_err();
    assert_eq!(damaged.id.as_deref(), Some("a"));
    assert_eq!(ids(&runtime, &mut feed, 1), ["b"]);
}

#[test]
fn a_broken_feed_resumes_after_the_last_event_and_leaves_out_repeats() {
    let reads = AtomicUsize::new(0);
    let service = Service::handled(move |_, stream| {
        open_events(stream);
        if reads.fetch_add(1, Ordering::SeqCst) == 0 {
            resumable(stream, "1", &turn_happened("a", SESSION));
            resumable(stream, "2", &turn_happened("b", SESSION));
            return;
        }
        resumable(stream, "3", &turn_happened("a", SESSION));
        resumable(stream, "4", &turn_happened("c", OTHER));
        wait_for_close(stream);
    });
    let runtime = runtime();
    let mut feed = feed(&service);
    assert_eq!(next(&runtime, &mut feed), MISSED);
    assert_eq!(ids(&runtime, &mut feed, 2), ["a", "b"]);
    assert_eq!(next(&runtime, &mut feed), RESUMED);
    assert_eq!(ids(&runtime, &mut feed, 1), ["c"]);
    service.received();
    assert_eq!(service.received().header("last-event-id"), Some("2"));
}

#[test]
fn a_feed_that_breaks_before_its_first_event_says_that_it_may_have_missed_some() {
    let reads = AtomicUsize::new(0);
    let service = Service::handled(move |_, stream| {
        open_events(stream);
        if reads.fetch_add(1, Ordering::SeqCst) == 0 {
            return end(stream);
        }
        wait_for_close(stream);
    });
    let runtime = runtime();
    let mut feed = feed(&service);
    for heard in [MISSED, MISSED] {
        assert_eq!(next(&runtime, &mut feed), heard);
    }
}

#[test]
fn a_cursor_the_service_forgot_starts_a_new_read_and_says_so() {
    let reads = AtomicUsize::new(0);
    let service = Service::handled(move |request, stream| {
        if request.header("last-event-id").is_some() {
            let (status, body) = problem(400, "unknown", "");
            let kind = "urn:standards-lab:problem:unknown-cursor";
            return respond(stream, status, &body.replace("about:blank", kind));
        }
        open_events(stream);
        let id = reads.fetch_add(1, Ordering::SeqCst).to_string();
        resumable(stream, &id, &turn_happened(&id, SESSION));
        if id == "1" {
            wait_for_close(stream);
        }
    });
    let runtime = runtime();
    let mut feed = feed(&service);
    assert_eq!(next(&runtime, &mut feed), MISSED);
    assert_eq!(ids(&runtime, &mut feed, 1), ["0"]);
    assert_eq!(next(&runtime, &mut feed), MISSED);
    assert_eq!(ids(&runtime, &mut feed, 1), ["1"]);
}

/// Also where it has to begin at the end again, as after an event it can't resume from.
#[test]
fn a_feed_that_was_lost_rests_for_as_long_as_the_stream_itself_said() {
    for last in ["", "data: it has no cursor\n\n"] {
        let service = Service::handled(move |_, stream| {
            open_events(stream);
            send(stream, format!("retry: 10000\n\n{last}"));
            end(stream);
        });
        let (runtime, client) = (runtime(), service.client());
        let once = Reconnect {
            attempts: 1,
            ..QUICK
        };
        let mut feed = Events::new(client.clone()).feed(once).unwrap();
        assert_eq!(next(&runtime, &mut feed), MISSED);
        assert!(matches!(next(&runtime, &mut feed), Heard::Lost(_)));
        // Its own first wait is a millisecond.
        runtime.block_on(async {
            let mut heard = pin!(feed.next());
            let mut late = pin!(pause(Duration::from_millis(100)));
            std::future::poll_fn(|context| {
                assert!(heard.as_mut().poll(context).is_pending(), "{last:?}");
                late.as_mut().poll(context)
            })
            .await;
        });
        assert_eq!(service.arrived().len(), 1, "{last:?}");
        client.try_again();
        assert_eq!(next(&runtime, &mut feed), MISSED, "{last:?}");
    }
}

#[test]
fn a_feed_that_cannot_connect_says_so_once_a_round_and_comes_back() {
    let reads = AtomicUsize::new(0);
    let service = Service::handled(move |_, stream| {
        if reads.fetch_add(1, Ordering::SeqCst) < 4 {
            let (status, body) = problem(503, "busy", "");
            return respond(stream, status, &body);
        }
        open_events(stream);
        wait_for_close(stream);
    });
    let runtime = runtime();
    let mut feed = feed(&service);
    assert_eq!(next(&runtime, &mut feed), Heard::Reconnecting);
    // It stays lost while it tries again, which is nothing new to tell.
    for _ in 0..2 {
        assert!(matches!(next(&runtime, &mut feed), Heard::Lost(_)));
    }
    assert_eq!(next(&runtime, &mut feed), MISSED);
    assert_eq!(service.arrived().len(), 5);
}
