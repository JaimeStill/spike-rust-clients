//! The service with no state and no UI, as a command line would use it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::support::service::{create, id, lines, moving, name};
use mikoshi_domain::contexts::{Move, Name};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_fixture::answers::{SHARE, TOUR, problem};
use mikoshi_fixture::chat::numbered;
use mikoshi_fixture::server::{Service as Server, answer, respond, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::command::Change;
use mikoshi_state::disk::Disk;
use mikoshi_state::request::{Answer, Outcome, Request, Trouble};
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
    let expected = Some(&after);
    let refused = runtime.block_on(service.change(&rename, expected));
    assert_eq!(refused, Err(Trouble::Changed { now: before }));
    assert_eq!(lines(&server).len(), 1);
}

#[test]
fn a_move_that_got_no_answer_is_looked_up_before_it_is_sent_again() {
    let to = Move {
        parent: id(SHARE),
        name: None,
    };
    let change = Change::MoveContext(id(TOUR), to);
    for (works, sends) in [(true, 1), (false, 2)] {
        let server = moving(works, false);
        let moved = runtime().block_on(service(&server).change(&change, None));
        let Ok(Outcome::Altered { before, after }) = moved else {
            panic!("{moved:?}");
        };
        let parents = (before.parent(), after.parent());
        assert_eq!(parents, (Some(ContextId::ROOT), Some(id(SHARE))));
        assert_eq!(lines(&server).len(), sends);
    }
    let server = moving(true, true);
    let unsure = runtime().block_on(service(&server).change(&change, None));
    let unsure = unsure.unwrap_err();
    assert!(matches!(unsure, Trouble::Unsure(_)), "{unsure:?}");
    assert!(unsure.may_be_done());
}

/// What `change` comes to when its first attempt gets no answer and each later one gets `later`, or none.
fn after_no_answer(change: &Change, later: Option<(u16, String)>) -> Result<Outcome, Trouble> {
    let sent = AtomicUsize::new(0);
    let server = Server::handled(move |_, stream| {
        if sent.fetch_add(1, Ordering::SeqCst) > 0
            && let Some((status, body)) = &later
        {
            respond(stream, *status, body);
        }
    });
    let result = runtime().block_on(service(&server).change(change, None));
    assert!(lines(&server).len() > 1, "{change:?} was sent again");
    result
}

#[test]
fn a_refusal_of_a_change_sent_again_says_only_what_it_shows_of_the_first() {
    let delete = Change::DeleteContext {
        context: id(TOUR),
        descendants: 0,
    };
    let keep = Change::SaveSession(id(TOUR), numbered(1).parse().unwrap(), true);
    // It is gone, so the first deleted it.
    let gone = || Some(problem(404, "gone", ""));
    assert_eq!(after_no_answer(&delete, gone()), Ok(Outcome::Deleted));
    // Any other refusal doesn't say whether the first did.
    for change in [&delete, &keep] {
        let refused = after_no_answer(change, Some(problem(403, "no", "")));
        assert!(matches!(refused, Err(Trouble::Unsure(_))), "{refused:?}");
    }
    // One that says how things are now settles it: nothing was deleted, and nothing is there to keep.
    let counted = after_no_answer(&delete, Some(problem(409, "2", r#","descendants":2"#)));
    let unconfirmed = Error::Unconfirmed { descendants: 2 };
    assert_eq!(counted, Err(Trouble::Failed(unconfirmed)));
    let missing = after_no_answer(&keep, gone());
    assert!(matches!(missing, Err(Trouble::Failed(_))), "{missing:?}");
    // With no answer to any, nobody was refused.
    let silent = after_no_answer(&delete, None);
    assert!(matches!(silent, Err(Trouble::Failed(_))), "{silent:?}");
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
        Change::SaveSession(id(TOUR), numbered(1).parse().unwrap(), true),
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
            let says_so = failed.to_string().starts_with("It may have been done: ");
            assert_eq!(says_so, may_be_done, "{failed}");
        }
    }
}

#[test]
fn a_change_sent_again_carries_the_key_of_its_first_attempt() {
    let to = Move {
        parent: id(SHARE),
        name: None,
    };
    let change = Change::MoveContext(id(TOUR), to);
    let server = moving(false, false);
    let moved = runtime().block_on(service(&server).change(&change, None));
    assert!(moved.is_ok(), "{moved:?}");
    let writes = server
        .arrived()
        .into_iter()
        .filter(|it| it.line.starts_with("POST"));
    let keys: Vec<_> = writes
        .map(|it| it.header("idempotency-key").map(str::to_owned))
        .collect();
    let [Some(first), Some(again)] = keys.as_slice() else {
        panic!("{keys:?}");
    };
    assert_eq!(first, again, "one write, two attempts");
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
