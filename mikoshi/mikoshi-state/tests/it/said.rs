//! Finding what was said in the chats of every context, below the chats that are found by their names.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::finding::{hear, listed, look_within, shown, with, world, write};
use crate::support::chat::{chat_path, happened, plain, quiet, renames, waiting};
use crate::support::states::run;
use crate::support::{Frame, ROOT, SHARE, TOUR, World, context, gone, refusal, silence};
use mikoshi_domain::chat::{Said, SaidId};
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::events::{Happening, Heard as Told, Put};
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::chat::{Held, TIME, answered, asked, turn};
use mikoshi_state::command::{Change, Command, Refusal, Task};
use mikoshi_state::kit::list::Rest;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Pace, Request, Wait};
use mikoshi_state::state::State;
use native_core::page::Page;

const LACKS: &str =
    "This server can't find a chat by what was said in it. It is older than this client.";
const TOO_LONG: &str =
    "Looking through what was said took too long. A longer word is found sooner.";

/// The world of `finding`, in whose chats this was said. "Radio" tells of a pier in three turns, and "Ghosts of 1906" in one.
fn told() -> World {
    let world = world();
    let turns = |turns: Vec<String>| Held {
        turns,
        ..Held::default()
    };
    with(&world, waiting(), |it| it.held = turns(Vec::new()));
    let quay = answered("The quay has a **pier** [h1].");
    with(&world, quiet(), |it| {
        it.held = turns(vec![
            turn(1, &[asked("Is there a pier?"), answered("No.")]),
            turn(2, &[asked("And now?"), quay]),
            turn(3, &[asked("That pier?"), answered("Yes.")]),
        ]);
    });
    with(&world, plain(), |it| {
        it.held = turns(vec![
            turn(1, &[asked("Who haunts the pier?")]).replace(TIME, "2026-12-01T10:00:00Z"),
        ]);
    });
    world
}

fn turn_of(session: SessionId, seq: u32) -> SaidId {
    SaidId { session, seq }
}

/// The turns that show, each with the words of its passage that are marked.
fn found(state: &State) -> Vec<(SaidId, Vec<String>)> {
    let Some(found) = state.chats_said() else {
        return Vec::new();
    };
    let turns = found.turns().entries().iter().flatten();
    let marked = |it: &Said| {
        let places = found.by().places_in(&it.passage).into_iter();
        places.map(|at| it.passage[at].to_owned()).collect()
    };
    turns.map(|it| (it.id, marked(it))).collect()
}

fn ids(state: &State) -> Vec<SaidId> {
    found(state).into_iter().map(|it| it.0).collect()
}

fn asks(state: &State) -> Vec<Wait> {
    let waits = state.waits_for().into_iter();
    waits
        .filter(|it| matches!(it.request, Request::Said(..)))
        .collect()
}

/// The one read of what was said that is awaited.
fn ask(state: &State) -> Wait {
    let [wait] = asks(state).try_into().unwrap();
    wait
}

/// Gives the names the answer that is awaited, as the service would, or as `answer` is.
fn names_answer(world: &World, state: &mut State, answer: Option<Error>) {
    let mut waits = state.waits_for().into_iter();
    let names = waits.find(|it| matches!(it.request, Request::Conversations(..)));
    let wait = names.unwrap();
    match answer {
        Some(error) => state.answer(&wait, wait.request.failed(error)),
        None => world.give(state, &wait),
    }
}

/// A page of what was said, of these turns, that goes on at `next`.
fn page(turns: &[SaidId], next: &str) -> Answer {
    let turns = turns.iter().map(|it| {
        let json = format!(
            r#"{{"session_id":"{}","seq":{},"said_at":"2026-12-29T10:00:00Z","context_id":"{ROOT}","path":[],"role":"user","passage":"a pier"}}"#,
            it.session, it.seq
        );
        Ok(crate::support::chat::parse(&json))
    });
    let items: Vec<_> = turns.collect();
    Answer::Said(Ok(Page {
        size: items.len(),
        items,
        more: true,
        next: Some(next.to_owned()),
        page: None,
        total: None,
    }))
}

