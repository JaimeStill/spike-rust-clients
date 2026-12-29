//! What holds, which a screen tells a person as long as it does: a service out of reach, and a client that only
//! reads, whose writes are refused before anything is filled in, and which starts no write it was left.

use std::num::{NonZeroU16, NonZeroU64};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::Frame;
use crate::support::chat::{
    an_unsent, ask_of, calls, chat_path, here, number, parse, quiet, say, the_events, waiting,
};
use crate::support::{
    FAILED, SHARE, TOUR, VIEWS, World, a_job, context, detail, item, name, refusal, silence,
};
use mikoshi_domain::chat::{Decided, Decision};
use mikoshi_domain::content::pdf::Sight;
use mikoshi_domain::contexts::{Move, NewContext};
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_domain::time::Zone;
use mikoshi_domain::uploads::{Order, Reached};
use mikoshi_state::command::{
    Change, Choice, Command, Field, FilterEdit, Kind, NoticeKey, Pick, Playing, Refusal, RuleEdit,
    Task,
};
use mikoshi_state::details::{Fit, Tab};
use mikoshi_state::disk::{Left, Noted};
use mikoshi_state::focus::{Focus, InDialog, InHeader, InView};
use mikoshi_state::handed::{Handed, ListedId};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request};
use mikoshi_state::settings::{self, Offered, SetName, Setting};

use mikoshi_state::state::{Event, Live, Start, State};
use mikoshi_state::tree::{RowKey, TreeId};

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
        ..Start::in_zone(Zone::UTC)
    })
}

fn dropped() -> Handed {
    Handed::dropped(vec![PathBuf::from("/x/b.pdf")], Vec::new())
}

/// A file that some client lists.
fn listed() -> ListedId {
    let mut state = World::new().open("/");
    assert_eq!(state.run(Command::Take(dropped())), Ok(()));
    let first = state.files_listed().and_then(|it| it.files().first());
    first.map_or_else(|| panic!("nothing is listed"), |it| it.id())
}

