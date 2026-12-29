//! Finding a chat among those of every context, by its name and its contexts' and in a context that a person chose.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::chat::{chat_path, happened, plain, quiet, the_events, waiting};
use crate::support::states::run;
use crate::support::{Frame, PSYOPS, ROOT, SHARE, TOUR, World, context, gone, name, silence};
use mikoshi_domain::events::{Happening, Heard as Told, Put};
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::sessions::Kept;
use mikoshi_state::command::{Change, Command, Field, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::kit::list::Rest;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Pace, Request, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::tree::{RowKey, TreeId};

const SHOW: Command = Command::Open(Location::Chats);
const LACKS: &str = "This server can't find a chat by its name or its context. It is older than this client. All chats show.";

/// A world of three chats, a page of which has two: "Old ghosts" and "Radio" are in share/psyops, and then "Ghosts of 1906" in
/// tour.
pub fn world() -> World {
    let world = World::new();
    for (session, called, at) in [
        (waiting(), "Old ghosts", "2026-12-28T12:00:00Z"),
        (quiet(), "Radio", "2026-12-28T11:00:00Z"),
        (plain(), "Ghosts of 1906", "2026-12-28T10:00:00Z"),
    ] {
        with(&world, session, |it| {
            it.name = Some(called.to_owned());
            it.active = at.to_owned();
        });
    }
    with(&world, plain(), |it| it.context = context(TOUR).to_string());
    world
}

pub fn with(world: &World, session: SessionId, change: impl FnOnce(&mut Kept)) {
    let mut sessions = world.store.sessions.lock().unwrap();
    let id = session.to_string();
    change(sessions.all.iter_mut().find(|it| it.id == id).unwrap());
}

/// The list as it shows first.
pub fn shown(world: &World) -> State {
    let mut state = world.open("/");
    world.run(&mut state, SHOW);
    assert_eq!(listed(&state), [waiting(), quiet()]);
    state
}

pub fn listed(state: &State) -> Vec<SessionId> {
    let entries = state.conversations().unwrap().entries().iter();
    entries.flatten().map(|it| it.session.id).collect()
}

fn reads(state: &State) -> Vec<Wait> {
    let waits = state.waits_for().into_iter();
    let own = waits.filter(|it| matches!(it.request, Request::Conversations(..)));
    own.collect()
}

fn read(state: &State) -> Wait {
    let [wait] = reads(state).try_into().unwrap();
    wait
}

pub fn write(text: &str) -> Command {
    Command::Write(Field::Chats, text.to_owned())
}

pub fn hear(state: &mut State, heard: Heard) {
    let events = the_events(state);
    state.hear(&events, heard);
}

pub fn look_within(world: &World, state: &mut State, context: ContextId) {
    world.run(state, Command::Begin(Task::LookWithin));
    world.run(state, Command::LookWithin(Some(context)));
}

fn within(state: &State) -> Option<String> {
    state.chats_within().map(ToString::to_string)
}

#[test]
fn a_chat_is_found_by_its_name_and_its_contexts_though_its_page_was_never_read() {
    let world = world();
    let mut state = shown(&world);
    for (typed, found) in [
        ("1906", &[plain()][..]),
        (" gHoSt \t OF ", &[plain()]),
        ("ghosts", &[waiting(), plain()]),
        ("tour", &[plain()]),
        ("share radio", &[quiet()]),
        ("adi", &[quiet()]),
        ("root", &[]),
        ("ghosts nowhere", &[]),
    ] {
        world.run(&mut state, write(typed));
        assert_eq!(listed(&state), found, "{typed:?}");
        assert_eq!(state.finds_no_chat(), found.is_empty(), "{typed:?}");
        assert_eq!(state.chats_typed(), typed);
    }
    assert!(state.chats_are_narrowed());
    world.run(&mut state, write(" "));
    assert_eq!(listed(&state), [waiting(), quiet()]);
    assert!(!state.chats_are_narrowed() && !state.finds_no_chat());
}

/// A read waits until the person stops typing, and one that is no longer wanted says nothing.
#[test]
fn the_list_is_as_it_was_until_what_was_typed_last_is_answered() {
    let world = world();
    let mut state = shown(&world);
    run(&mut state, [write("r")]);
    let early = read(&state);
    assert_eq!(early.pace, Pace::Calm);
    run(&mut state, [write("ra")]);
    let late = read(&state);
    assert_ne!(late, early);
    run(&mut state, [write(" ra ")]);
    assert_eq!(read(&state), late, "the same words");
    let answered = world.answer(&early.request).unwrap();
    state.answer(&early, answered);
    assert_eq!(listed(&state), [waiting(), quiet()]);
    assert_eq!(read(&state), late);
    state.told();
    world.settle(&mut state);
    assert_eq!(listed(&state), [quiet()]);
    assert_eq!(state.told(), ["One chat was found."]);
}

/// Else a person would take the chats of the words before for what they look for now.
#[test]
fn what_could_not_be_looked_for_leaves_no_chats_of_the_words_before() {
    let world = world();
    let mut state = shown(&world);
    run(&mut state, [write("1906")]);
    let wait = read(&state);
    state.answer(&wait, wait.request.failed(silence()));
    assert_eq!(listed(&state), []);
    assert!(!state.finds_no_chat(), "nobody knows that");
    world.run(&mut state, Command::ReadMoreConversations);
    assert_eq!(listed(&state), [plain()]);
}

#[test]
fn a_context_is_chosen_in_the_tree_with_all_beneath_it() {
    let world = world();
    let mut state = shown(&world);
    let control = |state: &State, it| state.control(&Focus::View(it));
    let button = control(&state, InView::ChatsWithin).unwrap();
    assert_eq!(button.label, "In all contexts");
    assert_eq!(control(&state, InView::ChatsOfAll), None);
    assert_eq!(
        state.check(&Command::LookWithin(Some(context(SHARE)))),
        Err(Refusal::NotThere),
        "it is chosen in the dialog alone"
    );
    world.run(&mut state, Command::Begin(Task::LookWithin));
    assert!(matches!(state.dialog(), Some(Dialog::LookWithin { .. })));
    assert_eq!(state.marked(TreeId::Target), Some(ROOT));
    let row = InDialog::Row(RowKey::Context(context(SHARE)));
    let row = state.control(&Focus::Dialog(row)).unwrap();
    let Kind::Row { activate, .. } = row.kind else {
        panic!("{row:?}");
    };
    world.run(&mut state, activate.unwrap().unwrap());
    assert_eq!(state.dialog(), None, "a choice closes it");
    assert_eq!(listed(&state), [waiting(), quiet()]);
    assert_eq!(state.conversations().unwrap().rest(), &Rest::End);
    let button = control(&state, InView::ChatsWithin).unwrap();
    assert_eq!(button.label, "In share");

    world.run(&mut state, write("1906"));
    assert!(state.finds_no_chat());
    let instead = control(&state, InView::LookInAll).unwrap();
    assert_eq!(instead.kind, Kind::Button(Ok(Command::LookWithin(None))));
    world.run(&mut state, Command::LookWithin(None));
    assert_eq!((listed(&state), within(&state)), (vec![plain()], None));
    assert_eq!(control(&state, InView::LookInAll), None);
    look_within(&world, &mut state, context(TOUR));
    assert_eq!(within(&state).as_deref(), Some("tour"));
    look_within(&world, &mut state, ROOT);
    assert_eq!(within(&state), None, "all are beneath the root");
}

/// It changes nothing at the service.
#[test]
fn a_client_that_only_reads_finds_chats_too() {
    let world = world();
    let mut state = world.open_as(Start {
        location: Location::Chats,
        is_read_only: true,
        ..Start::in_zone(Zone::UTC)
    });
    look_within(&world, &mut state, context(TOUR));
    world.run(&mut state, write("ghosts"));
    assert_eq!(listed(&state), [plain()]);
}

/// It is the one that the list is of, and not the one that was open among the files, as long as one is chosen.
#[test]
fn a_new_chat_begins_in_the_context_whose_chats_show() {
    let world = world();
    let mut state = world.open("/");
    world.run(&mut state, Command::Open(Location::Context(context(SHARE))));
    world.run(&mut state, SHOW);
    let begins = |state: &State| match state.place(&Focus::View(InView::NewChat)).kind {
        Kind::Link(Ok(Command::Open(Location::Sessions(on)))) => on,
        other => panic!("{other:?}"),
    };
    let among_files = begins(&state);
    assert_eq!(among_files, context(SHARE));
    look_within(&world, &mut state, context(TOUR));
    assert_eq!(begins(&state), context(TOUR));
    world.run(&mut state, Command::LookWithin(None));
    assert_eq!(begins(&state), among_files);
}

/// A person who can't see the list is told what was found by the read that they asked for again, too.
#[test]
fn what_is_found_at_the_second_try_is_told() {
    let world = world();
    let mut state = shown(&world);
    state.told();
    run(&mut state, [write("1906")]);
    let wait = read(&state);
    state.answer(&wait, wait.request.failed(silence()));
    let found = "One chat was found.".to_owned();
    assert!(!state.told().contains(&found));
    world.run(&mut state, Command::ReadMoreConversations);
    assert_eq!(listed(&state), [plain()]);
    assert_eq!(state.told(), [found]);
}

#[test]
fn a_context_that_is_gone_is_let_go_and_the_person_is_told() {
    let world = world();
    let mut state = shown(&world);
    look_within(&world, &mut state, context(TOUR));
    world.run(&mut state, write("old"));
    assert!(state.finds_no_chat());
    world.store.contexts.remove(&context(TOUR).to_string());
    state.told();
    let deleted = Happening::ContextDeleted(context(TOUR));
    hear(&mut state, happened(deleted));
    world.settle(&mut state);
    assert_eq!(listed(&state), [waiting()], "the words stay");
    let said = "The context tour is gone. Now all contexts are looked through.";
    assert_eq!(state.chats_trouble().as_deref(), Some(said));
    assert!(state.told().iter().any(|it| it == said));
    look_within(&world, &mut state, context(SHARE));
    assert_eq!(state.chats_trouble(), None);
}

/// The whole list stays, with what the person typed, and nothing asks again until another service may have come.
#[test]
fn a_service_that_can_t_find_any_says_so_and_all_show() {
    let world = world();
    world.store.sessions.lock().unwrap().finds_none = true;
    let mut state = shown(&world);
    state.told();
    world.run(&mut state, write("1906"));
    assert_eq!(listed(&state), [waiting(), quiet()]);
    assert_eq!(state.chats_trouble().as_deref(), Some(LACKS));
    assert_eq!(state.told(), [LACKS]);
    assert!(!state.chats_are_narrowed());
    run(&mut state, [write("190")]);
    assert_eq!(reads(&state), []);
    world.run(&mut state, Command::ReadMoreConversations);
    assert_eq!(listed(&state).len(), 3);
    run(&mut state, [write("")]);
    assert_eq!(state.chats_trouble(), None, "nothing is looked for");
    run(&mut state, [write("1906")]);
    world.store.sessions.lock().unwrap().finds_none = false;
    hear(&mut state, Heard::Events(Told::Lost(gone())));
    hear(&mut state, Heard::Events(Told::Connected { missed: true }));
    world.settle(&mut state);
    assert_eq!(
        (listed(&state), state.chats_trouble()),
        (vec![plain()], None)
    );
}

#[test]
fn more_than_the_service_takes_is_told_and_not_looked_for() {
    let world = world();
    let mut state = shown(&world);
    state.told();
    run(&mut state, [write(&"a".repeat(201))]);
    assert_eq!(reads(&state), []);
    let said = "A chat is looked for by 200 characters at most.";
    assert_eq!(state.chats_trouble().as_deref(), Some(said));
    assert_eq!(state.told(), [said]);
    run(&mut state, [write(&"a".repeat(202))]);
    assert_eq!(state.told(), [""; 0], "once");
    assert_eq!(listed(&state).len(), 2);
    world.run(&mut state, write("1906"));
    assert_eq!(
        (listed(&state), state.chats_trouble()),
        (vec![plain()], None)
    );
}

/// None of the chats that show is in it.
#[test]
fn a_context_that_is_renamed_elsewhere_may_bring_a_chat_in() {
    let world = world();
    let mut state = shown(&world);
    world.run(&mut state, write("harbor"));
    assert!(state.finds_no_chat());
    let put = |state: &mut State, called: &str, number| {
        let id = context(number).to_string();
        world.store.contexts.rename(&id, called).unwrap();
        let what = Happening::ContextPut {
            context: context(number),
            parent: Some(ROOT),
            how: Put::Renamed,
        };
        hear(state, happened(what));
        world.settle(state);
    };
    put(&mut state, "harbor", TOUR);
    assert_eq!(listed(&state), [plain()]);
    look_within(&world, &mut state, context(TOUR));
    put(&mut state, "the harbor", TOUR);
    assert_eq!(within(&state).as_deref(), Some("the harbor"));
}

#[test]
fn escape_clears_the_field_and_enter_opens_the_first_chat_that_was_found() {
    let world = world();
    let mut state = shown(&world);
    let field = Focus::View(InView::FindChat);
    let submit = |state: &State| match state.control(&field).unwrap().kind {
        Kind::Field { submit } => submit,
        kind => panic!("{kind:?}"),
    };
    assert!(submit(&state).is_err(), "nothing is looked for");
    assert_eq!(state.left_by(&field), None);
    run(&mut state, [write("1906")]);
    assert!(submit(&state).is_err(), "the first one isn't it yet");
    world.settle(&mut state);
    let to = Command::Open(Location::read(&chat_path_in(TOUR, plain())));
    assert_eq!(submit(&state), Ok(to));
    assert_eq!(state.left_by(&field), Some(Ok(write(""))));
    world.run(&mut state, write("nowhere"));
    assert!(submit(&state).is_err());
    look_within(&world, &mut state, context(TOUR));
    world.run(&mut state, write(""));
    assert_eq!(listed(&state), [plain()]);
    assert!(submit(&state).is_err(), "nothing was typed to find it by");
    run(&mut state, [write(&"a".repeat(201))]);
    assert!(submit(&state).is_err(), "it isn't found by that");
}

/// What a person looks for stays where they go to a chat and come back.
#[test]
fn what_is_looked_for_stays_as_a_person_comes_and_goes() {
    let world = world();
    let mut state = shown(&world);
    look_within(&world, &mut state, context(SHARE));
    world.run(&mut state, write("radio"));
    world.run(
        &mut state,
        Command::Open(Location::read(&chat_path(quiet()))),
    );
    let rename = Change::RenameContext(context(PSYOPS), name("waves"));
    world.run(&mut state, Command::Change(rename));
    world.run(&mut state, SHOW);
    assert_eq!(
        (listed(&state), state.chats_typed()),
        (vec![quiet()], "radio")
    );
    assert_eq!(within(&state).as_deref(), Some("share"));
}

fn chat_path_in(number: u32, session: SessionId) -> String {
    format!("/contexts/{}/chat/{session}", context(number))
}