#[test]
fn what_was_said_is_looked_for_once_the_names_have_answered_and_stands_below_them() {
    let world = told();
    let mut state = shown(&world);
    state.told();
    run(&mut state, [write("pier")]);
    assert_eq!(asks(&state), [], "the names come first");
    names_answer(&world, &mut state, None);
    assert_eq!(listed(&state), []);
    assert!(!state.finds_no_chat(), "nobody knows that yet");
    assert_eq!(state.told(), [""; 0]);
    let wait = ask(&state);
    assert_eq!(wait.pace, Pace::Now, "the rest after typing was the names'");
    world.give(&mut state, &wait);
    let marked = |id| (id, vec!["pier".to_owned()]);
    let first = [turn_of(quiet(), 3), turn_of(quiet(), 2)];
    assert_eq!(found(&state), first.map(marked));
    assert_eq!(state.told(), ["It was said in 2 places or more."]);
    assert!(!state.finds_no_chat());
    assert_eq!(state.chats_said_trouble(), None);
    world.run(&mut state, Command::ReadMoreSaid);
    let last = [turn_of(quiet(), 1), turn_of(plain(), 1)];
    assert_eq!(ids(&state), [first, last].concat());
    assert_eq!(state.told(), [""; 0]);
    assert_eq!(state.check(&Command::ReadMoreSaid), Err(Refusal::NotThere));

    look_within(&world, &mut state, context(TOUR));
    assert_eq!(ids(&state), [turn_of(plain(), 1)]);
    world.run(&mut state, write("nowhere"));
    assert!(ids(&state).is_empty() && state.finds_no_chat());
    assert!(state.told().contains(&"No chat was found.".to_owned()));
    world.run(&mut state, write(""));
    assert_eq!(state.chats_said(), None, "a context alone finds chats");
}

/// A stumble of the names says nothing of what was said.
#[test]
fn what_was_said_is_looked_for_though_the_names_failed() {
    let world = told();
    let mut state = shown(&world);
    run(&mut state, [write("quay")]);
    names_answer(&world, &mut state, Some(silence()));
    let wait = ask(&state);
    world.give(&mut state, &wait);
    assert_eq!(ids(&state), [turn_of(quiet(), 2)]);
    assert!(matches!(
        state.conversations().unwrap().rest(),
        Rest::Failed(..)
    ));
}

/// What shows was found by other words until the new ones are answered, and is marked by those.
#[test]
fn an_answer_never_shows_under_other_words_than_it_was_asked_for() {
    let world = told();
    let mut state = shown(&world);
    run(&mut state, [write("pier")]);
    names_answer(&world, &mut state, None);
    let early = ask(&state);
    run(&mut state, [write("haunts")]);
    assert_eq!(asks(&state), [], "the question before is dropped");
    world.give(&mut state, &early);
    assert_eq!(found(&state), []);
    world.settle(&mut state);
    let haunts = [(turn_of(plain(), 1), vec!["haunts".to_owned()])];
    assert_eq!(found(&state), haunts);

    run(&mut state, [write("quay")]);
    assert_eq!(found(&state), haunts, "as the chats of the words before do");
    world.give(&mut state, &early);
    assert_eq!(found(&state), haunts);
    let refused = state.check(&Command::ReadMoreSaid);
    assert_eq!(refused, Err(Refusal::NotThere), "of words that are gone");
    names_answer(&world, &mut state, None);
    assert_eq!(found(&state), [], "the names of the new words show now");
    world.settle(&mut state);
    assert_eq!(ids(&state), [turn_of(quiet(), 2)]);
}

#[test]
fn a_service_that_can_t_look_inside_chats_is_told_of_once_and_the_names_are_found() {
    let world = told();
    let older = |it: bool| world.store.sessions.lock().unwrap().finds_no_words = it;
    older(true);
    let mut state = shown(&world);
    state.told();
    world.run(&mut state, write("ghosts"));
    assert_eq!(listed(&state), [waiting(), plain()]);
    assert_eq!(state.told(), ["2 chats were found.", LACKS]);
    assert_eq!((state.chats_said(), state.chats_trouble()), (None, None));
    run(&mut state, [write("pier")]);
    names_answer(&world, &mut state, None);
    assert_eq!(asks(&state), [], "it isn't asked again");
    assert_eq!(state.told(), ["No chat was found."]);
    run(&mut state, [Command::Open(Location::HOME)]);
    run(&mut state, [Command::Open(Location::Chats)]);
    names_answer(&world, &mut state, None);
    assert_eq!(asks(&state), [], "nor as they come back");
    assert_eq!(state.told(), [""; 0]);
    assert_eq!(state.chats_said_trouble().as_deref(), Some(LACKS));
    assert!(state.finds_no_chat());

    older(false);
    hear(&mut state, Heard::Events(Told::Lost(gone())));
    hear(&mut state, Heard::Events(Told::Connected { missed: true }));
    world.settle(&mut state);
    assert_eq!((ids(&state).len(), state.chats_said_trouble()), (2, None));
}

