//! What holds, which a screen tells a person as long as it does: a service out of reach, and a client that only
//! reads, whose writes are refused before anything is filled in.

#[cfg(test)]
mod support;

use mikoshi_domain::events::Heard as Told;
use mikoshi_state::command::{Command, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InPane};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard};
use mikoshi_state::state::{Start, State};
use support::chat::{here, quiet, say, the_events};
use support::{World, silence};

fn read_only(world: &World) -> State {
    world.open_as(Start {
        location: Location::HOME,
        is_read_only: true,
        ..Start::default()
    })
}

#[test]
fn a_client_that_only_reads_refuses_each_write_and_its_controls_say_why() {
    let world = World::new();
    let mut state = read_only(&world);
    assert!(state.is_read_only());
    let writes = [
        Command::Begin(Task::CreateContext),
        Command::Begin(Task::RenameContext),
        Command::Begin(Task::DeleteContext),
        Command::Begin(Task::MoveContext),
        Command::Write(Field::Message, "hello".to_owned()),
        say(here(quiet()), "hello"),
        Command::Undo,
    ];
    for command in writes {
        assert!(command.writes(), "{command:?}");
        assert_eq!(state.check(&command), Err(Refusal::ReadOnly), "{command:?}");
        assert_eq!(
            state.run(command.clone()),
            Err(Refusal::ReadOnly),
            "{command:?}"
        );
    }
    // The control says why before it is used.
    let begin = state.control(&Focus::Pane(InPane::Begin(Task::CreateContext)));
    let offered = begin.map(|it| it.role.click().cloned());
    assert_eq!(offered, Some(Some(Err(Refusal::ReadOnly))));
    // What only reads still goes.
    for command in [
        Command::Reload,
        Command::ShowSettings,
        Command::Begin(Task::EditRules),
    ] {
        assert!(!command.writes(), "{command:?}");
        assert_eq!(state.check(&command), Ok(()), "{command:?}");
    }
}

#[test]
fn a_client_that_may_write_offers_the_same_writes() {
    let world = World::new();
    let state = world.open("/");
    assert!(!state.is_read_only());
    assert_eq!(state.check(&Command::Begin(Task::CreateContext)), Ok(()));
}

#[test]
fn a_service_out_of_reach_holds_until_it_answers_again() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.unreachable(), None);

    // A read that no answer came for.
    assert_eq!(state.run(Command::Reload), Ok(()));
    state.settle_with(|request| match request {
        mikoshi_state::request::Request::Path(_) => Some(Answer::Path(Err(silence()))),
        other => world.answer(other),
    });
    assert_eq!(state.unreachable(), Some(&silence()));

    // The service answers again.
    assert_eq!(state.run(Command::Reload), Ok(()));
    world.settle(&mut state);
    assert_eq!(state.unreachable(), None);

    // Listening loses it, and finds it again by itself.
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Lost(silence())));
    assert_eq!(state.unreachable(), Some(&silence()));
    state.hear(&events, Heard::Events(Told::Connected { missed: false }));
    assert_eq!(state.unreachable(), None);
}
