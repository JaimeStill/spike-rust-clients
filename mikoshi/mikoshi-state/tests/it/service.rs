//! The service with no state and no UI, as a command line would use it.

use std::time::Duration;

use crate::support::service::{id, lines, moving, name, usual};
use mikoshi_domain::contexts::{Move, Name};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_fixture::answers::{SHARE, TOUR};
use mikoshi_fixture::server::{Service as Server, runtime};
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
    let server = Server::routed(usual);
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
