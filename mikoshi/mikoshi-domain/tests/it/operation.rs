//! Which commands a runner may send again, and what the answer to that says.

use crate::support::{SHARE, Service, problem};
use mikoshi_domain::contexts::Contexts;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::operation::Operation;
use native_fixture::server::once;

#[test]
fn what_would_make_or_start_two_is_not_sent_again() {
    use Operation::*;
    for operation in [
        RenameContext,
        MoveContext,
        DeleteContext,
        PlaceItem,
        WithdrawItem,
        DeleteItem,
        SaveSession,
        RemoveRule,
    ] {
        assert!(operation.is_repeatable(), "{operation:?}");
    }
    for operation in [
        CreateContext,
        RetryIngest,
        CreateSession,
        SendMessage,
        Decide,
        SaveAnswer,
        AddRule,
    ] {
        assert!(!operation.is_repeatable(), "{operation:?}");
    }
}

#[test]
fn only_a_delete_of_what_is_gone_was_done() {
    use Operation::*;
    let refused = |answer: (u16, String)| -> Error {
        let service = Service::answering([answer]);
        let id: ContextId = SHARE.parse().unwrap();
        service
            .wait(Contexts::new(service.client()).delete(id, 0, &once()))
            .unwrap_err()
    };
    let gone = refused(problem(404, "", ""));
    for (operation, done) in [
        (DeleteContext, true),
        (DeleteItem, true),
        (RemoveRule, true),
        (CreateContext, false),
        (RenameContext, false),
        (MoveContext, false),
        (PlaceItem, false),
        (WithdrawItem, false),
        (RetryIngest, false),
        (CreateSession, false),
        (SendMessage, false),
        (Decide, false),
        (SaveSession, false),
        (SaveAnswer, false),
        (AddRule, false),
    ] {
        assert_eq!(operation.was_done(&gone), done, "{operation:?}");
    }
    for answer in [
        (404, "<h1>Not Found</h1>".to_owned()),
        problem(409, "", r#","descendants":3"#),
        problem(503, "", ""),
    ] {
        let error = refused(answer);
        assert!(!DeleteContext.was_done(&error), "{error}");
    }
}
