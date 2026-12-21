//! What holds, which a screen tells a person as long as it does: a service out of reach, and a client that only
//! reads, whose writes are refused before anything is filled in, and which starts no write it was left.

#[cfg(test)]
mod support;

use std::num::{NonZeroU16, NonZeroU64};
use std::path::PathBuf;

use mikoshi_domain::chat::{Decided, Decision};
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::uploads::{Order, Reached};
use mikoshi_state::command::{
    Change, Choice, Command, Field, FilterEdit, Kind, NoticeKey, Pick, Refusal, RuleEdit, Task,
};
use mikoshi_state::disk::{Left, Noted};
use mikoshi_state::focus::{Focus, InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request};
use mikoshi_state::settings::{self, Offered, SetName, Setting};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::tree::{RowKey, TreeId};
use support::Frame;
use support::chat::{calls, here, parse, quiet, say, the_events};
use support::{FAILED, TOUR, VIEWS, World, context, detail, item, name, refusal, silence};

/// An unfinished upload, as the client before noted it.
fn left_an_upload() -> Left {
    let order = Order {
        path: "/x/a.pdf".into(),
        context: ContextId::ROOT,
        reached: Reached::Nothing,
    };
    let noted = Noted {
        order,
        is_paused: false,
    };
    Left {
        uploads: vec![(1, noted)],
        ..Left::default()
    }
}

fn read_only(world: &World, left: Left) -> State {
    world.open_as(Start {
        location: Location::HOME,
        is_read_only: true,
        left,
        ..Start::default()
    })
}

/// Every command, each with whether it writes: a new variant has to be added here to compile the match below.
fn every_command(state: &State) -> Vec<(Command, bool)> {
    let upload = state.uploads()[0].id();
    let share = context(1);
    let held = Box::new(detail(item(FAILED)).item);
    let decided = Decided {
        call: parse("\"call-9\""),
        decision: Decision::Approve { always: false },
    };
    let table = vec![
        (Command::Open(Location::HOME), false),
        (Command::Back, false),
        (Command::Forward, false),
        (Command::Reload, false),
        (Command::ToggleContexts, false),
        (Command::ToggleNotices, false),
        (Command::Dismiss(NoticeKey::Look), false),
        (Command::ShowHelp, false),
        (Command::ShowSettings, false),
        (
            Command::Settings(settings::Command::Set(Setting::Palette(SetName::new(
                "github",
            )))),
            false,
        ),
        (
            Command::Settings(settings::Command::Offer(Offered::default())),
            false,
        ),
        (
            Command::Settings(settings::Command::TellOfLook(None)),
            false,
        ),
        (Command::SetWide(true), false),
        (Command::FocusTaken, false),
        (Command::FocusIs(Focus::View(InView::Top)), false),
        (Command::EditSearch, false),
        (Command::LeaveSearch, false),
        (Command::Expand(TreeId::Side, share), false),
        (Command::Collapse(TreeId::Side, share), false),
        (Command::ReadMore(TreeId::Side, share), false),
        (
            Command::GoToRow(TreeId::Side, RowKey::Context(share)),
            false,
        ),
        (Command::ShowPage(NonZeroU64::MIN), false),
        (Command::ShowPageSize(NonZeroU16::MIN), false),
        (Command::Begin(Task::CreateContext), true),
        (Command::Begin(Task::RenameContext), true),
        (Command::Begin(Task::MoveContext), true),
        (Command::Begin(Task::DeleteContext), true),
        (Command::Begin(Task::DeleteItem), true),
        (Command::Begin(Task::FilterSearch), false),
        (Command::Begin(Task::EditRules), false),
        (Command::Begin(Task::SaveAnswer(1)), true),
        (Command::Begin(Task::Upload), false),
        (Command::Begin(Task::Citations), false),
        (Command::Begin(Task::Answers), true),
        (Command::Close, false),
        (Command::Write(Field::Search, "x".to_owned()), false),
        (Command::Write(Field::Condition(0), "x".to_owned()), false),
        (Command::Write(Field::Message, "x".to_owned()), true),
        (
            Command::Write(Field::Note(calls()[0]), "x".to_owned()),
            true,
        ),
        (Command::Write(Field::Name, "x".to_owned()), true),
        (Command::ChooseKind(Kind::Query), true),
        (Command::ChooseParent(share), true),
        (Command::ChooseTarget(share), true),
        (Command::EditFilter(FilterEdit::Add), false),
        (Command::EditRule(RuleEdit::Tool("relay".to_owned())), true),
        (Command::ReadOlder, false),
        (say(here(quiet()), "hello"), true),
        (Command::Stop(quiet()), true),
        (Command::Choose(quiet(), calls()[0], Choice::Approve), true),
        (Command::Decide(quiet(), vec![decided]), true),
        (Command::Pick(Pick::Files(share)), true),
        (Command::Pick(Pick::Place(held.clone())), false),
        (
            Command::Upload(share, vec![PathBuf::from("/x/b.pdf")]),
            true,
        ),
        (Command::Pause(upload), false),
        (Command::GoOn(upload), true),
        (Command::Cancel(upload), false),
        (Command::Clear(upload), false),
        (Command::Fetch, false),
        (Command::ToggleStages, false),
        (Command::Save(held, PathBuf::from("/x/c.pdf")), false),
        (Command::StopSaving(item(FAILED)), false),
        (
            Command::Change(Change::RenameContext(share, name("b"))),
            true,
        ),
        (Command::Change(Change::RetryIngest(item(FAILED))), true),
        (Command::Undo, true),
    ];
    // Exhaustive, so that a new command can't pass unlisted.
    for (command, _) in &table {
        match command {
            Command::Open(_)
            | Command::Back
            | Command::Forward
            | Command::Reload
            | Command::ToggleContexts
            | Command::ToggleNotices
            | Command::Dismiss(_)
            | Command::ShowHelp
            | Command::ShowSettings
            | Command::Settings(_)
            | Command::SetWide(_)
            | Command::FocusIs(_)
            | Command::FocusTaken
            | Command::EditSearch
            | Command::LeaveSearch
            | Command::Expand(..)
            | Command::Collapse(..)
            | Command::ReadMore(..)
            | Command::GoToRow(..)
            | Command::ShowPage(_)
            | Command::ShowPageSize(_)
            | Command::Begin(_)
            | Command::Close
            | Command::Write(..)
            | Command::ChooseKind(_)
            | Command::ChooseParent(_)
            | Command::ChooseTarget(_)
            | Command::EditFilter(_)
            | Command::EditRule(_)
            | Command::ReadOlder
            | Command::Say(..)
            | Command::Stop(_)
            | Command::Choose(..)
            | Command::Decide(..)
            | Command::Pick(_)
            | Command::Upload(..)
            | Command::Pause(_)
            | Command::GoOn(_)
            | Command::Cancel(_)
            | Command::Clear(_)
            | Command::Fetch
            | Command::ToggleStages
            | Command::Save(..)
            | Command::StopSaving(_)
            | Command::Change(_)
            | Command::Undo => {}
        }
    }
    table
}

