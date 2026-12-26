//! What a person is told of a write that failed: that nothing came of it only where that is known.

use mikoshi_domain::contexts::Move;
use mikoshi_domain::error::Error;
use mikoshi_state::command::{Change, Command};
use mikoshi_state::request::{Answer, Request, Trouble, Wait};
use mikoshi_state::state::State;
use native_core::error::{Distrust, Error as ServiceError, Unlogged};

use crate::support::{Frame, PSYOPS, World, ZULU, context, gave_up, name, refusal, silence};

/// Words that say that a write had no effect.
const PROMISES: [&str; 5] = ["Nothing", "wasn't", "weren't", "Not ", "didn't"];

/// After these a write may have been done.
fn unclear() -> Vec<Error> {
    let service = Error::Service;
    vec![
        silence(),
        gave_up(),
        refusal(500, "broke"),
        service(ServiceError::Network("reset".to_owned())),
        service(ServiceError::Ended),
        service(ServiceError::Decode {
            status: 200,
            detail: "EOF".to_owned(),
        }),
        service(ServiceError::TooLarge { limit: 9 }),
    ]
}

/// These say that it wasn't.
fn clear() -> Vec<Error> {
    vec![
        refusal(400, "bad"),
        refusal(404, "gone"),
        refusal(409, "taken"),
        refusal(503, "busy"),
        // No request goes to a service whose certificate was refused.
        Error::Service(ServiceError::Untrusted {
            why: Distrust::Expired,
            detail: Unlogged("expired".to_owned()),
        }),
    ]
}

fn promises(text: &str) -> bool {
    PROMISES.iter().any(|it| text.contains(it))
}

/// Of a change, a message, and decisions.
fn all_words(trouble: &Trouble) -> [String; 3] {
    [
        trouble.to_string(),
        trouble.of_message(),
        trouble.of_decisions(),
    ]
}

#[test]
fn a_write_that_may_have_been_done_is_never_said_not_to_be() {
    for error in unclear() {
        for trouble in [
            Trouble::Failed(error.clone()),
            Trouble::Unsure(error.clone()),
            Trouble::NotLooked(error.clone()),
            Trouble::Died,
        ] {
            for text in all_words(&trouble) {
                assert!(text.contains("may have"), "{trouble:?}: {text}");
                assert!(!promises(&text), "{trouble:?}: {text}");
            }
        }
        // Its error is the second try's, so why the first is in doubt isn't known here.
        let unsure = Trouble::Unsure(error.clone()).to_string();
        assert!(!unsure.contains("No answer came"), "{unsure}");
        let unknown = Trouble::CannotTell(error.clone()).to_string();
        assert!(unknown.contains("can't be found out"), "{unknown}");
        assert!(!promises(&unknown), "{unknown}");
        // The message is known not to have gone. The session it was for isn't.
        let unmade = Trouble::NotMade(error).of_message();
        assert!(
            unmade.starts_with("Your message wasn't sent")
                && unmade.contains("an empty session may have been made"),
            "{unmade}"
        );
    }
}

#[test]
fn a_write_that_was_refused_is_told_by_the_refusal_alone() {
    for error in clear() {
        let trouble = Trouble::Failed(error.clone());
        for text in all_words(&trouble) {
            assert_eq!(text, error.to_string());
        }
    }
}

fn is_change(wait: &Wait) -> bool {
    matches!(wait.request, Request::Change(..))
}

fn told_after(state: &mut State, change: &Change, trouble: Trouble) -> String {
    assert_eq!(state.run(Command::Change(change.clone())), Ok(()));
    let Some(wait) = state.waits_for().into_iter().find(is_change) else {
        panic!("{change:?} isn't sent");
    };
    state.answer(&wait, Answer::Change(Err(trouble)));
    let told = state.told();
    told.join(" ")
}

/// What has to be read first may fail on the second try, which says nothing of the first.
#[test]
fn a_second_try_that_was_not_sent_says_nothing_of_the_first_whose_answer_was_lost() {
    let to = Move {
        parent: context(ZULU),
        name: None,
    };
    for change in [
        Change::RenameContext(context(PSYOPS), name("ops")),
        Change::MoveContext(context(PSYOPS), to),
    ] {
        let world = World::new();
        let mut state = world.open("/");
        let first = told_after(&mut state, &change, Trouble::NotSent(silence()));
        assert!(first.contains("Nothing was changed."), "{first}");
        let lost = told_after(&mut state, &change, Trouble::Failed(silence()));
        assert!(lost.contains("may have been done"), "{lost}");
        let second = told_after(&mut state, &change, Trouble::NotSent(silence()));
        assert!(second.contains("may have been done"), "{second}");
        assert!(!promises(&second), "{second}");
    }
}
