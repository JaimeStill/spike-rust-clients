//! The service with no state and no UI, as a command line would use it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::support::service::{create, id, lines, name, pdf};
use mikoshi_domain::chat::SessionName;
use mikoshi_domain::contexts::Name;
use mikoshi_domain::error::Error;
use mikoshi_fixture::answers::{ROOT, SHARE, TOUR, problem};
use mikoshi_fixture::chat::numbered;
use mikoshi_fixture::server::{Service as Server, answer, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::command::Change;
use mikoshi_state::disk::Disk;
use mikoshi_state::request::{Answer, Expected, Outcome, Request, Trouble};
use mikoshi_state::service::{Options, Service};
use native_core::page::PageRequest;

fn service(server: &Server) -> Service {
    let pauses = vec![Duration::from_millis(1); 2];
    Service::new(
        Disk::none(server.client()),
        Options {
            pauses,
            ..Options::default()
        },
    )
}

#[test]
fn requests_go_in_and_answers_come_out() {
    let store = Store::usual();
    let server = store.serve(|_, _| false);
    let (service, runtime) = (service(&server), runtime());
    let path = runtime.block_on(service.answer(Request::Path(id(TOUR))));
    let Answer::Path(Ok(path)) = path else {
        panic!("{path:?}");
    };
    let names: Vec<&str> = path.names().map(Name::as_str).collect();
    assert_eq!(names, ["share", "tour"]);
    let items = Request::Covered(id(TOUR), PageRequest::default());
    let Answer::Covered(Ok(covered)) = runtime.block_on(service.answer(items)) else {
        panic!("no items");
    };
    assert_eq!(covered.page.items.len(), 2);
    server.arrived();

    let rename = Change::RenameContext(id(TOUR), name("b"));
    let renamed = runtime.block_on(service.change(&rename, None));
    let Ok(Outcome::Altered { before, after }) = renamed else {
        panic!("{renamed:?}");
    };
    assert_eq!((before.name(), after.name()), (&name("tour"), &name("b")));
    // Someone else gives it back the name it had.
    store.contexts.rename(TOUR, "tour").unwrap();
    let expected = Expected::Left(after);
    let refused = runtime.block_on(service.change(&rename, Some(&expected)));
    assert_eq!(refused, Err(Trouble::Changed { now: before }));
    assert_eq!(lines(&server).len(), 1);
}

/// What stands before the service, such as a proxy, may have passed a change on. And the service's own failure can come
/// after it has stored one: it answers 500 to whatever it didn't expect, and 503 to a connection lost while it stored.
#[test]
fn only_a_refusal_shows_that_a_change_was_not_done() {
    let page = || "<html>Bad Gateway</html>".to_owned();
    let own = |status, detail| problem(status, detail, "").1;
    let answers = [
        (502, page(), true),
        (504, page(), true),
        (503, page(), true),
        (502, own(502, "upstream").replace("instance", "at"), true),
        (503, own(503, "upstream").replace("instance", "at"), true),
        (500, own(500, ""), true),
        (503, own(503, ""), true),
        // It says why it won't, so it hasn't begun.
        (503, own(503, "no agent is configured"), false),
        (422, own(422, "too long"), false),
        (429, page(), false),
        (403, page(), false),
    ];
    let changes = [
        Change::RenameSession(
            id(TOUR),
            numbered(1).parse().unwrap(),
            SessionName::new("b").unwrap(),
        ),
        Change::RemoveRule(id(TOUR), numbered(2).parse().unwrap()),
        Change::DeleteItem(numbered(3).parse().unwrap()),
        Change::RenameContext(id(TOUR), name("b")),
        create("new"),
    ];
    for (status, body, may_be_done) in answers {
        let media_type = match body.starts_with('{') {
            true => "application/problem+json",
            false => "text/html",
        };
        for change in &changes {
            let sent = body.clone();
            let server = Store::usual().serve(move |request, stream| {
                let is_write = !request.line.starts_with("GET");
                if is_write {
                    answer(stream, &format!("{status} T"), media_type, &sent);
                }
                is_write
            });
            let failed = runtime().block_on(service(&server).change(change, None));
            let failed = failed.unwrap_err();
            assert!(matches!(failed, Trouble::Failed(_)), "{failed:?}");
            assert_eq!(failed.may_be_done(), may_be_done, "{status} {body}");
            let says_so = failed.to_string().starts_with("It may have been done. ");
            assert_eq!(says_so, may_be_done, "{failed}");
        }
    }
}

#[test]
fn a_change_whose_first_read_fails_says_that_nothing_was_sent() {
    let server = Server::handled(|_, _| {});
    let rename = Change::RenameContext(id(TOUR), name("b"));
    let failed = runtime().block_on(service(&server).change(&rename, None));
    let failed = failed.unwrap_err();
    assert!(
        matches!(failed, Trouble::NotSent(Error::Service(_))),
        "{failed:?}"
    );
    assert!(!failed.may_be_done());
    assert_eq!(lines(&server), [""; 0]);
}

/// The service itself guards a delete by its count alone.
#[test]
fn a_delete_of_what_is_not_as_it_was_shown_is_not_sent() {
    let store = Store::usual();
    let server = store.serve(|_, _| false);
    let (service, runtime) = (service(&server), runtime());
    let delete = Change::DeleteContext {
        context: id(TOUR),
        descendants: 0,
    };
    let shown = |parent: &str, name: &str| Expected::Shown {
        parent: id(parent),
        name: name.to_owned(),
    };
    for stale in [shown(SHARE, "tours"), shown(ROOT, "tour")] {
        let left = runtime.block_on(service.change(&delete, Some(&stale)));
        assert!(matches!(left, Err(Trouble::Changed { .. })), "{left:?}");
    }
    let item = Change::DeleteItem(pdf());
    let places = match runtime.block_on(service.answer(Request::Item(pdf()))) {
        Answer::Item(detail) => detail.unwrap().item.placements,
        other => panic!("{other:?}"),
    };
    let mut more = places.clone();
    more.push(id(ROOT));
    more.sort_unstable();
    let placed = |places: &[mikoshi_domain::id::ContextId], names: &[&str]| Expected::Placed {
        places: places.to_vec(),
        names: vec![(places[0], names.iter().map(ToString::to_string).collect())],
    };
    let called: Vec<String> = match runtime.block_on(service.answer(Request::Path(places[0]))) {
        Answer::Path(path) => path.unwrap().names().map(ToString::to_string).collect(),
        other => panic!("{other:?}"),
    };
    let called: Vec<&str> = called.iter().map(String::as_str).collect();
    // One context too many, and the same by a name that one of them no longer has.
    for stale in [placed(&more, &called), placed(&places, &["other"])] {
        let left = runtime.block_on(service.change(&item, Some(&stale)));
        let is_told = matches!(&left, Err(Trouble::PlacedAnew { now, .. }) if *now == places);
        assert!(is_told, "{left:?}");
    }
    assert_eq!(lines(&server), [""; 0], "nothing was sent");
    let gone = runtime.block_on(service.change(&item, Some(&placed(&places, &called))));
    assert_eq!(gone, Ok(Outcome::ItemDeleted));
    let gone = runtime.block_on(service.change(&delete, Some(&shown(SHARE, "tour"))));
    assert_eq!(gone, Ok(Outcome::Deleted));
}

/// A context that holds the item can go between the read of the item and that of the context's name. The item is there.
#[test]
fn an_item_whose_context_goes_as_it_is_deleted_is_not_called_gone() {
    let store = Store::usual();
    let server = store.serve(|request, stream| {
        let is_path = request.line.starts_with("GET /api/contexts/");
        if is_path {
            let (_, body) = problem(404, "context not found", "");
            answer(stream, "404 Not Found", "application/problem+json", &body);
        }
        is_path
    });
    let (service, runtime) = (service(&server), runtime());
    let places = match runtime.block_on(service.answer(Request::Item(pdf()))) {
        Answer::Item(detail) => detail.unwrap().item.placements,
        other => panic!("{other:?}"),
    };
    let expected = Expected::Placed {
        names: vec![(places[0], vec!["share".to_owned()])],
        places,
    };
    let left = runtime.block_on(service.change(&Change::DeleteItem(pdf()), Some(&expected)));
    assert!(matches!(left, Err(Trouble::PlacedAnew { .. })), "{left:?}");
    assert_eq!(lines(&server), [""; 0], "nothing was sent");
}

/// A name that got no answer is asked for again, as any read is: a rule would say of a context that is there that it may be
/// gone, until something else had the rules read again.
#[test]
fn a_path_that_gets_no_answer_at_first_is_asked_for_again() {
    let left = AtomicU32::new(2);
    let server = Store::usual().serve(move |request, _| {
        let is_path = request.line.contains(TOUR);
        is_path
            && left
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |it| it.checked_sub(1))
                .is_ok()
    });
    let asked = Request::Names(pdf(), vec![id(TOUR)], Vec::new());
    let names = match runtime().block_on(service(&server).answer(asked)) {
        Answer::Names(names) => names,
        other => panic!("{other:?}"),
    };
    assert_eq!(names.contexts.len(), 1, "{names:?}");
    assert_eq!(server.arrived().len(), 3);
}

/// What can't be read may still be there, so only what the service has no more is called gone.
#[test]
fn names_say_what_is_gone_and_leave_out_what_cannot_be_read() {
    let server = Store::usual().serve(|request, stream| {
        let breaks = request.line.contains(&numbered(8));
        if breaks {
            answer(stream, "500 Broken", "application/json", "{}");
        }
        breaks
    });
    let there = id(TOUR);
    let [gone, broken] = [7, 8].map(numbered);
    let contexts = vec![there, id(&gone), id(&broken)];
    let items = vec![pdf(), gone.parse().unwrap(), broken.parse().unwrap()];
    let asked = Request::Names(pdf(), contexts, items);
    let names = match runtime().block_on(service(&server).answer(asked)) {
        Answer::Names(names) => names,
        other => panic!("{other:?}"),
    };
    let known: Vec<_> = names.contexts.iter().map(|(id, _)| *id).collect();
    assert_eq!((known, names.gone.contexts), (vec![there], vec![id(&gone)]));
    let known: Vec<_> = names.items.iter().map(|(id, _)| *id).collect();
    let gone = vec![gone.parse().unwrap()];
    assert_eq!((known, names.gone.items), (vec![pdf()], gone));
}
