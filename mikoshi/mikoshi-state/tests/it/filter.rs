//! Conditions while a person edits them, in the Filters dialog and for a new query context.

use crate::support;

use crate::support::Frame;
use crate::support::{SHARE, World, conditions, context, terms};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Op;
use mikoshi_domain::search::REPEATED;
use mikoshi_domain::time::Zone;
use mikoshi_state::command::{Change, Command, Field, FilterEdit, Kind, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InFilter};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Pace, Request, Wait};
use mikoshi_state::state::{Start, State};

fn edit(state: &mut State, edit: FilterEdit) {
    assert_eq!(state.run(Command::EditFilter(edit)), Ok(()));
}

fn write(state: &mut State, index: usize, text: &str) {
    let write = Command::Write(Field::Condition(index), text.to_owned());
    assert_eq!(state.run(write), Ok(()));
}

fn begin(state: &mut State, task: Task) {
    assert_eq!(state.run(Command::Begin(task)), Ok(()));
}

#[test]
fn filters_are_edited_from_the_search_and_applied_as_a_new_place() {
    let world = World::new();
    let path = format!("/contexts/{}/search?q=tape&route[eq]=audio", context(SHARE));
    let mut state = world.open(&path);
    let before = state.location();
    begin(&mut state, Task::FilterSearch);
    let first = Focus::Dialog(InDialog::Filter(InFilter::Field(0)));
    assert_eq!(state.first_control(), Some(first));
    edit(&mut state, FilterEdit::Add);
    edit(&mut state, FilterEdit::Field(1, "duration".into()));
    edit(&mut state, FilterEdit::Op(1, Op::Ge));
    write(&mut state, 1, "60");
    let confirm = Focus::Dialog(InDialog::Confirm);
    let apply = state
        .place(&confirm)
        .kind
        .click()
        .cloned()
        .unwrap()
        .unwrap();
    let narrowed = Location::Search {
        context: context(SHARE),
        terms: terms(
            "tape",
            conditions(&[("route[eq]", "audio"), ("duration[ge]", "60")]),
        ),
    };
    assert_eq!(apply, Command::Open(narrowed.clone()));
    world.run(&mut state, apply);
    assert_eq!((state.location(), state.dialog()), (narrowed, None));
    world.run(&mut state, Command::Back);
    assert_eq!(state.location(), before);
}

#[test]
fn what_is_unfinished_is_marked_and_cannot_be_applied() {
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{}/search", context(SHARE)));
    begin(&mut state, Task::FilterSearch);
    let add = Focus::Dialog(InDialog::Filter(InFilter::Add));
    assert_eq!(state.first_control(), Some(add));
    for _ in 0..3 {
        edit(&mut state, FilterEdit::Add);
        assert!(state.take().focus.is_some());
    }
    edit(&mut state, FilterEdit::Field(1, "kind".into()));
    edit(&mut state, FilterEdit::Field(2, "created_at".into()));
    write(&mut state, 2, "yesterday");
    let problems = |state: &State| {
        let filter = state.dialog().unwrap().filter().unwrap();
        let problems = filter.problems(&Zone::UTC).into_iter();
        problems.map(|(index, _)| index).collect::<Vec<_>>()
    };
    let confirm = |state: &State| {
        let place = state.place(&Focus::Dialog(InDialog::Confirm));
        place.kind.click().cloned().unwrap()
    };
    assert_eq!(problems(&state), [1, 2]);
    assert!(
        matches!(confirm(&state), Err(Refusal::Unfinished(text)) if text == "Kind needs a value.")
    );
    edit(&mut state, FilterEdit::Field(2, "kind".into()));
    edit(&mut state, FilterEdit::Op(2, Op::Eq));
    // That it repeats another is said at once, though neither has a value; that it has none, once it was left.
    let said = |state: &State, index| state.problem(Field::Condition(index));
    assert_eq!(said(&state, 2).as_deref(), Some(REPEATED));
    assert_eq!((said(&state, 1), problems(&state)), (None, vec![1, 2]));
    write(&mut state, 1, "pdf");
    write(&mut state, 2, "ogg");
    assert_eq!(problems(&state), [2]);
    edit(&mut state, FilterEdit::Op(2, Op::In));
    assert_eq!(problems(&state), [0; 0]);
    assert!(confirm(&state).is_ok());
}

#[test]
fn a_time_is_shown_and_typed_in_the_persons_own_zone() {
    let world = World::new();
    let path = format!(
        "/contexts/{}/search?q=a&created_at[ge]=2026-07-01T04:00:00Z",
        context(SHARE)
    );
    let mut state = world.open_as(Start {
        location: Location::read(&path),
        zone: Zone::named("America/New_York"),
        ..Start::in_zone(Zone::UTC)
    });
    begin(&mut state, Task::FilterSearch);
    let dialog = state.dialog().unwrap();
    assert_eq!(dialog.text(Field::Condition(0)), Some("2026-07-01 00:00"));
    write(&mut state, 0, "2026-07-01T12:30");
    let zone = state.zone().clone();
    let Ok(Command::Open(applied)) = state.dialog().unwrap().command(&zone) else {
        panic!("{:?}", state.dialog());
    };
    let params = [("created_at[ge]", "2026-07-01T16:30:00Z")];
    let expected = terms("a", conditions(&params));
    assert!(matches!(applied, Location::Search { terms, .. } if terms == expected));
}