#[test]
fn a_search_that_took_too_long_is_told_of_and_may_be_tried_again() {
    let world = told();
    let slow = |it: bool| world.store.sessions.lock().unwrap().is_slow = it;
    slow(true);
    let mut state = shown(&world);
    state.told();
    world.run(&mut state, write("ghosts"));
    assert_eq!(state.told(), ["2 chats were found.", TOO_LONG]);
    assert_eq!(state.chats_said_trouble().as_deref(), Some(TOO_LONG));
    // It would take as long again, whatever happens, until the person asks for it.
    let is_left = |state: &mut State, after: &str| {
        assert_eq!(asks(state), [], "{after}");
        world.settle(state);
        assert_eq!(asks(state), [], "{after}");
        assert_eq!(state.told(), [""; 0], "{after}");
        assert_eq!(state.chats_said_trouble().as_deref(), Some(TOO_LONG));
    };
    for missed in [false, true] {
        hear(&mut state, Heard::Events(Told::Reconnecting));
        hear(&mut state, Heard::Events(Told::Connected { missed }));
        is_left(&mut state, "a break");
    }
    run(&mut state, [Command::Open(Location::HOME)]);
    run(&mut state, [Command::Open(Location::Chats)]);
    is_left(&mut state, "they came back");
    look_within(&world, &mut state, context(SHARE));
    state.told();
    let put = Happening::ContextPut {
        context: context(TOUR),
        parent: Some(ROOT),
        how: Put::Renamed,
    };
    hear(&mut state, happened(put));
    is_left(&mut state, "a context changed");
    run(&mut state, [Command::Reload]);
    assert_eq!(asks(&state).len(), 1, "they ask for it");
    world.settle(&mut state);
    world.run(&mut state, Command::LookWithin(None));
    run(&mut state, [write("haunts")]);
    assert_eq!(state.chats_said_trouble(), None, "nobody knows of these");
    world.settle(&mut state);
    assert_eq!(state.chats_said_trouble().as_deref(), Some(TOO_LONG));
    slow(false);
    state.told();
    world.run(&mut state, Command::ReadMoreSaid);
    assert_eq!(ids(&state), [turn_of(plain(), 1)]);
    assert_eq!(state.told(), ["It was said in one place."]);
}

#[test]
fn words_too_short_for_what_was_said_are_looked_for_among_the_names_alone() {
    let world = told();
    let mut state = shown(&world);
    run(&mut state, [write("o")]);
    assert_eq!(state.chats_said_trouble(), None);
    names_answer(&world, &mut state, None);
    assert_eq!(asks(&state), []);
    assert_eq!(listed(&state).len(), 2);
    let why = "What was said is looked for by a word of two characters or more.";
    assert_eq!(state.chats_said_trouble().as_deref(), Some(why));
    world.run(&mut state, write(""));
    assert_eq!(state.chats_said_trouble(), None);
}

#[test]
fn a_turn_that_was_found_opens_its_chat_there() {
    let world = told();
    let mut state = shown(&world);
    world.run(&mut state, write("pier"));
    let open = |seq| Command::OpenSaid(turn_of(quiet(), seq));
    assert_eq!(state.check(&open(9)), Err(Refusal::NotThere));
    assert_eq!(state.turn_sought(), None);
    let mut numbers = Vec::new();
    for seq in [2, 2, 3] {
        world.run(&mut state, open(seq));
        let sought = state.turn_sought().unwrap();
        assert_eq!(sought.id, turn_of(quiet(), seq));
        numbers.push(sought.number);
        assert_eq!(state.location(), Location::read(&chat_path(quiet())));
    }
    assert!(numbers.is_sorted_by(|one, next| one < next), "{numbers:?}");
    // Once it went there, nothing goes there again, as a screen that is made anew would. What is told late is of another.
    let [.., before, last] = numbers[..] else {
        unreachable!()
    };
    run(&mut state, [Command::ShowedTurn(before)]);
    assert_eq!(state.turn_sought().unwrap().number, last);
    run(&mut state, [Command::ShowedTurn(last)]);
    assert_eq!(state.turn_sought(), None);
    world.run(&mut state, Command::Open(Location::Chats));
    world.run(&mut state, open(2));
    world.run(&mut state, Command::Open(Location::Chats));
    assert_eq!(state.turn_sought(), None, "they went elsewhere");
    world.run(
        &mut state,
        Command::Open(Location::read(&chat_path(quiet()))),
    );
    assert_eq!(state.turn_sought(), None);
}