/// Every command, each with whether it writes: a new variant has to be added here to compile the match below.
fn every_command(state: &State) -> Vec<(Command, bool)> {
    let upload = state.uploads()[0].id();
    let share = context(1);
    let unsent = an_unsent(&World::new());
    let held = Box::new(detail(item(FAILED)).item);
    let open = World::new().open(&chat_path(waiting()));
    let decided = Decided {
        ask: calls()[0],
        call: parse("\"call-9\""),
        decision: Decision::Approve { always: false },
    };
    let call = number(&World::new().open(&chat_path(waiting())), calls()[0]);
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
        (Command::GoToSetting(InDialog::Scheme), false),
        (Command::GoToMissing, true),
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
        (Command::ShowTypedPage, false),
        (Command::ShowPageSize(NonZeroU16::MIN), false),
        (Command::Begin(Task::CreateContext), true),
        (Command::Begin(Task::RenameContext), true),
        (Command::Begin(Task::MoveContext), true),
        (Command::Begin(Task::DeleteContext), true),
        (Command::Begin(Task::DeleteItem), true),
        (Command::Begin(Task::DeleteChat(share, quiet())), true),
        (Command::Begin(Task::FilterSearch), false),
        (Command::Begin(Task::LookWithin), false),
        (Command::Begin(Task::EditRules), false),
        (Command::Begin(Task::Upload), false),
        (Command::Begin(Task::Citations), false),
        (Command::Begin(Task::Answers), true),
        (Command::Begin(Task::Events), false),
        (Command::Close, false),
        (Command::Leave(Field::Name), false),
        (Command::Write(Field::Search, "x".to_owned()), false),
        (Command::Write(Field::Chats, "x".to_owned()), false),
        (Command::Write(Field::Condition(0), "x".to_owned()), false),
        (Command::Write(Field::Message, "x".to_owned()), true),
        (Command::Write(Field::Note(call), "x".to_owned()), true),
        (Command::Write(Field::Name, "x".to_owned()), true),
        (Command::Write(Field::AnswerName(1), "x".to_owned()), true),
        (Command::ChooseKind(Kind::Query), true),
        (Command::ChooseParent(share), true),
        (Command::ChooseTarget(share), true),
        (Command::EditFilter(FilterEdit::Add), false),
        (Command::EditRule(RuleEdit::Tool("relay".to_owned())), true),
        (Command::ReadOlder, false),
        (Command::SetAreas(true), false),
        (Command::ReadMoreConversations, false),
        (Command::LookWithin(Some(share)), false),
        (say(here(quiet()), "hello"), true),
        (Command::SendAgain(unsent), true),
        (Command::EditUnsent(unsent), true),
        (Command::SendAnew(unsent), true),
        (Command::CopyUnsent(unsent), false),
        (Command::Discard(unsent), false),
        (Command::PutBack(unsent), false),
        (Command::HoldDraft, false),
        (Command::Stop(quiet()), true),
        (
            Command::Choose(quiet(), ask_of(calls()[0]), Choice::Approve),
            true,
        ),
        (
            Command::Decide(quiet(), ask_of(calls()[1]), true, vec![decided]),
            true,
        ),
        (Command::AddNote(number(&open, calls()[0])), true),
        (Command::Pick(Pick::Files(share)), true),
        (Command::Pick(Pick::Place(held.clone())), false),
        (
            Command::Upload(share, vec![PathBuf::from("/x/b.pdf")]),
            true,
        ),
        (Command::Take(dropped()), true),
        (Command::LeaveOut(listed()), false),
        (Command::LeaveAllOut, false),
        (Command::ClearRefused, false),
        (Command::ShowMoreFiles, false),
        (Command::ShowMoreUploads, false),
        (Command::Pause(upload), false),
        (Command::GoOn(upload), true),
        (Command::Cancel(upload), false),
        (Command::Clear(upload), false),
        (Command::Fetch, false),
        (Command::StopFetching, false),
        (Command::SeePages(Sight::default(), Instant::now()), false),
        (Command::TryPage(3), false),
        (Command::ToggleDetails, false),
        (Command::ShowTab(Tab::Events), false),
        (Command::FitDetails(Fit::Drawer), false),
        (Command::ShowJob(a_job()), false),
        (Command::TogglePrompt, false),
        (Command::OpenCopy(item(FAILED)), false),
        (Command::StopOpening(item(FAILED)), false),
        (Command::Save(held, PathBuf::from("/x/c.pdf")), false),
        (Command::StopSaving(item(FAILED)), false),
        (Command::Recording(Playing::Play), false),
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
            | Command::OpenMatch(..)
            | Command::Back
            | Command::Forward
            | Command::Reload
            | Command::ToggleContexts
            | Command::ToggleNotices
            | Command::Dismiss(_)
            | Command::ShowHelp
            | Command::ShowSettings
            | Command::GoToSetting(_)
            | Command::GoToMissing
            | Command::Settings(_)
            | Command::SetWide(_)
            | Command::EditSearch
            | Command::LeaveSearch
            | Command::Expand(..)
            | Command::Collapse(..)
            | Command::ReadMore(..)
            | Command::GoToRow(..)
            | Command::ShowPage(_)
            | Command::ShowTypedPage
            | Command::ShowPageSize(_)
            | Command::Begin(_)
            | Command::Close
            | Command::Leave(_)
            | Command::Write(..)
            | Command::ChooseKind(_)
            | Command::ChooseParent(_)
            | Command::ChooseTarget(_)
            | Command::EditFilter(_)
            | Command::EditRule(_)
            | Command::ReadOlder
            | Command::SetAreas(_)
            | Command::ReadMoreConversations
            | Command::Say(..)
            | Command::SendAgain(_)
            | Command::EditUnsent(_)
            | Command::Discard(_)
            | Command::PutBack(_)
            | Command::HoldDraft
            | Command::SendAnew(_)
            | Command::CopyUnsent(_)
            | Command::Stop(_)
            | Command::Choose(..)
            | Command::Decide(..)
            | Command::AddNote(_)
            | Command::Pick(_)
            | Command::Upload(..)
            | Command::Take(_)
            | Command::LeaveOut(_)
            | Command::LeaveAllOut
            | Command::ClearRefused
            | Command::ShowMoreFiles
            | Command::ShowMoreUploads
            | Command::Pause(_)
            | Command::GoOn(_)
            | Command::Cancel(_)
            | Command::Clear(_)
            | Command::Fetch
            | Command::StopFetching
            | Command::SeePages(..)
            | Command::TryPage(_)
            | Command::Recording(_)
            | Command::ToggleDetails
            | Command::ShowTab(_)
            | Command::FitDetails(_)
            | Command::ShowJob(_)
            | Command::TogglePrompt
            | Command::Save(..)
            | Command::StopSaving(_)
            | Command::OpenCopy(_)
            | Command::StopOpening(_)
            | Command::Change(_)
            | Command::LookWithin(_)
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
    let begin = state.control(&mikoshi_state::focus::Focus::View(
        mikoshi_state::focus::InView::Begin(Task::CreateContext),
    ));
    let offered = begin.map(|it| it.kind.click().cloned());
    assert_eq!(offered, Some(Some(Err(Refusal::ReadOnly))));
}

