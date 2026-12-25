//! The operations on contexts, and what they make of the service's answers.

use native_fixture::server::once;
use std::num::{NonZeroU16, NonZeroU64};

use crate::support::tree::{keeps_its_rules, lists_keep_their_rules};
use crate::support::{
    ROOT, SHARE, Service, TOUR, condition, context, context_id, name, page, problem, root,
};
use mikoshi_domain::contexts::{
    Contents, Context, ContextParts, Contexts, FILTER_FIELDS, Move, Name, NewContext,
};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::{Filter, Op, Value};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_fixture::pages::USUAL;
use mikoshi_fixture::server::Received;
use mikoshi_fixture::store::Store;
use native_core::error::Error as ServiceError;
use native_core::page::{At, PageRequest};
use native_core::request::Access;
use native_http::client::Options;

fn query_context(kind: &str, filter: &str) -> String {
    context(SHARE, ROOT, "q").replace(
        r#""kind":"explicit","filter":null"#,
        &format!(r#""kind":"{kind}","filter":{filter}"#),
    )
}

#[test]
fn the_root_is_the_one_context_with_no_parent() {
    let service = Service::answering([
        (200, root()),
        (200, root().replace(ROOT, SHARE)),
        (200, context(ROOT, SHARE, "root")),
    ]);
    let contexts = Contexts::new(service.client());
    let found = service.wait(contexts.find(ContextId::ROOT)).unwrap();
    assert_eq!((found.id(), found.parent()), (ContextId::ROOT, None));
    assert_eq!(found.name().as_str(), "root");
    assert_eq!(found.contents(), &Contents::Explicit);
    assert_eq!(found.created().to_string(), "2026-12-19T16:03:28.196709Z");
    assert_eq!(service.line(), format!("GET /api/contexts/{ROOT}"));
    for _ in 0..2 {
        let found = service.wait(contexts.find(ContextId::ROOT));
        assert!(
            matches!(&found, Err(Error::Service(ServiceError::Decode { detail, .. })) if detail.contains("The root alone")),
            "{found:?}"
        );
    }
}

#[test]
fn children_are_read_a_page_at_a_time() {
    let service = Service::answering([(200, page(&[context(SHARE, ROOT, "share")]))]);
    let contexts = Contexts::new(service.client());
    let size = NonZeroU16::new(50);
    let number = NonZeroU64::new(3).unwrap();
    for (request, sent) in [
        (PageRequest::default(), ""),
        (
            PageRequest {
                at: At::After("a b".into()),
                size,
            },
            "?cursor=a%20b&size=50",
        ),
        (
            PageRequest {
                at: At::Number(number),
                size: None,
            },
            "?page=3",
        ),
    ] {
        let read = service
            .wait(contexts.children(ContextId::ROOT, &request))
            .unwrap();
        assert_eq!(
            read.items[0].as_ref().unwrap().parent(),
            Some(ContextId::ROOT)
        );
        assert_eq!(read.total, Some(1));
        assert_eq!(
            service.line(),
            format!("GET /api/contexts/{ROOT}/children{sent}")
        );
    }
}

#[test]
fn what_a_newer_service_adds_does_not_hide_the_rest_of_the_list() {
    let sent = [
        query_context("mirror", r#"{"of":"elsewhere"}"#),
        query_context(
            "query",
            r#"[{"field":"route","op":"between","value":["a","b"]}]"#,
        ),
        query_context(
            "query",
            r#"[{"field":"route","op":"eq","value":{"any":1}}]"#,
        ),
        query_context("query", r#"{"any":[]}"#),
        query_context("query", r#"[{"field":"volume","op":"eq","value":1}]"#),
        query_context(
            "query",
            r#"[{"field":"duration","op":"eq","value":"long"}]"#,
        ),
        query_context("query", r#"[{"field":"route","op":"in","value":["a,b"]}]"#),
        query_context(
            "query",
            r#"[{"field":"route","op":"in","value":["a"]},{"field":"kind","op":"null","value":"a"}]"#,
        ),
        query_context(
            "query",
            r#"[{"field":"route","op":"matches","value":"a.*"}]"#,
        ),
        query_context(
            "query",
            r#"[{"field":"route","op":"in","value":["audio","video"]},{"field":"duration","op":"gt","value":120},{"field":"kind","op":"null"}]"#,
        ),
        context(TOUR, ROOT, "tour").replace(r#""name""#, r#""color":"red","name""#),
    ];
    let service = Service::answering([(200, page(&sent))]);
    let contexts = Contexts::new(service.client());
    let read = service.wait(contexts.children(ContextId::ROOT, &PageRequest::default()));
    let read: Vec<Contents> = read
        .unwrap()
        .items
        .into_iter()
        .map(|c| c.unwrap().contents().clone())
        .collect();
    let [
        mirror,
        unreadable @ ..,
        Contents::Query(Some(filter)),
        plain,
    ] = &read[..]
    else {
        panic!("{read:?}");
    };
    assert!(matches!(mirror, Contents::Unknown(word) if word.as_str() == "mirror"));
    assert_eq!(unreadable, vec![Contents::Query(None); 8]);
    assert_eq!(plain, &Contents::Explicit);
    let text = |text: &str| Value::Text(text.into());
    let conditions: Vec<_> = filter
        .conditions()
        .iter()
        .map(|c| (c.field(), c.op(), c.values().to_vec()))
        .collect();
    assert_eq!(
        conditions,
        [
            ("route", Op::In, vec![text("audio"), text("video")]),
            ("duration", Op::Gt, vec![Value::Number(120.0)]),
            ("kind", Op::Null, vec![]),
        ]
    );
}

#[test]
fn a_child_that_breaks_a_promise_costs_its_own_row_and_says_why() {
    let share = Some(context_id(SHARE));
    for (broken, id, reason) in [
        (context("7", ROOT, "a"), None, "UUID"),
        ("7".to_owned(), None, "invalid type"),
        (context(SHARE, ROOT, ""), share, "needs a name"),
        (context(SHARE, "", "a"), share, "UUID"),
        (root().replace(ROOT, SHARE), share, "The root alone"),
        (
            context(SHARE, ROOT, "a").replace("2026-12-19T", "soon"),
            share,
            "isn't a time",
        ),
        (
            context(SHARE, ROOT, "a").replace(r#""kind":"explicit","#, ""),
            share,
            "missing field `kind`",
        ),
    ] {
        let tour = context(TOUR, ROOT, "tour");
        let more = page(&[tour.clone(), broken.clone(), tour])
            .replace(r#""more":false"#, r#""more":true,"next":"c""#);
        let service = Service::answering([(200, more), (200, broken)]);
        let contexts = Contexts::new(service.client());
        let first = PageRequest::default();
        let read = service
            .wait(contexts.children(ContextId::ROOT, &first))
            .unwrap();
        assert!(first.following(&read).unwrap().is_some());
        let [Ok(_), Err(unreadable), Ok(_)] = &read.items[..] else {
            panic!("{read:?}");
        };
        assert_eq!(unreadable.id, id);
        assert!(unreadable.reason.contains(reason), "{unreadable}");
        let alone = service.wait(contexts.find(context_id(SHARE)));
        assert!(
            matches!(alone, Err(Error::Service(ServiceError::Decode { .. }))),
            "{alone:?}"
        );
    }
}

#[test]
fn a_list_whose_envelope_is_broken_fails_whole() {
    let tour = context(TOUR, ROOT, "tour");
    for (right, wrong) in [
        (r#""more":false"#, r#""more":7"#),
        (r#""items":["#, r#""items":7,"x":["#),
    ] {
        let service =
            Service::answering([(200, page(std::slice::from_ref(&tour)).replace(right, wrong))]);
        let contexts = Contexts::new(service.client());
        let read = service.wait(contexts.children(ContextId::ROOT, &PageRequest::default()));
        assert!(
            matches!(read, Err(Error::Service(ServiceError::Decode { .. }))),
            "{read:?}"
        );
    }
}

#[test]
fn a_context_is_only_made_whole() {
    let made = |id: &str, parent: Option<&str>| {
        Context::new(ContextParts {
            id: context_id(id),
            parent: parent.map(context_id),
            name: name("a"),
            contents: Contents::Explicit,
            created: "2026-12-19T16:03:28Z".parse().unwrap(),
        })
    };
    assert!(made(ROOT, None).is_ok() && made(SHARE, Some(ROOT)).is_ok());
    for broken in [made(ROOT, Some(SHARE)), made(SHARE, None)] {
        assert!(matches!(broken, Err(Error::Invalid(_))), "{broken:?}");
    }
}

#[test]
fn what_is_gone_is_told_from_other_refusals() {
    let service = Service::answering([
        problem(404, "", ""),
        problem(409, "a sibling context already has that name", ""),
        problem(503, "", ""),
        (404, "<h1>Not Found</h1>".to_owned()),
        (404, r#"{"status":404,"title":"Not Found"}"#.to_owned()),
    ]);
    let contexts = Contexts::new(service.client());
    let refused = || {
        service
            .wait(contexts.rename(context_id(SHARE), &name("b"), &once()))
            .unwrap_err()
    };
    let told = [(); 5]
        .map(|()| refused())
        .map(|error| (error.is_gone(), error.is_transient()));
    let expected = [
        (true, false),
        (false, false),
        (false, true),
        (false, false),
        (false, false),
    ];
    assert_eq!(told, expected);
}

#[test]
fn a_path_goes_from_the_root_down() {
    let way = [
        root(),
        context(SHARE, ROOT, "share"),
        context(TOUR, SHARE, "tour"),
    ];
    let service = Service::answering([
        (200, format!("[{}]", way.join(","))),
        (200, format!("[{}]", root())),
        (200, "[]".to_owned()),
        (200, format!("[{}]", way[1..].join(","))),
        (200, format!("[{},{}]", way[0], way[2])),
    ]);
    let contexts = Contexts::new(service.client());
    let read = || service.wait(contexts.path(context_id(TOUR)));
    let path = read().unwrap();
    let names: Vec<&str> = path.names().map(Name::as_str).collect();
    assert_eq!(names, ["share", "tour"]);
    assert!(path.passes(context_id(SHARE)) && path.passes(ContextId::ROOT));
    let root = read().unwrap();
    assert!(root.names().next().is_none() && !root.passes(context_id(SHARE)));
    for _ in 0..3 {
        let broken = read();
        assert!(
            matches!(broken, Err(Error::Service(ServiceError::Decode { .. }))),
            "{broken:?}"
        );
    }
    assert_eq!(service.line(), format!("GET /api/contexts/{TOUR}/path"));
}

#[test]
fn a_filter_is_what_makes_a_query_context() {
    let service = Service::answering([(201, context(SHARE, ROOT, "a"))]);
    let contexts = Contexts::new(service.client());
    let explicit = NewContext {
        parent: ContextId::ROOT,
        name: name("a"),
        filter: None,
    };
    let made: Context = service.wait(contexts.create(&explicit, &once())).unwrap();
    assert_eq!(made.id(), context_id(SHARE));
    let request = service.received();
    assert_eq!(request.line, "POST /api/contexts");
    assert_eq!(
        request.body,
        format!(r#"{{"parent_id":"{ROOT}","name":"a","kind":"explicit","filter":null}}"#)
    );

    let filter = Filter::new(vec![
        condition(FILTER_FIELDS, "route[in]", "audio, video"),
        condition(FILTER_FIELDS, "duration[gt]", "120"),
        condition(FILTER_FIELDS, "kind[notnull]", ""),
    ]);
    let query = NewContext {
        filter: Some(filter.unwrap()),
        ..explicit
    };
    service.wait(contexts.create(&query, &once())).unwrap();
    assert_eq!(
        service.received().body,
        format!(
            r#"{{"parent_id":"{ROOT}","name":"a","kind":"query","filter":[{{"field":"route","op":"in","value":["audio","video"]}},{{"field":"duration","op":"gt","value":120.0}},{{"field":"kind","op":"notnull"}}]}}"#
        )
    );
}

#[test]
fn a_create_says_which_conditions_were_refused() {
    let detail = "invalid context: filter[2]: query: unknown field\ninvalid context: filter[0]: query: invalid value\nfilter[9]: none such";
    let service = Service::answering([problem(400, detail, ""), problem(400, "name is wrong", "")]);
    let contexts = Contexts::new(service.client());
    let conditions = vec![condition(FILTER_FIELDS, "route[eq]", "a"); 3];
    let filter = Some(Filter::new(conditions).unwrap());
    let new = NewContext {
        parent: ContextId::ROOT,
        name: name("a"),
        filter,
    };
    let refused = service.wait(contexts.create(&new, &once())).unwrap_err();
    assert_eq!(
        refused,
        Error::Conditions {
            refused: vec![0, 2],
            detail: format!("T: {detail}")
        }
    );
    let refused = service.wait(contexts.create(&new, &once())).unwrap_err();
    assert!(
        matches!(refused, Error::Service(ServiceError::Refused(_))),
        "{refused:?}"
    );
}

#[test]
fn a_rename_and_a_move_answer_with_the_context_as_it_is_now() {
    let service = Service::answering([(200, context(SHARE, TOUR, "b"))]);
    let contexts = Contexts::new(service.client());
    let share = context_id(SHARE);
    let renamed = service
        .wait(contexts.rename(share, &name("b"), &once()))
        .unwrap();
    assert_eq!(renamed.name(), &name("b"));
    let request = service.received();
    assert_eq!(
        (&*request.line, &*request.body),
        (&*format!("PUT /api/contexts/{SHARE}"), r#"{"name":"b"}"#)
    );
    for (new_name, sent) in [(None, "null"), (Some(name("b")), r#""b""#)] {
        let to = Move {
            parent: context_id(TOUR),
            name: new_name,
        };
        let moved = service
            .wait(contexts.relocate(share, &to, &once()))
            .unwrap();
        assert_eq!(moved.parent(), Some(context_id(TOUR)));
        let request = service.received();
        assert_eq!(request.line, format!("POST /api/contexts/{SHARE}/move"));
        assert_eq!(
            request.body,
            format!(r#"{{"parent_id":"{TOUR}","name":{sent}}}"#)
        );
    }
}

#[test]
fn a_delete_asks_again_when_the_count_is_another() {
    let unconfirmed = "the delete's confirmation does not match the context's descendants";
    let service = Service::answering([
        problem(409, unconfirmed, r#","descendants":3"#),
        (204, String::new()),
        problem(409, "the root context is fixed", ""),
    ]);
    let contexts = Contexts::new(service.client());
    let share = context_id(SHARE);
    let first = service.wait(contexts.delete(share, 0, &once()));
    assert_eq!(first, Err(Error::Unconfirmed { descendants: 3 }));
    assert_eq!(service.wait(contexts.delete(share, 3, &once())), Ok(()));
    let fixed = service
        .wait(contexts.delete(ContextId::ROOT, 0, &once()))
        .unwrap_err();
    assert_eq!(fixed.to_string(), "T: the root context is fixed.");
    for sent in [format!("{SHARE}?confirm=0"), format!("{SHARE}?confirm=3")] {
        assert_eq!(service.line(), format!("DELETE /api/contexts/{sent}"));
    }
}

#[test]
fn a_read_only_client_sends_no_command() {
    let service = Service::answering([(200, context(SHARE, ROOT, "a"))]);
    let contexts = Contexts::new(service.client_with(Access::ReadOnly, Options::default()));
    let (share, root) = (context_id(SHARE), ContextId::ROOT);
    let new = NewContext {
        parent: root,
        name: name("a"),
        filter: None,
    };
    let to = Move {
        parent: root,
        name: None,
    };
    let read_only = Error::Service(ServiceError::ReadOnly);
    assert_eq!(
        service.wait(contexts.create(&new, &once())).unwrap_err(),
        read_only
    );
    assert_eq!(
        service
            .wait(contexts.rename(share, &name("b"), &once()))
            .unwrap_err(),
        read_only
    );
    assert_eq!(
        service
            .wait(contexts.relocate(share, &to, &once()))
            .unwrap_err(),
        read_only
    );
    assert_eq!(
        service
            .wait(contexts.delete(share, 0, &once()))
            .unwrap_err(),
        read_only
    );
    assert!(service.is_done());
    assert!(service.wait(contexts.find(share)).is_ok());
}

#[test]
fn an_answer_over_the_clients_limit_is_not_read() {
    let service = Service::answering([(200, page(&[context(SHARE, ROOT, &"n".repeat(500))]))]);
    let options = Options {
        answer_limit: 500,
        ..Options::default()
    };
    let contexts = Contexts::new(service.client_with(Access::ReadOnly, options));
    let read = service.wait(contexts.children(ContextId::ROOT, &PageRequest::default()));
    assert_eq!(
        read,
        Err(Error::Service(ServiceError::TooLarge { limit: 500 }))
    );
}

#[test]
fn a_name_that_nobody_could_see_is_refused_before_it_is_sent_and_read_where_there_is_one() {
    for name in ["", " ", "\t \u{a0}"] {
        assert!(
            matches!(Name::new(name), Err(Error::Invalid(_))),
            "{name:?}"
        );
    }
    assert_eq!(
        Name::new(" a ").unwrap().as_str(),
        " a ",
        "it is kept as it is"
    );
    // Another client can have given it to a context that is there.
    assert_eq!(Name::try_from(" ".to_owned()).unwrap().as_str(), " ");
    assert!(matches!(
        Name::try_from(String::new()),
        Err(Error::Invalid(_))
    ));
}

#[allow(
    dead_code,
    reason = "it compiles only while every operation can be spawned"
)]
fn every_operation_is_send(contexts: &Contexts, new: &NewContext, to: &Move, page: &PageRequest) {
    fn send(_: impl Send) {}
    let id = new.parent;
    send(contexts.find(id));
    send(contexts.path(id));
    send(contexts.children(id, page));
    send(contexts.create(new, &once()));
    send(contexts.rename(id, &new.name, &once()));
    send(contexts.relocate(id, to, &once()));
    send(contexts.delete(id, 0, &once()));
}

#[test]
fn the_stand_in_keeps_the_rules_of_the_tree() {
    let service = Store::new(1, |it| it).serve(|_, _| false);
    let contexts = Contexts::new(service.client());
    service.wait(keeps_its_rules(&contexts, context_id(TOUR)));
}

#[test]
fn the_stand_in_keeps_the_rules_of_its_lists() {
    // The first item made has the last id.
    let store = Store::usual();
    store.add("c.txt", "text/plain", b"c", &[TOUR]);
    let item = store.add("d.txt", "text/plain", b"d", &[]).id;
    let contexts = store.contexts.clone();
    let top = contexts.create(ROOT, "top", None).unwrap().id;
    let service = store.serve(|_, _| false);
    let covering = context_id(SHARE);
    let item = item.parse().unwrap();
    service.wait(lists_keep_their_rules(
        &service.client(),
        context_id(&top),
        covering,
        item,
    ));
}

#[test]
fn the_stand_in_never_gives_an_id_twice() {
    let store = Store::new(1, |it| it);
    let first = store.contexts.create(ROOT, "a", None).unwrap();
    let last = store.contexts.create(ROOT, "b", None).unwrap();
    store.contexts.delete(&first.id, 0).unwrap();
    let next = store.contexts.create(ROOT, "c", None).unwrap();
    assert_ne!(next.id, last.id);

    let service = store.serve(|_, _| false);
    let items = Items::new(service.client());
    let first = store.add("a", "text/plain", b"a", &[]).id.parse().unwrap();
    let last = store.add("b", "text/plain", b"b", &[]).id;
    service.wait(items.delete(first, &once())).unwrap();
    assert_ne!(store.add("c", "text/plain", b"c", &[]).id, last);
}

#[test]
#[should_panic(expected = "names no parent_id")]
fn the_stand_in_fails_a_test_whose_request_lacks_a_field() {
    let request = Received {
        line: "POST /api/contexts".to_owned(),
        headers: Vec::new(),
        body: r#"{"name":"a"}"#.to_owned(),
        bytes: Vec::new(),
    };
    _ = Store::new(1, |it| it).contexts.answer(&request, USUAL);
}
