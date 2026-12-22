//! Back and Forward: a place comes back as it was left, at once, and is read again.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::num::NonZeroU64;

use mikoshi_state::command::Command;
use mikoshi_state::location::Location;
use mikoshi_state::request::Request;
use mikoshi_state::state::State;
use mikoshi_state::view::View;

use crate::support::chat::{chat_path, plain, quiet, said, waiting};
use crate::support::states::{at, of_item};
use crate::support::{PLAIN, PSYOPS, ROOT, World};

fn go(world: &World, state: &mut State, path: &str) {
    world.run(state, Command::Open(Location::read(path)));
}

/// The number of the page that shows, how many items are on it, and whether it is read.
fn page(state: &State) -> (u64, usize, bool) {
    let View::Context(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    let covered = view.covered().shown().unwrap();
    let (number, items) = (covered.number().get(), covered.page.items.len());
    (number, items, view.covered().is_reading())
}

#[test]
fn a_list_comes_back_at_its_page_at_once_and_is_read_again() {
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{ROOT}"));
    let second = Command::ShowPage(NonZeroU64::new(2).unwrap());
    world.run(&mut state, second);
    assert_eq!(page(&state), (2, 1, false));
    let step = state.step();
    go(&world, &mut state, &of_item(PLAIN));
    assert_ne!(state.step(), step);
    assert_eq!(state.run(Command::Back), Ok(()));
    assert_eq!((page(&state), state.step()), ((2, 1, true), step));
    world.settle(&mut state);
    assert_eq!(page(&state), (2, 1, false));
    // Opened as a new step, it starts at its first page.
    go(&world, &mut state, &at(PSYOPS));
    go(&world, &mut state, &format!("/contexts/{ROOT}"));
    assert_eq!(page(&state).0, 1);
    assert!(state.step() > step);
}

#[test]
fn a_session_comes_back_at_once_and_is_read_again_only_then() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let before = said(&state, quiet(), None);
    assert!(!before.is_empty());
    go(&world, &mut state, &of_item(PLAIN));
    // While another place shows, nothing asks for it, after an outage either.
    assert!(state.chat(quiet()).is_some());
    let asks = |state: &State| {
        let mut waits = state.waits_for().into_iter();
        waits.any(|wait| matches!(wait.request, Request::Session(_, it) if it == quiet()))
    };
    assert_eq!(state.run(Command::Reload), Ok(()));
    assert!(!asks(&state));
    world.settle(&mut state);
    assert_eq!(state.run(Command::Back), Ok(()));
    assert_eq!(said(&state, quiet(), None), before);
    assert!(asks(&state));
}

#[test]
fn a_session_is_kept_for_five_steps_and_no_longer() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let step = state.step();
    for place in 1..=6 {
        assert!(state.chat(quiet()).is_some(), "{place}");
        assert!(state.steps().any(|it| it == step), "{place}");
        go(&world, &mut state, &format!("/nowhere/{place}"));
    }
    assert!(state.chat(quiet()).is_none());
    assert!(!state.steps().any(|it| it == step));
    // It is still a place to go back to, read anew.
    for _ in 0..6 {
        world.run(&mut state, Command::Back);
    }
    assert_eq!(state.step(), step);
    assert!(!said(&state, quiet(), None).is_empty());
}

#[test]
fn a_way_that_was_left_for_another_keeps_nothing() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    go(&world, &mut state, &chat_path(plain()));
    world.run(&mut state, Command::Back);
    assert!(state.chat(plain()).is_some(), "it is ahead");
    go(&world, &mut state, &chat_path(waiting()));
    assert!(state.chat(plain()).is_none(), "nothing leads there now");
}

#[test]
fn a_typed_page_number_shows_the_nearest_page_there_is() {
    use mikoshi_state::command::Field;
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{ROOT}"));
    let typed = |state: &State| match state.view() {
        View::Context(view) => view.number(),
        _ => String::new(),
    };
    for (text, shown) in [
        ("9", 2),
        ("0", 1),
        (" 2 ", 2),
        ("two", 2),
        ("", 2),
        ("-1", 2),
    ] {
        world.run(&mut state, Command::Write(Field::Page, text.to_owned()));
        assert_eq!(typed(&state), text);
        world.run(&mut state, Command::ShowTypedPage);
        assert_eq!(page(&state).0, shown, "{text:?}");
        assert_eq!(typed(&state), shown.to_string(), "{text:?}");
    }
    // Where there is one page, there is nothing to type.
    let mut state = world.open(&at(PSYOPS));
    assert!(state.run(Command::ShowTypedPage).is_err());
}
