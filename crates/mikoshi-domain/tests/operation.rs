//! Which commands a runner may send again.

use mikoshi_domain::operation::Operation;

#[test]
fn only_a_create_and_a_retry_are_not_sent_again() {
    use Operation::*;
    for operation in [
        RenameContext,
        MoveContext,
        DeleteContext,
        PlaceItem,
        WithdrawItem,
        DeleteItem,
    ] {
        assert!(operation.is_repeatable(), "{operation:?}");
    }
    for operation in [CreateContext, RetryIngest] {
        assert!(!operation.is_repeatable(), "{operation:?}");
    }
}
