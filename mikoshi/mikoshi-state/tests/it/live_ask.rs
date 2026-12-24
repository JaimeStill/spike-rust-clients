//! The agent asks before it acts, on this experiment's own Mikoshi and no other: what the service answers to decisions,
//! on which the client's own rules rest
//! (`mikoshi_state::decisions`, `mikoshi_state::always`).
//!
//! ```sh
//! mise run stack:status
//! cargo nextest run -p mikoshi-state --test it --run-ignored only -E "test(/^live_ask::/)"
//! ```
//!
//! It puts two small questions to the agent, one after the other, in a context it makes, which it removes again.

use std::time::Duration;

use crate::support::live::{Cleanup, app, client, finish, run};
use mikoshi_domain::chat::{Decided, Decision, NewMessage, Sessions};
use mikoshi_domain::contexts::{Contexts, Name, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule, Rules};
use mikoshi_fixture::server::runtime;
use mikoshi_state::app::App;
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Choice, Command};
use mikoshi_state::location::Location;
use mikoshi_state::state::State;
use native_core::error::Error as ServiceError;
use native_core::request::Access;
use native_fixture::server::once;

/// The longest that a small answer may take.
const ANSWER: Duration = Duration::from_secs(120);

fn standing(state: &State) -> Standing {
    let chat = state.shown_chat();
    chat.map_or(Standing::Quiet, |chat| state.standing(chat.id()))
}

/// Waits for the end of the answer that is under way.
fn ends(app: &mut App) -> Standing {
    let is_over = |state: &State| {
        state.shown_chat().is_some()
            && !matches!(standing(state), Standing::Sending | Standing::Answering)
    };
    app.wait_until(ANSWER, is_over);
    finish(app);
    standing(app.state())
}

#[test]
#[ignore = "it needs this experiment's own Mikoshi running, and asks its agent"]
fn what_the_service_answers_to_decisions() {
    let contexts = Contexts::new(client(Access::ReadWrite));
    let rules = Rules::new(client(Access::ReadWrite));
    let sessions = Sessions::new(client(Access::ReadWrite));
    let new = NewContext {
        parent: ContextId::ROOT,
        name: Name::new(format!("mikoshi-state-ask-{}", std::process::id())).unwrap(),
        filter: None,
    };
    let on = runtime().block_on(contexts.create(&new, &once()));
    let on = on.unwrap().id();
    let _cleanup = Cleanup(on);
    let ask = NewRule {
        tool: "list".to_owned(),
        only: None,
        effect: Effect::Ask,
    };
    runtime().block_on(rules.add(on, &ask, &once())).unwrap();

    let mut app = app(Access::ReadWrite);
    run(&mut app, Command::Open(Location::Sessions(on)));
    let question =
        "Call the list tool once, with no arguments, and then say in one word whether it is empty.";
    let first = NewMessage::new(question).unwrap();
    assert_eq!(app.run(Command::Say(Address::New(on), first)), Ok(()));
    assert_eq!(ends(&mut app), Standing::Waits);
    let chat = app.state().shown_chat().unwrap();
    let session = chat.id();
    let asks: Vec<_> = chat.asks(None).into_iter().cloned().collect();
    let [asked] = &asks[..] else {
        panic!("{asks:?}");
    };
    let own = |approves| Decided {
        ask: asked.id,
        call: asked.call.id.clone(),
        decision: match approves {
            true => Decision::Approve { always: false },
            false => Decision::Deny {
                note: String::new(),
            },
        },
    };
    let refused = |decided: &[Decided]| {
        let write = once();
        let answer = sessions.decide(on, session, decided, &write);
        match runtime().block_on(answer) {
            Err(Error::Service(ServiceError::Refused(problem))) => {
                (problem.status, problem.detail.unwrap_or_default())
            }
            other => panic!("{decided:?}: {other:?}"),
        }
    };
    let other = Decided {
        ask: asked.id,
        call: serde_json::from_str("\"gone\"").unwrap(),
        decision: Decision::Approve { always: false },
    };
    for (decided, says) in [
        (vec![], "undecided"),
        (vec![own(true), other.clone()], "is not pending"),
        (vec![other], "is not pending"),
        (vec![own(true), own(false)], "decided twice"),
    ] {
        let (status, detail) = refused(&decided);
        assert!(status == 400 && detail.contains(says), "{status}: {detail}");
    }

    // The client says what the approval adds, and that it won't decide.
    for choice in [Choice::Approve, Choice::Always(true)] {
        run(&mut app, Command::Choose(session, asked.clone(), choice));
    }
    let adds = app.state().allows(asked.id).unwrap().to_string();
    assert!(adds.starts_with("Adds the rule \u{201c}allow list\u{201d} to mikoshi-state-ask-"));
    let nothing = "It changes nothing while \u{201c}ask list\u{201d} is there.";
    assert!(adds.ends_with(nothing), "{adds}");
    let decided = app.state().shown_chat().unwrap().decisions().unwrap();
    assert_eq!(app.run(Command::Decide(session, decided.clone())), Ok(()));
    app.wait_until(ANSWER, |state| standing(state) != Standing::Sending);
    // While it answers.
    if standing(app.state()) == Standing::Answering {
        assert_eq!(refused(&decided).0, 409);
    }
    assert_eq!(ends(&mut app), Standing::Quiet);
    let once_over = (
        409,
        "the session holds no call awaiting a decision".to_owned(),
    );
    assert_eq!(refused(&decided), once_over);
    let held = runtime().block_on(rules.of(on)).unwrap().own;
    let added = held
        .iter()
        .flatten()
        .map(|it| (&*it.tool, it.argument.is_some(), &it.effect));
    assert_eq!(
        added.collect::<Vec<_>>(),
        [
            ("list", false, &Effect::Ask),
            ("list", false, &Effect::Allow)
        ]
    );

    let again = NewMessage::new("Call the list tool once more, and say the same word.").unwrap();
    let say = Command::Say(Address::Session(on, session), again);
    assert_eq!(app.run(say), Ok(()));
    assert_eq!(
        ends(&mut app),
        Standing::Waits,
        "as the client said, it asks again"
    );
}
