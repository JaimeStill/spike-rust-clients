//! The operations on items, and what they make of the service's answers.

use native_fixture::server::once;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use crate::support::{
    DIGEST, PDF, ROOT, Received, SHARE, Service, TOUR, context, context_id, item, page, pdf,
    problem, read, respond, root, runtime, wait_for_close,
};
use mikoshi_domain::contexts::{Contexts, Name};
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{
    IngestState, Item, ItemType, Items, Making, Origin, Provenance, Retried, size_in_words,
};
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_fixture::chat::TIME;
use mikoshi_fixture::ingest::{Run, story};
use native_core::error::Error as ServiceError;
use native_core::page::PageRequest;
use native_core::request::Access;
use native_http::client::{Client, Options};

fn analysis(origin: &str) -> String {
    let item = item(PDF, "answer.md").replace(r#""type":"file""#, r#""type":"analysis""#);
    let item = item.trim_end_matches('}');
    format!(
        r#"{item},"origin":{{"context_id":"{SHARE}","session_id":"{TOUR}","model":"m",{origin},"citations":[{{"handle":"c1","occurrences":[{{"item_id":"{PDF}","source":"vision","chunk":{{"source_text_sha256":"{DIGEST}","chunker":1,"index":0}},"span":{{"start":0,"end":8}}}}]}}]}}}}"#
    )
}

#[test]
fn an_item_is_read_with_its_metadata_and_placements() {
    let recording = item(PDF, "Café.ogg").replace(r#""duration":null"#, r#""duration":12.5"#);
    let service = Service::answering([(200, recording)]);
    let found = service
        .wait(Items::new(service.client()).find(pdf()))
        .unwrap();
    assert_eq!(found.origin, Provenance::None);
    let found = found.item;
    assert_eq!((found.id, found.item_type), (pdf(), ItemType::File));
    assert_eq!(
        (&*found.name, &*found.media_type),
        ("Café.ogg", "application/pdf")
    );
    assert_eq!(
        (found.sha256.to_string(), found.size),
        (DIGEST.into(), 745_752)
    );
    assert_eq!(
        (&*found.route, found.kind.as_deref()),
        ("document", Some("pdf"))
    );
    assert_eq!(found.duration, Some(Duration::from_millis(12_500)));
    assert_eq!(found.placements, [context_id(SHARE)]);
    assert_eq!(found.ingest, IngestState::Completed);
    assert_eq!(service.line(), format!("GET /api/items/{PDF}"));
}

#[test]
fn the_three_lists_are_read_by_page() {
    let service = Service::answering([(200, page(&[item(PDF, "a.pdf")]))]);
    let items = Items::new(service.client());
    let first = PageRequest::default();
    let digest: Sha256 = DIGEST.parse().unwrap();
    let all = service.wait(items.all(&first)).unwrap();
    assert_eq!(
        (all.items[0].as_ref().unwrap().id, all.total),
        (pdf(), Some(1))
    );
    service.wait(items.of_content(digest, &first)).unwrap();
    service
        .wait(items.covered(ContextId::ROOT, &first))
        .unwrap();
    assert_eq!(service.line(), "GET /api/items");
    assert_eq!(service.line(), format!("GET /api/items?sha256={DIGEST}"));
    assert_eq!(service.line(), format!("GET /api/contexts/{ROOT}/items"));
}

#[test]
fn words_a_newer_service_uses_are_kept_and_the_list_still_shows() {
    let newer = item(PDF, "a")
        .replace(r#""type":"file""#, r#""type":"mail","thread":7"#)
        .replace(r#""ingest":"completed""#, r#""ingest":"paused""#);
    let none = item(PDF, "b").replace(r#","ingest":"completed""#, "");
    let service = Service::answering([(200, page(&[newer, none, item(PDF, "c")]))]);
    let read = service.wait(Items::new(service.client()).all(&PageRequest::default()));
    let read: Vec<Item> = read
        .unwrap()
        .items
        .into_iter()
        .map(|item| item.unwrap())
        .collect();
    assert!(matches!(&read[0].item_type, ItemType::Unknown(word) if word.as_str() == "mail"));
    let paused = &read[0].ingest;
    assert_eq!(paused.as_str(), "paused");
    assert!(!paused.is_ended() && !paused.is_retryable());
    assert_eq!(read[1].ingest, IngestState::Pending);
    assert_eq!(read[2].ingest, IngestState::Completed);
}

#[test]
fn an_item_that_breaks_a_promise_costs_its_own_row_and_fails_its_own_read() {
    for (right, wrong) in [
        (DIGEST, "A642"),
        (r#""size":745752"#, r#""size":-1"#),
        (r#""duration":null"#, r#""duration":-1.5"#),
        (r#""name":"a","#, ""),
    ] {
        let broken = item(PDF, "a").replace(right, wrong);
        let service = Service::answering([
            (200, broken.clone()),
            (200, page(&[broken, item(PDF, "b")])),
        ]);
        let read = service.wait(Items::new(service.client()).find(pdf()));
        assert!(
            matches!(read, Err(Error::Service(ServiceError::Decode { .. }))),
            "{wrong}: {read:?}"
        );
        let read = service.wait(Items::new(service.client()).all(&PageRequest::default()));
        let read = read.unwrap().items;
        assert!(
            matches!(&read[..], [Err(broken), Ok(_)] if broken.id == Some(pdf())),
            "{read:?}"
        );
    }
}

#[test]
fn an_analysis_says_how_it_was_made() {
    let bound = format!(r#""target_context_id":"{TOUR}","instruction":"i","system_prompt":"s""#);
    let approval = format!(
        r#"{bound},"approval":{{"decision_id":"{PDF}","decided_at":"2026-12-19T16:03:28Z"}},"subagent_session_id":"{SHARE}","continues":"{PDF}""#
    );
    let service = Service::answering([
        (
            200,
            analysis(r#""turn_seq":2,"system_prompt":"s","messages":["why?"]"#),
        ),
        (
            200,
            analysis(r#""instruction":"i","schema":{"type":"object","b":1,"a":2}"#),
        ),
        (200, analysis(&bound)),
        (200, analysis(&approval)),
        (200, analysis(r#""turn_seq":2,"recipe":"new""#)),
    ]);
    let items = Items::new(service.client());
    let read = || -> Origin {
        let found = service.wait(items.find(pdf())).unwrap();
        assert_eq!(found.item.item_type, ItemType::Analysis);
        match found.origin {
            Provenance::Known(origin) => *origin,
            other => panic!("{other:?}"),
        }
    };
    let answer = read();
    assert_eq!((answer.context, &*answer.model), (context_id(SHARE), "m"));
    let cited = &answer.citations[0];
    assert_eq!(
        (&*cited.handle, &cited.occurrences[0].source),
        ("c1", &SourceKind::Vision)
    );
    match answer.making {
        Making::Answer { turn, messages, .. } => {
            assert_eq!((turn.get(), messages), (2, vec!["why?".into()]))
        }
        other => panic!("{other:?}"),
    }
    match read().making {
        Making::Extraction { schema, .. } => assert_eq!(schema, r#"{"type":"object","b":1,"a":2}"#),
        other => panic!("{other:?}"),
    }
    match read().making {
        Making::Bound {
            target,
            approval: None,
            subagent: None,
            ..
        } => assert_eq!(target, context_id(TOUR)),
        other => panic!("{other:?}"),
    }
    match read().making {
        Making::Bound {
            approval: Some(approval),
            subagent: Some(subagent),
            ..
        } => {
            assert_eq!(approval.request_id, None);
            assert_eq!(subagent.continues, Some(pdf()));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(read().making, Making::Unreadable);
}

#[test]
fn an_origin_that_cannot_be_read_leaves_its_item_readable() {
    let known = analysis(r#""turn_seq":2"#);
    let service = Service::answering([
        (
            200,
            known.replace(r#""model":"m""#, r#""model":{"name":"m"}"#),
        ),
        (200, known.replace(r#""chunker":1"#, r#""chunker":"new""#)),
        (200, item(PDF, "a").replacen('{', r#"{"origin":7,"#, 1)),
        (200, item(PDF, "a").replacen('{', r#"{"origin":null,"#, 1)),
    ]);
    let items = Items::new(service.client());
    let read = [(); 4].map(|()| service.wait(items.find(pdf())).unwrap());
    assert!(read.iter().all(|found| found.item.id == pdf()));
    let [.., nothing] = &read;
    assert_eq!(nothing.origin, Provenance::None);
    for found in &read[..3] {
        assert_eq!(found.origin, Provenance::Unreadable);
    }
}

#[test]
fn a_placement_is_asked_for_made_and_undone() {
    let query = "a query context's contents are what its filter selects";
    let service = Service::answering([
        (204, String::new()),
        problem(404, "the item is not placed in the context", ""),
        problem(503, "", ""),
        (204, String::new()),
        (204, String::new()),
        problem(409, query, ""),
    ]);
    let items = Items::new(service.client());
    let share = context_id(SHARE);
    let is_placed = || service.wait(items.is_placed(pdf(), share));
    assert_eq!((is_placed(), is_placed()), (Ok(true), Ok(false)));
    assert!(is_placed().unwrap_err().is_transient());
    assert_eq!(service.wait(items.place(pdf(), share, &once())), Ok(()));
    assert_eq!(service.wait(items.withdraw(pdf(), share, &once())), Ok(()));
    let refused = service
        .wait(items.place(pdf(), share, &once()))
        .unwrap_err();
    assert_eq!(
        (refused.to_string(), refused.is_transient()),
        (format!("T: {query}."), false)
    );
    for verb in ["GET", "GET", "GET", "PUT", "DELETE", "PUT"] {
        assert_eq!(
            service.line(),
            format!("{verb} /api/contexts/{SHARE}/items/{PDF}")
        );
    }
}

#[test]
fn an_item_is_deleted_and_an_ingest_retried() {
    let retried =
        format!(r#"{{"sha256":"{DIGEST}","profile":"standard@v1","state":"pending","retries":1}}"#);
    let refusal = "only a failed, cancelled, or incomplete ingest is retried";
    let service = Service::answering([
        (204, String::new()),
        (202, retried),
        problem(409, refusal, r#","state":"running""#),
        problem(404, "the item's content has no ingest record", ""),
    ]);
    let items = Items::new(service.client());
    assert_eq!(service.wait(items.delete(pdf(), &once())), Ok(()));
    let retry = || service.wait(items.retry(pdf(), &once()));
    let expected = Retried {
        sha256: DIGEST.parse().unwrap(),
        profile: "standard@v1".into(),
        state: IngestState::Pending,
        retries: 1,
    };
    assert_eq!(retry(), Ok(expected));
    assert_eq!(
        retry(),
        Err(Error::NotRetryable {
            state: IngestState::Running
        })
    );
    assert!(matches!(
        retry(),
        Err(Error::Service(ServiceError::Refused(_)))
    ));
    assert_eq!(service.line(), format!("DELETE /api/items/{PDF}"));
    assert_eq!(
        service.line(),
        format!("POST /api/items/{PDF}/ingest/retry")
    );
}

#[test]
fn a_read_only_client_sends_no_command() {
    let service = Service::answering([(204, "")]);
    let items = Items::new(service.client_with(Access::ReadOnly, Options::default()));
    let read_only = Err(Error::Service(ServiceError::ReadOnly));
    let share = context_id(SHARE);
    assert_eq!(service.wait(items.place(pdf(), share, &once())), read_only);
    assert_eq!(
        service.wait(items.withdraw(pdf(), share, &once())),
        read_only
    );
    assert_eq!(service.wait(items.delete(pdf(), &once())), read_only);
    assert_eq!(
        service.wait(items.retry(pdf(), &once())).err(),
        read_only.err()
    );
    assert!(service.is_done());
}

#[test]
fn an_item_listed_from_below_says_where_it_is() {
    let path = |contexts: &[String]| (200, format!("[{}]", contexts.join(",")));
    let (share, tour) = (context(SHARE, ROOT, "share"), context(TOUR, SHARE, "tour"));
    let service = Service::answering([
        (200, item(PDF, "a")),
        path(&[root(), share.clone()]),
        path(&[root(), share, tour]),
    ]);
    let item = service
        .wait(Items::new(service.client()).find(pdf()))
        .unwrap()
        .item;
    let contexts = Contexts::new(service.client());
    let to_share = service.wait(contexts.path(context_id(SHARE))).unwrap();
    let to_tour = service.wait(contexts.path(context_id(TOUR))).unwrap();
    let paths = [to_tour, to_share];
    let names = |found: Option<&mikoshi_domain::contexts::Path>| -> Option<Vec<String>> {
        found.map(|path| path.names().map(Name::to_string).collect())
    };
    assert_eq!(
        names(item.placed_below(ContextId::ROOT, &paths)),
        Some(vec!["share".into()])
    );
    assert_eq!(names(item.placed_below(context_id(SHARE), &paths)), None);
    assert_eq!(names(item.placed_below(context_id(TOUR), &paths)), None);
    assert_eq!(names(item.placed_below(ContextId::ROOT, &paths[..1])), None);
}

#[test]
fn items_are_read_together_and_given_in_the_order_they_were_asked_for() {
    const ASKED: usize = 5;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        loop {
            let mut waiting: Vec<(Received, TcpStream)> = (0..ASKED)
                .map(|_| listener.accept().unwrap().0)
                .map(|mut stream| (read(&mut stream).unwrap(), stream))
                .collect();
            waiting.sort_by(|(a, _), (b, _)| b.line.cmp(&a.line));
            for (request, mut stream) in waiting {
                let id = request.line.strip_prefix("GET /items/").unwrap();
                let (status, body) = if id.ends_with("03") {
                    problem(404, "gone", "")
                } else {
                    (200, item(id, &id[34..]))
                };
                respond(&mut stream, status, &body);
                wait_for_close(&mut stream);
            }
        }
    });
    let ids: Vec<ItemId> = (0..ASKED)
        .map(|n| format!("{}{n:02}", &PDF[..34]).parse().unwrap())
        .collect();
    let options = Options {
        request_timeout: Duration::from_secs(5),
        ..Options::default()
    };
    let items = Items::new(Client::new(&url, Access::ReadOnly, options).unwrap());
    let runtime = runtime();
    let found = runtime.block_on(items.find_each(&ids));
    let given: Vec<ItemId> = found.iter().map(|(id, _)| *id).collect();
    assert_eq!(given, ids);
    for (id, found) in found {
        match found {
            Ok(found) => assert_eq!(found.item.id, id),
            Err(error) => assert!(id == ids[3] && error.is_gone(), "{id}: {error}"),
        }
    }
    let asked = [&ids[..], &ids[..2]].concat();
    let names: Vec<_> = runtime
        .block_on(items.names(&asked, Duration::from_secs(20)))
        .into_iter()
        .map(|(id, name)| (id, name.ok()))
        .collect();
    let expected =
        ["00", "01", "02", "", "04"].map(|name| (!name.is_empty()).then(|| name.to_owned()));
    assert_eq!(names, ids.into_iter().zip(expected).collect::<Vec<_>>());
}

/// The service answers for one and never for the other. The names there are come all the same.
#[test]
fn a_name_that_is_not_read_within_the_limit_holds_up_no_other() {
    let service = Service::handled(|request, stream| {
        let (_, id) = request.line.split_once("/items/").unwrap();
        if id.ends_with("01") {
            wait_for_close(stream);
        } else {
            respond(stream, 200, &item(id, "read"));
        }
    });
    let ids = ["00", "01"].map(|n| format!("{}{n}", &PDF[..34]).parse().unwrap());
    let items = Items::new(service.client());
    let start = Instant::now();
    let names = service.wait(items.names(&ids, Duration::from_millis(500)));
    // The one read would end by itself, but much later.
    assert!(start.elapsed() < Options::default().request_timeout / 2);
    assert_eq!(names[0], (ids[0], Ok("read".to_owned())));
    let timed_out = Err(Error::Service(ServiceError::Timeout));
    assert_eq!(names[1], (ids[1], timed_out));
}

#[allow(
    dead_code,
    reason = "it compiles only while every operation can be spawned"
)]
fn every_operation_is_send(
    items: &Items,
    id: ItemId,
    at: ContextId,
    sha: Sha256,
    page: &PageRequest,
) {
    fn send(_: impl Send) {}
    send(items.find(id));
    send(items.find_each(&[]));
    send(items.names(&[], Duration::ZERO));
    send(items.all(page));
    send(items.of_content(sha, page));
    send(items.covered(at, page));
    send(items.is_placed(id, at));
    send(items.place(id, at, &once()));
    send(items.withdraw(id, at, &once()));
    send(items.delete(id, &once()));
    send(items.retry(id, &once()));
}

/// What the web client's `formatBytes` says of each, by Node's `Intl.NumberFormat`.
#[test]
fn a_size_is_said_as_the_web_client_says_it() {
    for (bytes, said) in [
        (0, "0\u{a0}bytes"),
        (1, "1\u{a0}byte"),
        (999, "999\u{a0}bytes"),
        (1000, "1\u{a0}kB"),
        (1049, "1\u{a0}kB"),
        (1050, "1.1\u{a0}kB"),
        (6_800_000, "6.8\u{a0}MB"),
        (108_300_000, "108.3\u{a0}MB"),
        (999_950, "1,000\u{a0}kB"),
        (1_250_000_000_000, "1.3\u{a0}TB"),
        (18_000_000_000_000_000_000, "18,000\u{a0}PB"),
    ] {
        assert_eq!(size_in_words(bytes), said);
    }
}

#[test]
fn what_happened_to_an_item_is_read_run_by_run() {
    let at = |second| format!("2026-12-19T16:03:{second:02}Z");
    let [began, done, ended] = [20, 21, 22].map(at);
    let first = Run {
        started: Some(&began),
        processed: Some(&done),
        ended: Some(&ended),
        outcome: Some("failed"),
        error: Some("the worker crashed"),
        ..Run::queued(0)
    };
    let runs = [
        first.json(),
        r#"{"retry":1,"batches":"many"}"#.to_owned(),
        Run {
            queued: None,
            outcome: Some("evaporated"),
            ..Run::queued(2)
        }
        .json(),
    ];
    let service = Service::answering([(200, story(DIGEST, Some("running"), &runs))]);
    let read = service.wait(Items::new(service.client()).story(pdf()));
    assert_eq!(service.line(), format!("GET /api/items/{PDF}/ingest"));
    let read = read.unwrap();
    assert_eq!(read.state, Some(IngestState::Running));
    assert_eq!(read.retries, 2);
    let [first, damaged, last] = &read.runs[..] else {
        panic!("{read:?}");
    };
    let first = first.as_ref().unwrap();
    assert_eq!(first.outcome, Some(IngestState::Failed));
    assert_eq!(first.ended, Some(ended.parse().unwrap()));
    assert_eq!(first.error.as_deref(), Some("the worker crashed"));
    assert_eq!(damaged.as_ref().unwrap_err().id, Some(1));
    let last = last.as_ref().unwrap();
    assert!((last.queued, last.started, last.ended) == (None, None, None));
    assert!(matches!(last.outcome, Some(IngestState::Unknown(_))));
}

#[test]
fn an_item_can_be_younger_than_all_that_happened_to_its_content() {
    let told = |ended: Option<&str>| {
        let run = Run {
            ended,
            ..Run::queued(0)
        };
        let service = Service::answering([(200, story(DIGEST, None, &[run.json()]))]);
        let read = service.wait(Items::new(service.client()).story(pdf()));
        read.unwrap().is_older_than_item()
    };
    assert!(told(Some("2026-12-01T00:00:00Z")));
    // It is the moment the item was made.
    assert!(!told(Some(TIME)));
    assert!(!told(None));
}

/// The service's own words tell an item that is gone from a service that has no such read.
#[test]
fn a_service_that_has_no_story_isnt_an_item_that_is_gone() {
    let service = Service::answering([
        problem(404, "", ""),
        problem(404, "the item does not exist", ""),
        (404, "<h1>Not Found</h1>".to_owned()),
    ]);
    let items = Items::new(service.client());
    let read = || service.wait(items.story(pdf())).unwrap_err();
    assert_eq!(read(), Error::Lacks(Lack::Story));
    assert!(read().is_gone());
    let other = read();
    assert!(
        !other.is_gone() && !matches!(other, Error::Lacks(_)),
        "{other}"
    );
}