#[test]
fn words_are_picked_and_a_change_of_field_keeps_only_what_fits() {
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{}/search", context(SHARE)));
    begin(&mut state, Task::FilterSearch);
    edit(&mut state, FilterEdit::Add);
    let now = |state: &State| {
        let filter = state.dialog().unwrap().filter().unwrap();
        let draft = &filter.drafts()[0];
        (draft.field().name, draft.op(), draft.text().to_owned())
    };
    assert_eq!(now(&state), ("type", Op::Eq, "file".into()));
    edit(&mut state, FilterEdit::Op(0, Op::In));
    edit(&mut state, FilterEdit::Toggle(0, "analysis".into()));
    assert_eq!(now(&state), ("type", Op::In, "file,analysis".into()));
    edit(&mut state, FilterEdit::Toggle(0, "file".into()));
    edit(&mut state, FilterEdit::Field(0, "source".into()));
    assert_eq!(now(&state), ("source", Op::In, String::new()));
    edit(&mut state, FilterEdit::Toggle(0, "vision".into()));
    edit(&mut state, FilterEdit::Field(0, "created_at".into()));
    assert_eq!(now(&state), ("created_at", Op::Gt, String::new()));
    for refused in [
        FilterEdit::Op(0, Op::Like),
        FilterEdit::Field(0, "volume".into()),
        FilterEdit::Toggle(0, "file".into()),
        FilterEdit::Remove(1),
    ] {
        let edit = Command::EditFilter(refused);
        assert_eq!(state.run(edit), Err(Refusal::NotThere));
    }
    edit(&mut state, FilterEdit::Remove(0));
    assert_eq!(state.dialog().unwrap().filter().unwrap().drafts(), []);
}

#[test]
fn the_conditions_the_service_refused_are_marked_until_they_change() {
    let world = World::new();
    let refuse = |request: &Request| {
        let error = Error::Conditions {
            refused: vec![1],
            detail: "no such kind".to_owned(),
        };
        match request {
            Request::Search(_) | Request::Change(..) => Some(request.failed(error)),
            _ => world.answer(request),
        }
    };
    let marks = |state: &State| {
        let filter = state.dialog().unwrap().filter().unwrap();
        let marks = filter.drafts().iter().map(|draft| draft.is_refused());
        marks.collect::<Vec<_>>()
    };
    let path = "/search?q=a&route[eq]=b&kind[eq]=c";
    let path = format!("/contexts/{}{path}", context(SHARE));
    let mut state = State::new(Start {
        location: Location::read(&path),
        ..Start::in_zone(Zone::UTC)
    });
    state.settle_with(refuse);
    begin(&mut state, Task::FilterSearch);
    assert_eq!(marks(&state), [false, true]);
    write(&mut state, 1, "d");
    assert_eq!(marks(&state), [false, false]);

    let mut state = world.open("/");
    begin(&mut state, Task::CreateContext);
    assert_eq!(state.run(Command::ChooseKind(Kind::Query)), Ok(()));
    let write_name = Command::Write(Field::Name, "q".into());
    assert_eq!(state.run(write_name), Ok(()));
    write(&mut state, 0, "audio");
    edit(&mut state, FilterEdit::Add);
    write(&mut state, 1, "video");
    let zone = state.zone().clone();
    let create = state.dialog().unwrap().command(&zone).unwrap();
    assert!(matches!(&create, Command::Change(Change::CreateContext(new)) if new.filter.is_some()));
    assert_eq!(state.run(create), Ok(()));
    let held = Command::Write(Field::Condition(1), "x".into());
    assert_eq!(state.run(held), Err(Refusal::Busy));
    state.settle_with(refuse);
    assert_eq!(state.told().len(), 1);
    assert_eq!(marks(&state), [false, true]);
    assert_eq!(
        state.trouble().as_deref(),
        Some("The server refused condition 2 (filter[1]). No such kind.")
    );
    // The next one has its place then, and a press on its button means that.
    let remove = Command::EditFilter(FilterEdit::Remove(0));
    let at = Focus::Dialog(InDialog::Filter(InFilter::Remove(0)));
    let before = state.meaning(&at, &remove);
    edit(&mut state, FilterEdit::Remove(0));
    assert_ne!(state.meaning(&at, &remove), before);
    assert_eq!(marks(&state), [true]);
    let last = Command::EditFilter(FilterEdit::Remove(0));
    assert_eq!(state.run(last), Err(Refusal::OnlyCondition));
    let gone = Command::EditFilter(FilterEdit::Remove(1));
    assert_eq!(state.run(gone), Err(Refusal::NotThere));
    let why = Refusal::OnlyCondition.to_string();
    assert!(why.contains("this is the only one"), "{why}");
    let control = state.control(&at).unwrap();
    let offer = control.kind.click().cloned().unwrap();
    assert_eq!(offer, Err(Refusal::OnlyCondition), "its button says so too");
    let Some(Dialog::CreateContext { name, .. }) = state.dialog() else {
        panic!("{:?}", state.dialog());
    };
    assert_eq!(name, "q");
    let late = Request::Change(
        Change::CreateContext(mikoshi_domain::contexts::NewContext {
            parent: context(SHARE),
            name: support::name("late"),
            filter: None,
        }),
        None,
    );
    let late = Wait {
        turn: 0,
        request: late,
        pace: Pace::Now,
    };
    let answer = late.request.failed(support::silence());
    state.answer(&late, answer);
    assert_eq!(state.told(), [""; 0]);
}