/// A chat that is gone, or has another name, while an answer that doesn't know it is on its way too.
#[test]
fn what_happens_to_a_chat_happens_to_what_was_said_in_it() {
    let world = told();
    let mut state = shown(&world);
    world.run(&mut state, write("pier"));
    let put = |state: &mut State| {
        let (context, session) = (context(2), quiet());
        hear(state, happened(Happening::SessionPut { context, session }));
    };
    let called = |state: &State| {
        let mut turns = state
            .chats_said()
            .unwrap()
            .turns()
            .entries()
            .iter()
            .flatten();
        turns.next().unwrap().name.clone().unwrap()
    };
    with(&world, quiet(), |it| it.name = Some("Waves".to_owned()));
    put(&mut state);
    assert_eq!(asks(&state).len(), 1, "it is read again for that");
    world.settle(&mut state);
    assert_eq!(called(&state), "Waves");
    // The client's own change is there before anything is read again.
    let name = Command::Change(renames(quiet(), "Tides"));
    run(&mut state, [name]);
    let waits = state.waits_for().into_iter();
    let sent = waits
        .clone()
        .find(|it| matches!(it.request, Request::Change(..)));
    world.give(&mut state, &sent.unwrap());
    assert_eq!(called(&state), "Tides");
    world.settle(&mut state);
    hear(
        &mut state,
        happened(Happening::Turn {
            context: context(2),
            session: quiet(),
        }),
    );
    assert_eq!(asks(&state), [], "a turn costs no search");
    world.settle(&mut state);

    run(&mut state, [write("a pier")]);
    names_answer(&world, &mut state, None);
    let wait = ask(&state);
    let old = world.answer(&wait.request).unwrap();
    world
        .store
        .sessions
        .lock()
        .unwrap()
        .all
        .retain(|it| it.id != quiet().to_string());
    let deleted = Happening::SessionDeleted {
        context: context(2),
        session: quiet(),
    };
    hear(&mut state, happened(deleted));
    state.answer(&wait, old);
    assert_eq!(asks(&state).len(), 1, "that answer may be older");
    world.settle(&mut state);
    assert_eq!(ids(&state), [turn_of(plain(), 1)]);

    // One that the person deletes here is gone with the answer to that, before anything is read again.
    let task = Task::DeleteChat(context(TOUR), plain());
    world.run(&mut state, Command::OpenSaid(turn_of(plain(), 1)));
    world.run(&mut state, Command::Begin(task));
    let delete = Change::DeleteSession(context(TOUR), plain());
    run(&mut state, [Command::Change(delete)]);
    let waits = state.waits_for().into_iter();
    let sent = waits
        .clone()
        .find(|it| matches!(it.request, Request::Change(..)));
    world.give(&mut state, &sent.unwrap());
    assert_eq!(ids(&state), []);
}

/// By its own answer, before the event of it comes.
#[test]
fn a_context_that_is_gone_is_let_go_by_what_was_said_too() {
    let world = told();
    let mut state = shown(&world);
    look_within(&world, &mut state, context(TOUR));
    run(&mut state, [write("pier")]);
    names_answer(&world, &mut state, None);
    let wait = ask(&state);
    world.store.contexts.remove(&context(TOUR).to_string());
    state.answer(
        &wait,
        wait.request
            .failed(refusal(404, "the context does not exist")),
    );
    assert_eq!(state.chats_within(), None);
    assert!(state.chats_trouble().unwrap().contains("tour is gone"));
    assert_eq!(asks(&state), []);
    world.settle(&mut state);
    assert_eq!(ids(&state).len(), 2);
}

