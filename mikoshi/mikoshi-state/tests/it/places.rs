//! Back and Forward: a place comes back as it was left, at once, and is read again.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_state::command::{Change, Command, Field};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request, Wait};
use mikoshi_state::state::State;
use mikoshi_state::view::View;

use crate::support::chat::{chat_path, plain, quiet, said, waiting};
use crate::support::states::{at, of_item};
use crate::support::{ANALYSIS, FAILED, PLAIN, PSYOPS, ROOT, World, context, item};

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

/// Another window deletes an item.
fn deletes(world: &World, number: u32) {
    let delete = Request::Change(Change::DeleteItem(item(number)), None);
    let deleted = world.answer(&delete);
    assert!(
        matches!(deleted, Some(Answer::Change(Ok(_)))),
        "{deleted:?}"
    );
}

/// The last of three pages, with an item on each.
fn on_the_last_page(world: &World) -> State {
    let mut state = world.open(&format!("/contexts/{ROOT}"));
    world.run(&mut state, Command::ShowPageSize(NonZeroU16::MIN));
    world.run(&mut state, Command::ShowPage(NonZeroU64::new(3).unwrap()));
    assert_eq!(page(&state), (3, 1, false));
    state
}

#[test]
fn a_page_that_is_beyond_the_end_gives_the_last_there_is() {
    let ways: [&[Command]; 4] = [
        &[Command::Reload],
        &[
            Command::Open(Location::read(&of_item(PLAIN))),
            Command::Back,
        ],
        &[Command::ShowPage(NonZeroU64::new(2).unwrap())],
        &[
            Command::Write(Field::Page, "2".to_owned()),
            Command::ShowTypedPage,
        ],
    ];
    for way in ways {
        let world = World::new();
        let mut state = on_the_last_page(&world);
        deletes(&world, FAILED);
        deletes(&world, ANALYSIS);
        for command in way {
            assert_eq!(state.run(command.clone()), Ok(()));
        }
        world.settle(&mut state);
        assert_eq!(page(&state), (1, 1, false), "{way:?}");
        let View::Context(view) = state.view() else {
            panic!("{way:?}");
        };
        let covered = view.covered().shown().unwrap();
        assert_eq!(covered.range(), Some((1, 1, 1)));
    }
}

/// It is asked for once. Where the list has shrunk again by then, that shows, with a way out.
#[test]
fn a_list_that_keeps_shrinking_is_not_chased_and_leaves_a_way_back() {
    let world = World::new();
    let place = [&*context(PSYOPS).to_string()];
    world.store.add("more", "text/plain", b"more", &place);
    let mut state = on_the_last_page(&world);
    world.run(&mut state, Command::ShowPage(NonZeroU64::new(4).unwrap()));
    deletes(&world, FAILED);
    assert_eq!(state.run(Command::Reload), Ok(()));
    let is_list = |wait: &Wait| matches!(wait.request, Request::Covered(..));
    let next = |state: &State| state.waits_for().into_iter().find(is_list);
    let first = next(&state).unwrap();
    world.give(&mut state, &first);
    assert_eq!(page(&state), (4, 1, true), "what there was shows meanwhile");
    let second = next(&state).unwrap();
    deletes(&world, ANALYSIS);
    deletes(&world, PLAIN);
    world.give(&mut state, &second);
    assert_eq!(next(&state), None);
    assert_eq!(page(&state), (3, 0, false));
    let View::Context(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(view.covered().shown().unwrap().range(), None);
    let offer = |control| match state.control(&Focus::View(control)).unwrap().kind {
        Kind::Button(offer) | Kind::Field { submit: offer } => offer,
        other => panic!("{other:?}"),
    };
    let previous = offer(InView::PreviousPage).unwrap();
    assert_eq!(previous, Command::ShowPage(NonZeroU64::MIN));
    assert!(offer(InView::PageNumber).is_ok());
    assert!(offer(InView::NextPage).is_err());
    world.run(&mut state, previous);
    assert_eq!(page(&state), (1, 1, false));
}

/// Once is for each time that a page is asked for: by a person, or by coming back.
#[test]
fn a_page_asked_for_while_the_last_is_on_its_way_may_be_beyond_the_end_too() {
    let ways: [&[Command]; 2] = [
        &[Command::Open(Location::Signals), Command::Back],
        &[Command::ShowPage(NonZeroU64::new(2).unwrap())],
    ];
    for way in ways {
        let world = World::new();
        let mut state = on_the_last_page(&world);
        deletes(&world, FAILED);
        assert_eq!(state.run(Command::Reload), Ok(()));
        let mut waits = state.waits_for().into_iter();
        let first = waits.find(|wait| matches!(wait.request, Request::Covered(..)));
        world.give(&mut state, &first.unwrap());
        deletes(&world, ANALYSIS);
        for command in way {
            let ran = state.run(command.clone());
            assert!(ran.is_ok(), "{command:?}: {ran:?}");
        }
        world.settle(&mut state);
        assert_eq!(page(&state), (1, 1, false), "{way:?}");
    }
}
