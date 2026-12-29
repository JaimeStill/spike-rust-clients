//! The agent asks before it acts, on this experiment's own Mikoshi and no other: what the service answers to decisions,
//! on which the client's own rules rest
//! (`mikoshi_state::decisions`, `mikoshi_state::always`).
//!
//! ```sh
//! mise run live --agent
//! ```
//!
//! It puts three small questions to the agent, one after the other, in the contexts it makes, which it removes again. The
//! third's answer is saved over a connection that breaks.

use std::time::Duration;

use crate::support::live::{
    Cleanup, ItemCleanup, app, app_on, breaking, client, finish, new_context, run,
};
use mikoshi_domain::chat::{Decided, Decision, NewMessage, Sessions};
use mikoshi_domain::contexts::{Contexts, Name, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule, Rules};
use mikoshi_fixture::server::{SOON, runtime};
use mikoshi_state::app::App;
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Change, Choice, Command, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog};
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
#[ignore = "mise run live runs it, on this experiment's own Mikoshi, with --agent, whose agent it asks"]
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
    let always = Command::Choose(session, asked.clone(), Choice::Always(true));
    run(&mut app, always);
    let chat = app.state().shown_chat().unwrap();
    let call = chat.number(chat.waits_with(asked.id).unwrap()).unwrap();
    let adds = app.state().allows(call).unwrap().to_string();
    assert!(adds.starts_with("Adds a rule to mikoshi-state-ask-"));
    let nothing = "It changes nothing while \u{201c}ask list\u{201d} is there.";
    assert!(adds.ends_with(nothing), "{adds}");
    let approve = app.state().decides(session, asked, true).unwrap();
    let Command::Decide(.., decided) = &approve else {
        panic!("{approve:?}");
    };
    let decided = decided.clone();
    assert_eq!(app.run(approve), Ok(()));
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

/// A question's answer, saved by the dialog's own controls over a connection that loses the first save's answer: the client
/// finds out that it was done, and by which item, and nothing is saved twice. The session is saved and unsaved before.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi, with --agent, whose agent it asks"]
fn an_answer_whose_save_is_not_heard_of_is_found_and_saved_once() {
    let made = format!("mikoshi-state-kept-{}", std::process::id());
    let on = new_context(&made);
    println!("context {on}");
    let _cleanup = Cleanup(on);
    let sessions = Sessions::new(client(Access::ReadWrite));
    let session = runtime().block_on(sessions.create(on, &once())).unwrap().id;
    println!("session {session}");
    let way = breaking(format!(
        "POST /api/contexts/{on}/sessions/{session}/analyses"
    ));
    let mut app = app_on(way.client());
    let at = Location::Session {
        context: on,
        session,
        agent: None,
    };
    run(&mut app, Command::Open(at));
    let ask = NewMessage::new("Reply with the one word yes.").unwrap();
    run(&mut app, Command::Say(Address::Session(on, session), ask));
    let has_answer = |state: &State| !state.answers().is_empty();
    app.wait_until(ANSWER, has_answer);
    assert!(has_answer(app.state()), "no answer came");
    finish(&mut app);

    let is_saved = || {
        let read = runtime().block_on(sessions.find(on, session)).unwrap();
        read.session.is_saved
    };
    for wanted in [true, false] {
        let save = Change::SaveSession(on, session, wanted);
        run(&mut app, Command::Change(save));
        finish(&mut app);
        assert_eq!(is_saved(), wanted);
    }

    run(&mut app, Command::Begin(Task::Answers));
    let named = Command::Write(Field::AnswerName(1), format!("{made}.md"));
    run(&mut app, named);
    let save = Focus::Dialog(InDialog::Answer(1));
    assert_eq!(app.click(&save), Some(Ok(())));
    let is_found = |state: &State| state.saved_answer(1).is_some();
    // The event that tells of the new item has it looked for.
    app.wait_until(SOON, is_found);
    finish(&mut app);
    let kept = runtime()
        .block_on(sessions.saved_as(on, session, 1))
        .unwrap();
    let _items: Vec<ItemCleanup> = kept.iter().map(|it| ItemCleanup(it.id)).collect();
    println!("items {kept:?}");
    assert!(is_found(app.state()));
    let names: Vec<&str> = kept.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, [format!("{made}.md")]);
    assert_eq!(app.click(&save), Some(Err(Refusal::IsSaved)));
    let writes = way.arrived().into_iter();
    let writes = writes.filter(|it| it.line.ends_with("/analyses"));
    assert_eq!(writes.count(), 1, "sent once");
}