#[test]
fn every_command_says_whether_it_writes_and_a_client_that_only_reads_refuses_each_that_does() {
    let world = World::new();
    let mut state = read_only(&world, left_an_upload());
    assert!(state.is_read_only());
    for (command, writes) in every_command(&state) {
        assert_eq!(command.writes(), writes, "{command:?}");
        if writes {
            assert_eq!(state.check(&command), Err(Refusal::ReadOnly), "{command:?}");
            assert_eq!(
                state.run(command.clone()),
                Err(Refusal::ReadOnly),
                "{command:?}"
            );
        } else {
            assert_ne!(state.check(&command), Err(Refusal::ReadOnly), "{command:?}");
        }
    }
    // The control says why before it is used.
    let begin = state.control(&mikoshi_state::focus::Focus::Pane(
        mikoshi_state::focus::InPane::Begin(Task::CreateContext),
    ));
    let offered = begin.map(|it| it.role.click().cloned());
    assert_eq!(offered, Some(Some(Err(Refusal::ReadOnly))));
}

#[test]
fn a_client_that_may_write_offers_the_same_writes() {
    let world = World::new();
    let state = world.open("/");
    assert!(!state.is_read_only());
    assert_eq!(state.check(&Command::Begin(Task::CreateContext)), Ok(()));
}

#[test]
fn a_client_that_only_reads_starts_no_upload_it_was_left_and_says_what_waits() {
    let world = World::new();
    let (mut state, news) = world.open_telling(Start {
        location: Location::HOME,
        is_read_only: true,
        left: left_an_upload(),
        ..Start::default()
    });
    assert_eq!(
        news,
        ["a.pdf waits to be uploaded by a client that may change this service."]
    );
    let sends = |state: &State| {
        let listens = state.listens().into_iter();
        listens.filter(|it| !it.source.is_endless()).count()
    };
    assert_eq!(sends(&state), 0, "an upload was started");
    // Nor when the listening comes back after an outage.
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Lost(silence())));
    state.hear(&events, Heard::Events(Told::Connected { missed: false }));
    world.settle(&mut state);
    assert_eq!(
        sends(&state),
        0,
        "an upload was started when the listening came back"
    );
}

