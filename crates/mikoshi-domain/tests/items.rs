//! The operations on items, and what they make of the service's answers.

#[cfg(test)]
mod support;

use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use mikoshi_domain::contexts::{Contexts, Name};
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{IngestState, ItemType, Items, Making, Origin, Retried};
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::paging::PageRequest;
use native_sdk::client::{Access, Client, Options};
use native_sdk::error::Error as ServiceError;
use support::{
    DIGEST, PDF, ROOT, Received, SHARE, Service, TOUR, context, context_id, item, page, pdf,
    problem, read, respond, root, runtime,
};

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
    let service = Service::new([(200, recording)]);
    let found = service
        .wait(Items::new(service.client()).find(pdf()))
        .unwrap();
    assert_eq!(found.origin, None);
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
    assert_eq!(service.line(), format!("get /api/items/{PDF}"));
}

#[test]
fn the_three_lists_are_read_by_page() {
    let service = Service::new([(200, page(&[item(PDF, "a.pdf")]))]);
    let items = Items::new(service.client());
    let first = PageRequest::default();
    let digest: Sha256 = DIGEST.parse().unwrap();
    let all = service.wait(items.all(&first)).unwrap();
    assert_eq!((all.items[0].id, all.total), (pdf(), Some(1)));
    service.wait(items.of_content(digest, &first)).unwrap();
    service
        .wait(items.covered(ContextId::ROOT, &first))
        .unwrap();
    assert_eq!(service.line(), "get /api/items");
    assert_eq!(service.line(), format!("get /api/items?sha256={DIGEST}"));
    assert_eq!(service.line(), format!("get /api/contexts/{ROOT}/items"));
}

