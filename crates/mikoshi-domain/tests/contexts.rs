//! The operations on contexts, and what they make of the service's answers.

#[cfg(test)]
mod support;

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_domain::contexts::{
    Contents, Context, Contexts, FILTER_FIELDS, Move, Name, NewContext,
};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::{Filter, Op, Value};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::paging::{At, PageRequest};
use native_sdk::client::{Access, Options};
use native_sdk::error::Error as ServiceError;
use support::{
    ROOT, SHARE, Service, TOUR, condition, context, context_id, name, page, problem, root,
};

fn query_context(kind: &str, filter: &str) -> String {
    context(SHARE, ROOT, "q").replace(
        r#""kind":"explicit","filter":null"#,
        &format!(r#""kind":"{kind}","filter":{filter}"#),
    )
}

#[test]
fn the_root_is_the_one_context_with_no_parent() {
    let service = Service::new([
        (200, root()),
        (200, root().replace(ROOT, SHARE)),
        (200, context(ROOT, SHARE, "root")),
    ]);
    let contexts = Contexts::new(service.client());
    let found = service.wait(contexts.find(ContextId::ROOT)).unwrap();
    assert_eq!((found.id, found.parent), (ContextId::ROOT, None));
    assert_eq!(found.name.as_str(), "root");
    assert_eq!(found.contents, Contents::Explicit);
    assert_eq!(found.created.to_string(), "2026-12-19T16:03:28.196709Z");
    assert_eq!(service.line(), format!("get /api/contexts/{ROOT}"));
    for _ in 0..2 {
        let found = service.wait(contexts.find(ContextId::ROOT));
        assert!(
            matches!(&found, Err(Error::Service(ServiceError::Decode { detail, .. })) if detail.contains("only the root")),
            "{found:?}"
        );
    }
}

#[test]
fn children_are_read_a_page_at_a_time() {
    let service = Service::new([(200, page(&[context(SHARE, ROOT, "share")]))]);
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
        assert_eq!(read.items[0].parent, Some(ContextId::ROOT));
        assert_eq!(read.total, Some(1));
        assert_eq!(
            service.line(),
            format!("get /api/contexts/{ROOT}/children{sent}")
        );
    }
}