/// What stops something, so that the second press of a double click leaves it, however it came to stand in the place of what
/// started it.
#[test]
fn every_command_says_whether_it_stops_what_was_started() {
    let world = World::new();
    let state = read_only(&world, left_an_upload());
    let all = every_command(&state).into_iter().map(|(it, _)| it);
    let stops: Vec<_> = all.filter(Command::stops).collect();
    let [
        Command::Stop(_),
        Command::Pause(_),
        Command::Cancel(_),
        Command::StopFetching,
        Command::StopOpening(_),
        Command::StopSaving(_),
    ] = &stops[..]
    else {
        panic!("{stops:?}");
    };
}

/// What starts something by itself, which the second press of a double click would do twice. Nothing else may say it: a box, a
/// stepper or a page would lose the second of two quick clicks.
#[test]
fn every_command_says_whether_it_starts_what_goes_on_by_itself() {
    let world = World::new();
    let state = read_only(&world, left_an_upload());
    let all = every_command(&state).into_iter().map(|(it, _)| it);
    let starts: Vec<_> = all.filter(Command::starts).collect();
    let [
        Command::Reload,
        Command::ReadOlder,
        Command::ReadMoreConversations,
        Command::Say(..),
        Command::SendAgain(_),
        Command::SendAnew(_),
        Command::Decide(..),
        Command::Pick(Pick::Files(_)),
        Command::Pick(Pick::Place(_)),
        Command::Upload(..),
        Command::GoOn(_),
        Command::Fetch,
        Command::TryPage(_),
        Command::OpenCopy(_),
        Command::Save(..),
        Command::Recording(Playing::Play),
        Command::Change(Change::RenameContext(..)),
        Command::Change(Change::RetryIngest(_)),
        Command::Undo,
    ] = &starts[..]
    else {
        panic!("{starts:?}");
    };
    for other in [
        Playing::Seek(Duration::ZERO),
        Playing::Volume(1.0),
        Playing::Mute(true),
    ] {
        assert!(!Command::Recording(other).starts());
    }
}

