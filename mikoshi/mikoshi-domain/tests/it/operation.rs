//! What the refusal of an operation that was sent again says of the first.

use crate::support::{SHARE, Service, problem};
use mikoshi_domain::contexts::Contexts;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::operation::Operation;
use native_fixture::server::once;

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
        (DeleteSession, true),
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
        (RenameSession, false),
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