#[test]
fn every_child_can_be_read_by_following_the_pages() {
    let more = page(&[context(SHARE, ROOT, "share")])
        .replace(r#""more":false"#, r#""more":true,"next":"c""#);
    let service = Service::new([(200, more), (200, page(&[context(TOUR, ROOT, "tour")]))]);
    let mut pages =
        Contexts::new(service.client()).children_pages(ContextId::ROOT, NonZeroU16::new(1));
    let mut names = Vec::new();
    while let Some(page) = service.wait(pages.next()).unwrap() {
        names.extend(page.items.into_iter().map(|child| child.name.to_string()));
    }
    assert_eq!(names, ["share", "tour"]);
    assert_eq!(
        service.line(),
        format!("get /api/contexts/{ROOT}/children?size=1")
    );
    assert_eq!(
        service.line(),
        format!("get /api/contexts/{ROOT}/children?size=1&cursor=c")
    );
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
    let service = Service::new([(200, page(&sent))]);
    let contexts = Contexts::new(service.client());
    let read = service.wait(contexts.children(ContextId::ROOT, &PageRequest::default()));
    let read: Vec<Contents> = read
        .unwrap()
        .items
        .into_iter()
        .map(|c| c.contents)
        .collect();
    let [
        mirror,
        operator,
        value,
        shape,
        word,
        Contents::Query(Some(filter)),
        plain,
    ] = &read[..]
    else {
        panic!("{read:?}");
    };
    assert_eq!(mirror, &Contents::Unknown("mirror".into()));
    assert_eq!([operator, value, shape, word], [&Contents::Query(None); 4]);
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
fn a_broken_promise_fails_the_read_and_says_which() {
    for (broken, reason) in [
        (context("7", ROOT, "a"), "UUID"),
        (context(SHARE, ROOT, ""), "needs a name"),
        (
            context(SHARE, ROOT, "a").replace("2026-12-19T", "soon"),
            "isn't a time",
        ),
        (
            context(SHARE, ROOT, "a").replace(r#""kind":"explicit","#, ""),
            "missing field `kind`",
        ),
    ] {
        let service = Service::new([(200, page(&[context(TOUR, ROOT, "tour"), broken]))]);
        let contexts = Contexts::new(service.client());
        match service.wait(contexts.children(ContextId::ROOT, &PageRequest::default())) {
            Err(Error::Service(ServiceError::Decode { detail, .. })) => {
                assert!(detail.contains(reason), "{detail}");
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_path_goes_from_the_root_down() {
    let way = [
        root(),
        context(SHARE, ROOT, "share"),
        context(TOUR, SHARE, "tour"),
    ];
    let service = Service::new([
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
    assert_eq!(service.line(), format!("get /api/contexts/{TOUR}/path"));
}

#[test]
fn a_filter_is_what_makes_a_query_context() {
    let service = Service::new([(201, context(SHARE, ROOT, "a"))]);
    let contexts = Contexts::new(service.client());
    let explicit = NewContext {
        parent: ContextId::ROOT,
        name: name("a"),
        filter: None,
    };
    let made: Context = service.wait(contexts.create(&explicit)).unwrap();
    assert_eq!(made.id, context_id(SHARE));
    let request = service.received();
    assert_eq!(request.line, "post /api/contexts");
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
    service.wait(contexts.create(&query)).unwrap();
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
    let service = Service::new([problem(400, detail, ""), problem(400, "name is wrong", "")]);
    let contexts = Contexts::new(service.client());
    let conditions = vec![condition(FILTER_FIELDS, "route[eq]", "a"); 3];
    let filter = Some(Filter::new(conditions).unwrap());
    let new = NewContext {
        parent: ContextId::ROOT,
        name: name("a"),
        filter,
    };
    let refused = service.wait(contexts.create(&new)).unwrap_err();
    assert_eq!(
        refused,
        Error::Conditions {
            refused: vec![0, 2],
            detail: detail.into()
        }
    );
    let refused = service.wait(contexts.create(&new)).unwrap_err();
    assert!(
        matches!(refused, Error::Service(ServiceError::Refused(_))),
        "{refused:?}"
    );
}

#[test]
fn a_rename_and_a_move_answer_with_the_context_as_it_is_now() {
    let service = Service::new([(200, context(SHARE, TOUR, "b"))]);
    let contexts = Contexts::new(service.client());
    let share = context_id(SHARE);
    let renamed = service.wait(contexts.rename(share, &name("b"))).unwrap();
    assert_eq!(renamed.name, name("b"));
    let request = service.received();
    assert_eq!(
        (&*request.line, &*request.body),
        (&*format!("put /api/contexts/{SHARE}"), r#"{"name":"b"}"#)
    );
    for (new_name, sent) in [(None, "null"), (Some(name("b")), r#""b""#)] {
        let to = Move {
            parent: context_id(TOUR),
            name: new_name,
        };
        let moved = service.wait(contexts.relocate(share, &to)).unwrap();
        assert_eq!(moved.parent, Some(context_id(TOUR)));
        let request = service.received();
        assert_eq!(request.line, format!("post /api/contexts/{SHARE}/move"));
        assert_eq!(
            request.body,
            format!(r#"{{"parent_id":"{TOUR}","name":{sent}}}"#)
        );
    }
}

#[test]
fn a_delete_asks_again_when_the_count_is_another() {
    let unconfirmed = "the delete's confirmation does not match the context's descendants";
    let service = Service::new([
        problem(409, unconfirmed, r#","descendants":3"#),
        (204, String::new()),
        problem(409, "the root context is fixed", ""),
    ]);
    let contexts = Contexts::new(service.client());
    let share = context_id(SHARE);
    let first = service.wait(contexts.delete(share, 0));
    assert_eq!(first, Err(Error::Unconfirmed { descendants: 3 }));
    assert_eq!(service.wait(contexts.delete(share, 3)), Ok(()));
    let fixed = service
        .wait(contexts.delete(ContextId::ROOT, 0))
        .unwrap_err();
    assert_eq!(fixed.to_string(), "the root context is fixed");
    for sent in [format!("{SHARE}?confirm=0"), format!("{SHARE}?confirm=3")] {
        assert_eq!(service.line(), format!("delete /api/contexts/{sent}"));
    }
}

#[test]
fn a_read_only_client_sends_no_command() {
    let service = Service::new([(200, context(SHARE, ROOT, "a"))]);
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
    assert_eq!(service.wait(contexts.create(&new)).unwrap_err(), read_only);
    assert_eq!(
        service
            .wait(contexts.rename(share, &name("b")))
            .unwrap_err(),
        read_only
    );
    assert_eq!(
        service.wait(contexts.relocate(share, &to)).unwrap_err(),
        read_only
    );
    assert_eq!(
        service.wait(contexts.delete(share, 0)).unwrap_err(),
        read_only
    );
    assert!(service.is_done());
    assert!(service.wait(contexts.find(share)).is_ok());
}

#[test]
fn an_answer_over_the_clients_limit_is_not_read() {
    let service = Service::new([(200, page(&[context(SHARE, ROOT, &"n".repeat(500))]))]);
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
fn an_empty_name_is_refused_before_it_is_sent() {
    assert!(matches!(Name::new(""), Err(Error::Invalid(_))));
    assert_eq!(Name::new(" ").unwrap().as_str(), " ");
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
    send(contexts.create(new));
    send(contexts.rename(id, &new.name));
    send(contexts.relocate(id, to));
    send(contexts.delete(id, 0));
}