#[test]
fn a_client_that_may_write_goes_on_with_an_upload_it_was_left() {
    let world = World::new();
    let (_, told) = world.open_telling(Start {
        location: Location::HOME,
        left: left_an_upload(),
        ..Start::default()
    });
    assert_eq!(told, ["Going on with a.pdf."]);
}

/// A state that listens, with everything read.
fn listening(world: &World) -> State {
    let mut state = world.open("/");
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Connected { missed: true }));
    world.settle(&mut state);
    state
}

/// The path fails once for want of an answer, and is then left unanswered; the rest is answered.
fn path_fails(world: &World) -> impl Fn(&Request) -> Option<Answer> + '_ {
    let failed = std::cell::Cell::new(false);
    move |request| match request {
        Request::Path(_) if failed.replace(true) => None,
        Request::Path(_) => Some(Answer::Path(Err(silence()))),
        other => world.answer(other),
    }
}

#[test]
fn the_service_is_out_of_reach_while_the_listening_has_lost_it() {
    let world = World::new();
    let mut state = listening(&world);
    assert_eq!(state.unreachable(), None);
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Lost(silence())));
    assert_eq!(state.unreachable(), Some(&silence()));
    state.hear(&events, Heard::Events(Told::Connected { missed: false }));
    assert_eq!(state.unreachable(), None);
}

#[test]
fn a_read_that_failed_in_an_outage_is_read_again_when_the_listening_is_back() {
    let world = World::new();
    let mut state = listening(&world);
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Lost(silence())));
    assert_eq!(state.run(Command::Reload), Ok(()));
    state.settle_with(path_fails(&world));
    assert!(state.path().error().is_some());
    // The stream resumes from its cursor, so it missed nothing; what failed meanwhile is read again all the same.
    state.hear(&events, Heard::Events(Told::Connected { missed: false }));
    world.settle(&mut state);
    assert_eq!(state.path().error(), None);
    assert_eq!(state.unreachable(), None);
}

#[test]
fn a_path_that_fails_while_the_listening_holds_shows_why_and_try_again() {
    use mikoshi_state::focus::{Focus, InView};
    let world = World::new();
    let mut state = listening(&world);
    assert_eq!(state.run(Command::Reload), Ok(()));
    state.settle_with(path_fails(&world));
    assert_eq!(
        state.unreachable(),
        None,
        "a read that fails isn't the service out of reach"
    );
    assert_eq!(state.path().error(), Some(&silence()));
    let again = state.control(&Focus::View(InView::Reload));
    let again = again.map(|it| (it.label, it.role.click().cloned()));
    let said = format!("Try again: {}", silence());
    assert_eq!(again, Some((said, Some(Ok(Command::Reload)))));
    let waits = state.waits_for();
    let is_asked = waits
        .iter()
        .any(|it| matches!(it.request, Request::Path(_)));
    assert!(!is_asked, "it is read again by itself: {waits:?}");
}

#[test]
fn a_launch_that_never_connects_says_the_service_is_out_of_reach_at_once() {
    let world = World::new();
    let mut state = State::new(Start::default());
    state.settle_with(path_fails(&world));
    assert_eq!(state.unreachable(), Some(&silence()));
    // Once the listening has connected, it is the listening that says.
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Connected { missed: true }));
    world.settle(&mut state);
    assert_eq!(state.unreachable(), None);
}

#[test]
fn after_a_dismissal_the_focus_goes_to_the_next_notice_else_the_one_before_else_the_bell() {
    use mikoshi_state::focus::{Focus, InHeader, InNotices, InView};
    let world = World::new();
    let mut state = world.open("/");
    let mut keys = Vec::new();
    for (number, to) in [(TOUR, "a"), (VIEWS, "b")] {
        let change = Change::RenameContext(context(number), name(to));
        assert_eq!(state.run(Command::Change(change.clone())), Ok(()));
        state.settle_with(|request| Some(request.failed(refusal(403, "no"))));
        keys.push(NoticeKey::Failed(change));
    }
    state.tell_of_look(Some("c.toml: not TOML".to_owned()));
    keys.push(NoticeKey::Look);
    let held: Vec<_> = state.notices().iter().map(|(key, _)| key.clone()).collect();
    assert_eq!(held, keys);
    let before = Focus::View(InView::Top);
    state.focus_is(before.clone());
    assert_eq!(state.run(Command::ToggleNotices), Ok(()));
    let follow = |key: &NoticeKey| Focus::Notices(InNotices::Follow(key.clone()));
    assert_eq!(
        state.take().focus,
        Some(follow(&keys[0])),
        "the list opens on its first"
    );
    let follow = |key: &NoticeKey| Focus::Notices(InNotices::Follow(key.clone()));
    let dismiss = |state: &mut State, key: &NoticeKey| {
        state.focus_is(Focus::Notices(InNotices::Dismiss(key.clone())));
        assert_eq!(state.run(Command::Dismiss(key.clone())), Ok(()));
        state.take().focus
    };
    // The middle one: the next.
    assert_eq!(dismiss(&mut state, &keys[1]), Some(follow(&keys[2])));
    // The last: the one before.
    assert_eq!(dismiss(&mut state, &keys[2]), Some(follow(&keys[0])));
    // The only one: the bell, with the list open; Escape goes back to where it was.
    let bell = Focus::Header(InHeader::Notices);
    assert_eq!(dismiss(&mut state, &keys[0]), Some(bell));
    assert!(state.shows_notices());
    assert_eq!(state.run(Command::Close), Ok(()));
    assert_eq!(state.focus(), &before);
}

