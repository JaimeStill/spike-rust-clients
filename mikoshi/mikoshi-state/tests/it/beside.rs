//! A chat that is open beside an item: each is read, kept up to date and answered by itself.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::id::SessionId;
use mikoshi_state::command::{Choice, Command, Field, NoticeKey};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Source};
use mikoshi_state::state::State;

use crate::support::chat::{
    ask_of, calls, chat_path, ended, hear, here, posts, quiet, said, say, text, took, waiting,
};
use crate::support::states::{at, of_item, run};
use crate::support::{ANALYSIS, PLAIN, PSYOPS, SHARE, World, context};

fn chat(session: SessionId) -> Location {
    Location::read(&chat_path(session))
}

fn open(number: u32) -> Command {
    Command::Open(Location::read(&of_item(number)))
}

fn write(text: &str) -> Command {
    Command::Write(Field::Message, text.to_owned())
}

/// An item, with this chat beside it.
fn both(world: &World, session: SessionId) -> State {
    let mut state = world.open(&of_item(PLAIN));
    run(&mut state, [Command::SetBeside(true)]);
    world.run(&mut state, Command::Open(chat(session)));
    state
}

/// What is open: the view's address, and the chat's beside it.
fn places(state: &State) -> (String, Option<Location>) {
    (state.location().to_string(), state.beside())
}

/// What a person chose for a call, and what they are writing, belong to the chat, whatever the view goes to.
#[test]
fn a_decision_waits_in_a_chat_while_the_item_beside_it_changes() {
    let world = World::new();
    let mut state = both(&world, waiting());
    assert_eq!(places(&state), (of_item(PLAIN), Some(chat(waiting()))));
    let [main, side] = calls();
    let choose = |call, choice| Command::Choose(waiting(), ask_of(call), choice);
    run(&mut state, [choose(main, Choice::Approve), write("half")]);
    world.run(&mut state, open(ANALYSIS));
    assert_eq!(places(&state), (of_item(ANALYSIS), Some(chat(waiting()))));
    assert_eq!(state.draft(), "half");
    world.run(&mut state, Command::Open(Location::read(&at(SHARE))));
    assert_eq!(state.selected(), context(SHARE));
    run(&mut state, [choose(side, Choice::Deny)]);
    let decided = state.shown_chat().unwrap().decisions().unwrap();
    world.run(&mut state, Command::Decide(waiting(), decided.clone()));
    let sent = posts(&state).remove(0);
    // The chat's own context, and not the one that is selected.
    let expected = Source::Decisions(context(PSYOPS), waiting(), decided);
    assert_eq!(sent.source, expected);
    assert_eq!(state.draft(), "half");
}

#[test]
fn an_answer_streams_beside_an_item_that_changes_and_leaves_no_notice() {
    let world = World::new();
    let mut state = both(&world, quiet());
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    hear(
        &mut state,
        &post,
        [Heard::Started, took(61, "go"), text(None, "one ")],
    );
    world.run(&mut state, open(ANALYSIS));
    hear(&mut state, &post, [text(None, "two"), ended(Ending::Done)]);
    world.settle(&mut state);
    assert!(said(&state, quiet(), None).contains("one two"));
    assert!(state.notices().is_empty());
    assert_eq!(places(&state), (of_item(ANALYSIS), Some(chat(quiet()))));
}

/// Each step of the history is all that was open, so Back undoes the last thing that was opened and nothing besides.
#[test]
fn back_undoes_what_was_opened_last_and_leaves_the_other() {
    let world = World::new();
    let mut state = both(&world, waiting());
    world.run(&mut state, open(ANALYSIS));
    let mut seen = vec![places(&state)];
    for command in [
        Command::Back,
        Command::Back,
        Command::Forward,
        Command::Forward,
    ] {
        world.run(&mut state, command);
        seen.push(places(&state));
    }
    let with = Some(chat(waiting()));
    let expected = [
        (of_item(ANALYSIS), with.clone()),
        (of_item(PLAIN), with.clone()),
        (of_item(PLAIN), None),
        (of_item(PLAIN), with.clone()),
        (of_item(ANALYSIS), with),
    ];
    assert_eq!(seen, expected);
}

/// The layout changes where a chat stands, and never whether it is open or what is written in it.
#[test]
fn a_chat_keeps_its_words_and_its_choices_as_the_layout_changes() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let choice = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Approve);
    run(&mut state, [choice, write("half")]);
    let kept = |state: &State| {
        let chat = state.shown_chat().unwrap();
        (chat.id(), chat.decisions(), state.draft().to_owned())
    };
    let before = kept(&state);
    world.run(&mut state, Command::SetBeside(true));
    assert_eq!(places(&state), (at(PSYOPS), Some(chat(waiting()))));
    assert_eq!(kept(&state), before);
    world.run(&mut state, open(PLAIN));
    // With no room for both the item stays, as the one that was opened last, and the chat is a step away.
    world.run(&mut state, Command::SetBeside(false));
    assert_eq!(places(&state), (of_item(PLAIN), None));
    world.run(&mut state, Command::SetBeside(true));
    assert_eq!(places(&state), (of_item(PLAIN), Some(chat(waiting()))));
    assert_eq!(kept(&state), before);
}

/// Nobody sees a chat that has no room, so what goes wrong in it is told elsewhere.
#[test]
fn a_chat_that_has_no_room_leaves_a_notice_of_what_goes_wrong() {
    let world = World::new();
    for has_room in [true, false] {
        let mut state = both(&world, quiet());
        run(&mut state, [say(here(quiet()), "go")]);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [Heard::Started, took(61, "go")]);
        run(&mut state, [Command::SetBeside(has_room)]);
        hear(&mut state, &post, [ended(Ending::Cut(None))]);
        let told = state.notices().get(&NoticeKey::Broke(quiet())).is_some();
        assert_eq!(told, !has_room);
    }
}