/// Every change that is sent, by what sends it: a button starts it, and the one that a check box sends is turned back by the
/// next click.
#[test]
fn every_change_starts_but_the_one_that_a_check_box_sends() {
    let (one, held) = (context(TOUR), item(FAILED));
    let rule = NewRule {
        tool: "relay".to_owned(),
        only: None,
        effect: Effect::Deny,
    };
    let changes = [
        Change::CreateContext(NewContext {
            parent: one,
            name: name("a"),
            filter: None,
        }),
        Change::RenameContext(one, name("a")),
        Change::MoveContext(
            one,
            Move {
                parent: one,
                name: None,
            },
        ),
        Change::DeleteContext {
            context: one,
            descendants: 0,
        },
        Change::DeleteItem(held),
        Change::DeleteSession(one, quiet()),
        Change::RetryIngest(held),
        Change::SaveSession(one, quiet(), true),
        Change::SaveSession(one, quiet(), false),
        Change::SaveAnswer {
            context: one,
            session: quiet(),
            seq: 1,
            name: None,
        },
        Change::AddRule(one, rule),
        Change::RemoveRule(one, "01a28f50-0000-7000-8000-000000000001".parse().unwrap()),
    ];
    for change in changes {
        // Exhaustive, so that a new change can't pass unlisted.
        let starts = match &change {
            Change::CreateContext(_)
            | Change::RenameContext(..)
            | Change::MoveContext(..)
            | Change::DeleteContext { .. }
            | Change::DeleteItem(_)
            | Change::DeleteSession(..)
            | Change::RetryIngest(_)
            | Change::SaveAnswer { .. }
            | Change::AddRule(..)
            | Change::RemoveRule(..) => true,
            Change::SaveSession(..) => false,
        };
        assert_eq!(
            Command::Change(change.clone()).starts(),
            starts,
            "{change:?}"
        );
    }
}