#[test]
fn what_the_window_and_the_catalog_tell_reaches_through_any_dialog_and_writes_nothing() {
    let world = World::new();
    let mut state = world.open("/");
    world.run(&mut state, Command::ShowHelp);
    assert!(state.dialog().is_some());
    let told = [
        Command::SetWide(false),
        Command::FocusIs(Focus::View(InView::Top)),
        Command::FocusTaken,
        Command::Settings(settings::Command::Offer(Offered::default())),
        Command::Settings(settings::Command::TellOfLook(Some(
            "a.toml: not TOML".into(),
        ))),
    ];
    for command in told {
        assert!(!command.writes(), "{command:?}");
        assert_eq!(state.run(command.clone()), Ok(()), "{command:?}");
    }
    assert!(
        state.dialog().is_some(),
        "nothing it told closed the dialog"
    );
    assert!(state.has_drawer(), "the window is narrow now");
    let set = Command::Settings(settings::Command::Set(Setting::Shortcuts(false)));
    assert_eq!(
        state.run(set),
        Err(Refusal::Covered),
        "a person's choice is covered"
    );
}

#[test]
fn every_event_leaves_by_the_outbox_once_in_order_with_the_focus_last() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.events(), [], "the opening's were taken");
    let look = Command::Settings(settings::Command::TellOfLook(Some(
        "a.toml: not TOML".into(),
    )));
    assert_eq!(state.run(look), Ok(()));
    world.run(&mut state, Command::Begin(Task::Upload));
    let target = state.marked(TreeId::Target).unwrap();
    assert_eq!(state.run(Command::Pick(Pick::Files(target))), Ok(()));
    let events = state.events();
    let [
        Event::Told(told),
        Event::PickWanted(Pick::Files(picked)),
        Event::FocusMoved(_),
    ] = &events[..]
    else {
        panic!("{events:?}");
    };
    assert_eq!((told.as_str(), *picked), ("a.toml: not TOML", target));
    assert_eq!(state.events(), [], "each is handed out once");
}

#[test]
fn the_focus_the_ui_tells_counts_for_nothing_until_it_acknowledges_the_state_s_ask() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.run(Command::EditSearch), Ok(()));
    let asked = Focus::Header(InHeader::Search);
    let elsewhere = Focus::View(InView::Top);
    assert_eq!(state.run(Command::FocusIs(elsewhere.clone())), Ok(()));
    assert_eq!(state.focus(), &asked);
    assert_eq!(state.events(), [Event::FocusMoved(asked.clone())]);
    assert_eq!(state.events(), [], "it is handed out once");
    // Handed out, and not yet acknowledged: the UI may still tell where it was.
    assert_eq!(state.run(Command::FocusIs(elsewhere.clone())), Ok(()));
    assert_eq!(state.focus(), &asked);
    assert_eq!(state.run(Command::FocusTaken), Ok(()));
    assert_eq!(state.run(Command::FocusIs(elsewhere.clone())), Ok(()));
    assert_eq!(state.focus(), &elsewhere);
}

#[test]
fn an_ask_raised_after_one_was_handed_out_outlives_the_first_one_s_acknowledgement() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.run(Command::EditSearch), Ok(()));
    let [Event::FocusMoved(_)] = &state.events()[..] else {
        panic!("no ask");
    };
    assert_eq!(state.run(Command::LeaveSearch), Ok(()));
    assert_eq!(state.run(Command::FocusTaken), Ok(()));
    let top = Focus::View(InView::Top);
    assert_eq!(
        state.run(Command::FocusIs(Focus::Header(InHeader::Search))),
        Ok(())
    );
    assert_eq!(state.focus(), &top, "the second ask still holds");
    assert_eq!(state.events(), [Event::FocusMoved(top)]);
}