#[test]
fn words_a_newer_service_uses_are_kept_and_the_list_still_shows() {
    let newer = item(PDF, "a")
        .replace(r#""type":"file""#, r#""type":"mail","thread":7"#)
        .replace(r#""ingest":"completed""#, r#""ingest":"paused""#);
    let none = item(PDF, "b").replace(r#","ingest":"completed""#, "");
    let service = Service::new([(200, page(&[newer, none, item(PDF, "c")]))]);
    let read = service.wait(Items::new(service.client()).all(&PageRequest::default()));
    let read = read.unwrap().items;
    assert_eq!(read[0].item_type, ItemType::Unknown("mail".into()));
    let paused = &read[0].ingest;
    assert_eq!(paused.as_str(), "paused");
    assert!(!paused.is_ended() && !paused.is_retryable());
    assert_eq!(read[1].ingest, IngestState::Pending);
    assert_eq!(read[2].ingest, IngestState::Completed);
}

#[test]
fn an_item_that_breaks_a_promise_fails_the_read() {
    for (right, wrong) in [
        (DIGEST, "A642"),
        (r#""size":745752"#, r#""size":-1"#),
        (r#""duration":null"#, r#""duration":-1.5"#),
        (r#""name":"a","#, ""),
    ] {
        let service = Service::new([(200, item(PDF, "a").replace(right, wrong))]);
        let read = service.wait(Items::new(service.client()).find(pdf()));
        assert!(
            matches!(read, Err(Error::Service(ServiceError::Decode { .. }))),
            "{wrong}: {read:?}"
        );
    }
}

#[test]
fn an_analysis_says_how_it_was_made() {
    let bound = format!(r#""target_context_id":"{TOUR}","instruction":"i","system_prompt":"s""#);
    let approval = format!(
        r#"{bound},"approval":{{"decision_id":"{PDF}","decided_at":"2026-12-19T16:03:28Z"}},"subagent_session_id":"{SHARE}","continues":"{PDF}""#
    );
    let service = Service::new([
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
        found.origin.unwrap()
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
    assert_eq!(read().making, Making::Unknown);
}

#[test]
fn a_placement_is_asked_for_made_and_undone() {
    let query = "a query context's contents are what its filter selects";
    let service = Service::new([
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
    assert_eq!(service.wait(items.place(pdf(), share)), Ok(()));
    assert_eq!(service.wait(items.withdraw(pdf(), share)), Ok(()));
    let refused = service.wait(items.place(pdf(), share)).unwrap_err();
    assert_eq!(
        (refused.to_string(), refused.is_transient()),
        (query.into(), false)
    );
    for verb in ["get", "get", "get", "put", "delete", "put"] {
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
    let service = Service::new([
        (204, String::new()),
        (202, retried),
        problem(409, refusal, r#","state":"running""#),
        problem(404, "the item's content has no ingest record", ""),
    ]);
    let items = Items::new(service.client());
    assert_eq!(service.wait(items.delete(pdf())), Ok(()));
    let retry = || service.wait(items.retry(pdf()));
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
    assert_eq!(service.line(), format!("delete /api/items/{PDF}"));
    assert_eq!(
        service.line(),
        format!("post /api/items/{PDF}/ingest/retry")
    );
}

#[test]
fn a_read_only_client_sends_no_command() {
    let service = Service::new([(204, "")]);
    let items = Items::new(service.client_with(Access::ReadOnly, Options::default()));
    let read_only = Err(Error::Service(ServiceError::ReadOnly));
    let share = context_id(SHARE);
    assert_eq!(service.wait(items.place(pdf(), share)), read_only);
    assert_eq!(service.wait(items.withdraw(pdf(), share)), read_only);
    assert_eq!(service.wait(items.delete(pdf())), read_only);
    assert_eq!(service.wait(items.retry(pdf())).err(), read_only.err());
    assert!(service.is_done());
}

#[test]
fn an_item_listed_from_below_says_where_it_is() {
    let path = |contexts: &[String]| (200, format!("[{}]", contexts.join(",")));
    let (share, tour) = (context(SHARE, ROOT, "share"), context(TOUR, SHARE, "tour"));
    let service = Service::new([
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
fn items_are_read_eight_at_once_in_order_and_one_failure_stays_its_own() {
    const AT_ONCE: usize = 8;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let service = thread::spawn(move || {
        let batch = || -> Vec<_> {
            let connections = listener.incoming().take(AT_ONCE);
            let connections = connections.map(|stream| stream.unwrap());
            connections
                .map(|mut stream| (read(&mut stream).unwrap(), stream))
                .collect()
        };
        let answer = |batch: Vec<(Received, TcpStream)>| {
            for (request, mut stream) in batch {
                let id = request.line.trim_start_matches("get /items/");
                let (status, body) = if id.ends_with("03") {
                    problem(404, "gone", "")
                } else {
                    (200, item(id, id))
                };
                respond(&mut stream, status, &body);
            }
        };
        let first = batch();
        listener.set_nonblocking(true).unwrap();
        let ninth = listener.accept().map_err(|error| error.kind());
        listener.set_nonblocking(false).unwrap();
        answer(first);
        answer(batch());
        matches!(ninth, Err(ErrorKind::WouldBlock))
    });
    let ids: Vec<ItemId> = (0..AT_ONCE * 2)
        .map(|n| format!("{}{n:02}", &PDF[..34]).parse().unwrap())
        .collect();
    let options = Options {
        request_timeout: Duration::from_secs(5),
        ..Options::default()
    };
    let items = Items::new(Client::new(&url, Access::ReadOnly, options).unwrap());
    let found = runtime().block_on(items.find_each(&ids));
    let read: Vec<Option<ItemId>> = found
        .iter()
        .map(|found| found.as_ref().ok().map(|found| found.item.id))
        .collect();
    let mut expected: Vec<Option<ItemId>> = ids.into_iter().map(Some).collect();
    expected[3] = None;
    assert_eq!(read, expected);
    assert!(
        service.join().unwrap(),
        "a ninth was asked for with eight open"
    );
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
    send(items.all(page));
    send(items.of_content(sha, page));
    send(items.covered(at, page));
    send(items.is_placed(id, at));
    send(items.place(id, at));
    send(items.withdraw(id, at));
    send(items.delete(id));
    send(items.retry(id));
}