/// A press means one thing done to one thing. Two that differ mean the same only where the person made the difference, or where
/// they are two ways to one end.
#[test]
fn every_command_means_something_of_its_own() {
    let world = World::new();
    let state = read_only(&world, left_an_upload());
    let mut all: Vec<_> = every_command(&state).into_iter().map(|it| it.0).collect();
    let (one, two) = (context(1), context(2));
    let count = |descendants| {
        Command::Change(Change::DeleteContext {
            context: one,
            descendants,
        })
    };
    let session = |saves| Command::Change(Change::SaveSession(one, quiet(), saves));
    let ask = |choice| Command::Choose(quiet(), ask_of(calls()[0]), choice);
    all.extend([
        Command::Open(Location::Context(one)),
        Command::Open(Location::Sessions(one)),
        Command::ChooseParent(two),
        Command::Pick(Pick::Files(two)),
        count(1),
        count(2),
        session(true),
        session(false),
        Command::Change(Change::RenameContext(two, name("b"))),
        Command::Change(Change::DeleteItem(item(FAILED))),
        Command::EditFilter(FilterEdit::Remove(0)),
        Command::EditFilter(FilterEdit::Remove(1)),
        Command::EditRule(RuleEdit::Target(two)),
        ask(Choice::Deny),
        ask(Choice::Always(true)),
        ask(Choice::Always(false)),
        Command::Settings(settings::Command::Set(Setting::Shortcuts(true))),
        Command::Settings(settings::Command::Set(Setting::Shortcuts(false))),
    ]);
    let means = |it: &Command| state.meaning(&Focus::Elsewhere, it);
    for (at, one) in all.iter().enumerate() {
        for two in &all[..at] {
            let is_same = matches!(
                (two, one),
                (Command::Pick(Pick::Place(_)), Command::Save(..))
            );
            assert_eq!(means(one) == means(two), is_same, "{one:?} and {two:?}");
        }
    }
    let rename = |to| Command::Change(Change::RenameContext(one, name(to)));
    for (one, two) in [
        (say(here(quiet()), "a"), say(here(quiet()), "b")),
        (rename("a"), rename("b")),
        // Whether it sends them all is by what the person chose on the others.
        (
            ask(Choice::Deny),
            Command::Decide(quiet(), ask_of(calls()[0]), false, Vec::new()),
        ),
    ] {
        assert_eq!(means(&one), means(&two), "{one:?} and {two:?}");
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
fn a_client_that_only_reads_starts_no_upload_it_was_left_and_says_what_waits() {
    let world = World::new();
    let (mut state, news) = world.open_telling(Start {
        location: Location::HOME,
        is_read_only: true,
        left: left_an_upload(),
        ..Start::in_zone(Zone::UTC)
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
        ..Start::in_zone(Zone::UTC)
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

/// A break that nobody told of leaves the listening as it was, and a read may have failed in it all the same.
#[test]
fn what_failed_in_a_break_that_was_not_told_of_is_read_again() {
    let world = World::new();
    let mut state = listening(&world);
    let events = the_events(&state);
    assert_eq!(state.run(Command::Reload), Ok(()));
    state.settle_with(path_fails(&world));
    assert!(state.path().error().is_some());
    state.hear(&events, Heard::Events(Told::Connected { missed: false }));
    world.settle(&mut state);
    assert_eq!(state.path().error(), None);
}

/// A stream that a proxy ends is soon open again. Only a loss that lasts is told of.
#[test]
fn a_short_break_is_told_to_nobody_and_costs_no_read() {
    let world = World::new();
    let mut state = listening(&world);
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Reconnecting));
    assert_eq!(state.live(), &Live::Reconnecting);
    assert_eq!(state.unreachable(), None);
    assert_eq!(state.told(), [""; 0]);
    state.hear(&events, Heard::Events(Told::Connected { missed: false }));
    assert_eq!(state.live(), &Live::Connected);
    assert_eq!(state.waits_for(), []);
}

/// The way down, or the view alone.
#[test]
fn what_failed_in_a_short_break_is_read_again_once_it_is_over() {
    let is_read = |state: &State| {
        let waits = state.waits_for();
        waits.iter().any(|it| {
            matches!(
                it.request,
                Request::Path(_) | Request::Children(..) | Request::Covered(..)
            )
        })
    };
    for is_path in [true, false] {
        let world = World::new();
        let mut state = listening(&world);
        let events = the_events(&state);
        state.hear(&events, Heard::Events(Told::Reconnecting));
        assert_eq!(state.run(Command::Reload), Ok(()));
        let has_failed = std::cell::Cell::new(false);
        state.settle_with(|request| {
            let fails = matches!(request, Request::Path(_)) == is_path;
            if !fails {
                return world.answer(request);
            }
            has_failed.set(true);
            Some(request.failed(silence()))
        });
        assert!(has_failed.get());
        assert_eq!(state.unreachable().is_some(), is_path);
        assert!(!is_read(&state), "it waits for a connection or a person");
        state.hear(&events, Heard::Events(Told::Connected { missed: false }));
        assert!(is_read(&state), "of the path: {is_path}");
        world.settle(&mut state);
        assert_eq!(state.unreachable(), None);
        let again = state.control(&Focus::View(InView::Reload));
        assert_eq!(again, None);
    }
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
    let again = again.map(|it| (it.label, it.kind.click().cloned()));
    let said = format!("Try again. {}", silence());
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
    let mut state = State::new(Start::in_zone(Zone::UTC));
    state.settle_with(path_fails(&world));
    assert_eq!(state.unreachable(), Some(&silence()));
    // Once the listening has connected, it is the listening that says.
    let events = the_events(&state);
    state.hear(&events, Heard::Events(Told::Connected { missed: true }));
    world.settle(&mut state);
    assert_eq!(state.unreachable(), None);
}

/// The root is what every client begins at, so its name needs no read. Another context is known by its id alone.
#[test]
fn the_root_has_its_name_before_anything_was_read_and_after_that_failed() {
    let mut state = State::new(Start::in_zone(Zone::UTC));
    assert_eq!(state.path_said().as_deref(), Some("root"));
    let world = World::new();
    state.settle_with(path_fails(&world));
    assert!(state.path().error().is_some());
    assert_eq!(state.path_said().as_deref(), Some("root"));

    let place = Location::Context(context(SHARE));
    let mut state = State::new(Start {
        location: place,
        ..Start::in_zone(Zone::UTC)
    });
    assert_eq!(state.path_said(), None, "it may have a name");
    state.settle_with(path_fails(&world));
    assert_eq!(state.path_said(), Some(context(SHARE).to_string()));
}

/// What is said of a thing again is said in its notice's place, whether it failed or nobody knows: the list names each by what it
/// is about, and no two by one name.
#[test]
fn two_failures_of_one_thing_are_one_notice() {
    let world = World::new();
    let mut state = world.open("/");
    let no = || refusal(403, "no");
    // Refused and then in doubt, and the other way around, each by the same name and by another.
    let tries = [
        ("a", no()),
        ("a", silence()),
        ("a", no()),
        ("b", silence()),
        ("a", no()),
        ("b", no()),
        ("b", silence()),
        ("a", silence()),
    ];
    for (at, (to, error)) in tries.into_iter().enumerate() {
        let change = Change::RenameContext(context(TOUR), name(to));
        assert_eq!(state.run(Command::Change(change.clone())), Ok(()));
        state.settle_with(|request| {
            let is_it = matches!(request, Request::Change(..));
            is_it.then(|| request.failed(error.clone()))
        });
        let held: Vec<_> = state.notices().iter().map(|(key, _)| key.clone()).collect();
        assert_eq!(held, [NoticeKey::Failed(change)], "try {at}");
    }
}

#[test]
fn a_dismissal_leaves_the_list_open_and_asks_nothing_of_the_focus() {
    use mikoshi_state::focus::{Focus, InNotices};
    let world = World::new();
    let mut state = world.open("/");
    let mut keys = Vec::new();
    for (number, to) in [(TOUR, "a"), (VIEWS, "b")] {
        let change = Change::RenameContext(context(number), name(to));
        assert_eq!(state.run(Command::Change(change.clone())), Ok(()));
        state.settle_with(|request| Some(request.failed(refusal(403, "no"))));
        keys.push(NoticeKey::Failed(change));
    }
    let held: Vec<_> = state.notices().iter().map(|(key, _)| key.clone()).collect();
    assert_eq!(held, keys);
    assert_eq!(state.run(Command::ToggleNotices), Ok(()));
    let first = Focus::Notices(InNotices::Follow(keys[0].clone()));
    assert_eq!(
        state.first_control(),
        Some(first),
        "the list opens on its first"
    );
    state.take();
    assert_eq!(state.run(Command::Dismiss(keys[0].clone())), Ok(()));
    // The focus in it is gone with its control: the UI takes it on, as the page declares.
    assert_eq!(state.take().focus, None);
    assert!(state.shows_notices(), "the list stays open");
}

#[test]
fn what_the_window_and_the_catalog_tell_reaches_through_any_dialog_and_writes_nothing() {
    let world = World::new();
    let mut state = world.open("/");
    world.run(&mut state, Command::ShowHelp);
    assert!(state.dialog().is_some());
    let told = [
        Command::SetWide(false),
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
fn every_event_leaves_by_the_outbox_once_in_order() {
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
    let [Event::Told(told), Event::PickWanted(Pick::Files(picked))] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!((told.as_str(), *picked), ("a.toml: not TOML", target));
    assert_eq!(state.events(), [], "each is handed out once");
}

#[test]
fn each_ask_for_the_focus_is_handed_out_once_in_order() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.run(Command::EditSearch), Ok(()));
    assert_eq!(state.run(Command::LeaveSearch), Ok(()));
    let search = Focus::Header(InHeader::Search);
    let returned = Event::FocusReturned {
        from: search.clone(),
        to: Focus::View(InView::Top),
    };
    assert_eq!(state.events(), [Event::FocusRequested(search), returned]);
    assert_eq!(state.events(), [], "each is handed out once");
}