#[test]
fn a_context_that_is_renamed_is_read_again_where_it_is_of_what_was_said() {
    let world = told();
    let mut state = shown(&world);
    world.run(&mut state, write("quay"));
    let names = |state: &State| {
        let mut turns = state
            .chats_said()
            .unwrap()
            .turns()
            .entries()
            .iter()
            .flatten();
        let path = turns.next().unwrap().path.iter();
        path.map(|it| it.name.clone()).collect::<Vec<_>>()
    };
    let id = context(SHARE);
    world.store.contexts.rename(&id.to_string(), "sea").unwrap();
    let put = |context| Happening::ContextPut {
        context,
        parent: Some(ROOT),
        how: Put::Renamed,
    };
    hear(&mut state, happened(put(context(TOUR))));
    assert_eq!(asks(&state), [], "none of it is there");
    hear(&mut state, happened(put(id)));
    world.settle(&mut state);
    assert_eq!(names(&state), ["root", "sea", "psyops"]);
}

/// Whatever the service sends, a person comes to an end, and no turn is there twice.
#[test]
fn a_service_that_goes_in_circles_or_never_ends_is_read_no_further() {
    let world = told();
    let mut state = shown(&world);
    let ask_for = |state: &mut State, words: &str| {
        run(state, [write(words)]);
        names_answer(&world, state, None);
    };
    let give = |state: &mut State, turns: &[u32], next: &str| {
        let wait = ask(state);
        let turns: Vec<_> = turns.iter().map(|it| turn_of(quiet(), *it)).collect();
        state.answer(&wait, page(&turns, next));
    };
    let more = |state: &mut State| state.run(Command::ReadMoreSaid);
    ask_for(&mut state, "pier");
    give(&mut state, &[3, 3, 2], "a");
    assert_eq!(more(&mut state), Ok(()));
    give(&mut state, &[2, 1], "b");
    assert_eq!(ids(&state).len(), 3);
    assert_eq!(more(&mut state), Ok(()));
    give(&mut state, &[3, 2], "a");
    assert_eq!(ids(&state).len(), 3);
    assert_eq!(more(&mut state), Err(Refusal::NotThere));

    ask_for(&mut state, "piers");
    let mut pages = 0;
    while pages < 12 && (pages == 0 || more(&mut state).is_ok()) {
        let turns: Vec<_> = (pages * 100..(pages + 1) * 100).collect();
        give(&mut state, &turns, &format!("c{pages}"));
        pages += 1;
    }
    assert_eq!((pages, ids(&state).len()), (10, 1_000));
    let is_cut = |state: &State| state.chats_said().unwrap().is_cut();
    assert!(is_cut(&state));
    // As it is read again nobody knows yet.
    run(&mut state, [Command::Reload]);
    assert!(is_cut(&state));
    let wait = ask(&state);
    let failed = wait.request.failed(silence());
    state.answer(&wait, failed);
    assert!(is_cut(&state));

    ask_for(&mut state, "pier");
    world.settle(&mut state);
    assert!(!is_cut(&state), "that has an end");
    world.run(&mut state, Command::ReadMoreSaid);
    assert!(!is_cut(&state));
}

#[test]
fn what_was_said_is_read_again_as_far_as_it_was_and_stays_meanwhile() {
    let world = told();
    let mut state = shown(&world);
    world.run(&mut state, write("pier"));
    world.run(&mut state, Command::ReadMoreSaid);
    state.told();
    world.keeps(plain(), |it| {
        it.turns.push(turn(2, &[asked("The pier again")]));
    });
    run(&mut state, [Command::Reload]);
    assert_eq!(ids(&state).len(), 4);
    world.settle(&mut state);
    assert_eq!(ids(&state).len(), 4, "a page holds two");
    assert!(ids(&state).contains(&turn_of(plain(), 2)));
    let told = state.told();
    assert!(
        !told.iter().any(|it| it.starts_with("It was said")),
        "{told:?}"
    );
    assert_eq!(Error::Lacks(Lack::FindSaid).to_string(), LACKS);
}

/// Nothing says that it is still so, and the names of the words between may show meanwhile.
#[test]
fn words_that_are_typed_again_are_looked_for_again_after_their_names() {
    let world = told();
    let mut state = shown(&world);
    world.run(&mut state, write("haunts"));
    run(&mut state, [write("haunt"), write("haunts")]);
    assert_eq!(asks(&state), [], "the names come first");
    assert_eq!(ids(&state), [turn_of(plain(), 1)], "it stays meanwhile");
    state.told();
    names_answer(&world, &mut state, None);
    assert_eq!(state.told(), [""; 0], "it may have been said");
    let wait = ask(&state);
    world.give(&mut state, &wait);
    assert_eq!(state.told(), ["It was said in one place."]);
}
