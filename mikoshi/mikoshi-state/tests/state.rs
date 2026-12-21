//! Places, dialogs, changes, and notices, as commands and answers move a state through them.

#[cfg(test)]
mod support;

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_domain::contexts::{Contents, Move, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::items::IngestState;
use mikoshi_domain::search::Conditions;
use mikoshi_state::command::{Change, Command, Field, Kind, NoticeKey, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InHeader, InPane, InView};
use mikoshi_state::kit::load::Load;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request, Trouble, Wait};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::tree::TreeId;
use mikoshi_state::view::View;
use support::{Frame, told_of};
use support::{
    ANALYSIS, FAILED, PLAIN, PSYOPS, ROOT, SHARE, TAPES, TOUR, VIEWS, World, ZULU, conditions,
    context, gone, item, make, name, refusal, silence, terms,
};

fn at(number: u32) -> Location {
    Location::Context(context(number))
}

fn search(number: u32, query: &str, conditions: Conditions) -> Location {
    Location::Search {
        context: context(number),
        terms: terms(query, conditions),
    }
}

fn create(parent: u32, text: &str) -> Command {
    Command::Change(Change::CreateContext(NewContext {
        parent: context(parent),
        name: name(text),
        filter: None,
    }))
}

fn delete(number: u32, descendants: u64) -> Change {
    Change::DeleteContext {
        context: context(number),
        descendants,
    }
}

#[test]
fn back_and_forward_bring_back_each_place_and_the_selection_with_it() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.run(Command::Back), Err(Refusal::NowhereToGo));
    assert_eq!(state.run(Command::Forward), Err(Refusal::NowhereToGo));
    let places = [
        at(SHARE),
        search(SHARE, "tape", Conditions::default()),
        search(SHARE, "tape", conditions(&[("route[eq]", "audio")])),
        Location::Item {
            context: context(PSYOPS),
            item: item(PLAIN),
        },
        Location::read("/nowhere"),
    ];
    for place in &places {
        world.run(&mut state, Command::Open(place.clone()));
        assert_eq!(state.location(), *place);
    }
    assert_eq!(state.selected(), context(PSYOPS));
    for place in places.iter().rev().skip(1) {
        world.run(&mut state, Command::Back);
        assert_eq!(state.location(), *place);
        assert_eq!(Some(state.selected()), place.context());
    }
    assert_eq!(state.query(), "");
    world.run(&mut state, Command::Forward);
    assert_eq!(
        (state.location(), state.query()),
        (places[1].clone(), "tape")
    );
    world.run(&mut state, Command::Open(at(TOUR)));
    assert_eq!(state.run(Command::Forward), Err(Refusal::NowhereToGo));
}

#[test]
fn the_location_alone_sets_the_selection_and_the_signals_keep_the_last() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    world.run(&mut state, Command::Open(Location::Signals));
    assert_eq!(state.selected(), context(PSYOPS));
    assert_eq!(state.search_prompt(), "Search share/psyops");
    world.run(&mut state, Command::Expand(TreeId::Side, context(PSYOPS)));
    assert_eq!(state.selected(), context(PSYOPS));
    assert_eq!(world.open("/signals").selected(), ROOT);
}

#[test]
fn a_view_shows_what_it_has_while_it_reads_and_a_failed_read_can_be_tried_again() {
    let world = World::new();
    let mut state = world.open("/");
    let items = |state: &State| match state.view() {
        View::Context(view) => view.covered().shown().map(|it| it.page.items.len()),
        _ => None,
    };
    let page = |number| Command::ShowPage(NonZeroU64::new(number).unwrap());
    assert_eq!(state.run(page(1)), Err(Refusal::NotThere));
    assert_eq!(state.run(page(2)), Ok(()));
    assert_eq!((items(&state), state.waits_for().len()), (Some(2), 1));
    world.settle(&mut state);
    assert_eq!(items(&state), Some(1));
    assert_eq!(state.run(page(3)), Err(Refusal::NotThere));
    let size = NonZeroU16::new(50).unwrap();
    assert_eq!(state.run(Command::ShowPageSize(size)), Ok(()));
    state.settle_with(|request| Some(request.failed(silence())));
    assert_eq!(items(&state), None);
    let reload = Focus::View(InView::Reload);
    let reload = state.place(&reload).role.click().cloned().unwrap();
    world.run(&mut state, reload.unwrap());
    let View::Context(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    let covered = view.covered().shown().unwrap();
    assert_eq!((covered.page.size, covered.number()), (50, NonZeroU64::MIN));
}

#[test]
fn an_answer_to_what_is_no_longer_asked_changes_nothing() {
    let world = World::new();
    let mut state = world.open("/");
    let mut late = Vec::new();
    for place in [
        at(SHARE),
        search(SHARE, "one", Conditions::default()),
        search(SHARE, "two", Conditions::default()),
        Location::Item {
            context: context(SHARE),
            item: item(ANALYSIS),
        },
        at(TOUR),
    ] {
        assert_eq!(state.run(Command::Open(place)), Ok(()));
        let asked = state.waits_for();
        late.extend(asked);
    }
    let wanted = state.waits_for();
    let before = state.clone();
    for late in late {
        if !wanted.contains(&late) {
            state.answer(&late, late.request.failed(gone()));
            assert_eq!(state, before, "{late:?}");
        }
    }
    world.settle(&mut state);
    assert_eq!(state.location(), at(TOUR));
    assert!(matches!(state.path(), Load::Ready(_)));
}

#[test]
fn a_late_search_never_replaces_the_newer_one() {
    let world = World::new();
    let mut state = world.open("/");
    let ask = |state: &mut State, query| {
        let to = search(SHARE, query, Conditions::default());
        assert_eq!(state.run(Command::Open(to)), Ok(()));
        state.waits_for()
    };
    let first = ask(&mut state, "one");
    ask(&mut state, "two");
    let is_search = |wait: &Wait| matches!(wait.request, Request::Search(_));
    let late = first.into_iter().find(is_search).unwrap();
    for _ in 0..2 {
        let before = state.clone();
        world.give(&mut state, &late);
        assert_eq!(state, before);
        world.settle(&mut state);
    }
}

#[test]
fn an_analysis_links_to_what_it_came_from_by_name() {
    let world = World::new();
    let path = format!("/contexts/{}/items/{}", context(PSYOPS), item(ANALYSIS));
    let mut state = world.open(&path);
    let label = |state: &State, index| {
        let control = state.control(&Focus::View(InView::Origin(index)));
        control.map(|control| control.label)
    };
    assert_eq!(label(&state, 0).as_deref(), Some("share/psyops"));
    assert_eq!(label(&state, 1).as_deref(), Some("item 3"));
    assert_eq!(label(&state, 2), None);
    state = State::new(Start {
        location: Location::read(&path),
        ..Start::default()
    });
    state.settle_with(|request| match request {
        Request::Names(..) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    assert_eq!(label(&state, 1), Some(item(PLAIN).to_string()));
    assert_eq!(state.waits_for(), []);
}

#[test]
fn a_search_keeps_its_filters_on_the_search_view_and_starts_with_none_elsewhere() {
    let world = World::new();
    let mut state = world.open(&at(SHARE).to_string());
    let field = Focus::Header(InHeader::Search);
    let submit = |state: &State| match state.control(&field).unwrap().role {
        mikoshi_state::kit::router::Role::Field { submit } => submit,
        role => panic!("{role:?}"),
    };
    assert!(matches!(submit(&state), Err(Refusal::Unfinished(_))));
    world.run(&mut state, Command::Write(Field::Search, "  ".into()));
    assert!(matches!(submit(&state), Err(Refusal::Unfinished(_))));
    world.run(&mut state, Command::Write(Field::Search, " ghost ".into()));
    let plain = search(SHARE, "ghost", Conditions::default());
    assert_eq!(submit(&state), Ok(Command::Open(plain)));
    let audio = conditions(&[("route[eq]", "audio")]);
    world.run(&mut state, Command::Open(search(SHARE, "a", audio.clone())));
    world.run(&mut state, Command::Write(Field::Search, "b".into()));
    let kept = search(SHARE, "b", audio);
    assert_eq!(submit(&state), Ok(Command::Open(kept)));
}

#[test]
fn every_task_says_why_it_cannot_begin() {
    let world = World::new();
    let begin = |task| Command::Begin(task);
    let root = world.open("/");
    assert_eq!(root.check(&begin(Task::CreateContext)), Ok(()));
    for task in [Task::RenameContext, Task::MoveContext, Task::DeleteContext] {
        assert_eq!(root.check(&begin(task)), Err(Refusal::Root));
        assert_eq!(root.control(&Focus::Pane(InPane::Begin(task))), None);
    }
    for task in [Task::DeleteItem, Task::FilterSearch] {
        assert_eq!(root.check(&begin(task)), Err(Refusal::NotThere));
    }
    let query = world.open(&at(VIEWS).to_string());
    assert_eq!(
        query.check(&begin(Task::CreateContext)),
        Err(Refusal::HoldsNone)
    );
    assert_eq!(query.check(&create(VIEWS, "a")), Err(Refusal::HoldsNone));
    assert_eq!(query.check(&begin(Task::RenameContext)), Ok(()));
    let unread = State::new(Start {
        location: at(SHARE),
        ..Start::default()
    });
    assert_eq!(
        unread.check(&begin(Task::MoveContext)),
        Err(Refusal::NotRead)
    );
    let mut asking = world.open(&at(SHARE).to_string());
    assert_eq!(asking.run(Command::ShowHelp), Ok(()));
    assert_eq!(
        asking.check(&begin(Task::MoveContext)),
        Err(Refusal::Covered)
    );
    let before = asking.clone();
    assert_eq!(asking.run(begin(Task::MoveContext)), Err(Refusal::Covered));
    assert_eq!(asking, before);
}

#[test]
fn a_context_is_made_from_its_dialog_and_opens() {
    let world = World::new();
    let mut state = world.open(&at(SHARE).to_string());
    assert_eq!(state.run(Command::Begin(Task::CreateContext)), Ok(()));
    assert_eq!(state.focus_moved(), Some(Focus::Dialog(InDialog::Name)));
    let confirm = Focus::Dialog(InDialog::Confirm);
    let offer = |state: &State| state.place(&confirm).role.click().cloned().unwrap();
    assert!(matches!(offer(&state), Err(Refusal::Unfinished(_))));
    world.run(&mut state, Command::Write(Field::Name, "alpha".into()));
    let made = offer(&state).unwrap();
    assert_eq!(made, create(SHARE, "alpha"));
    assert_eq!(state.run(made), Ok(()));
    assert_eq!(offer(&state), Err(Refusal::Busy));
    let held = Command::Write(Field::Name, "beta".into());
    assert_eq!(state.run(held), Err(Refusal::Busy));
    world.settle(&mut state);
    assert_eq!(state.told(), ["Created alpha."]);
    assert_eq!(state.dialog(), None);
    assert_eq!(state.search_prompt(), "Search share/alpha");
    world.run(&mut state, Command::Back);
    assert_eq!(state.location(), at(SHARE));
}

#[test]
fn the_same_commands_need_no_dialog() {
    let world = World::new();
    let mut state = world.open("/");
    world.run(&mut state, create(TOUR, "new"));
    assert_eq!(state.told(), ["Created new."]);
    assert_eq!(state.search_prompt(), "Search tour/new");
    let to = Move {
        parent: context(ZULU),
        name: None,
    };
    let moving = Command::Change(Change::MoveContext(context(PSYOPS), to));
    world.run(&mut state, moving);
    assert_eq!(state.told(), ["Moved psyops."]);
    let below = world.path(context(TAPES)).unwrap();
    let names: Vec<&str> = below.names().map(|name| name.as_str()).collect();
    assert_eq!(names, ["zulu", "psyops", "tapes"]);
    for (change, refusal) in [
        (Change::RenameContext(ROOT, name("a")), Refusal::Root),
        (
            Change::DeleteContext {
                context: ROOT,
                descendants: 9,
            },
            Refusal::Root,
        ),
    ] {
        assert_eq!(state.run(Command::Change(change)), Err(refusal));
    }
}

#[test]
fn a_refusal_shows_in_its_dialog_which_stays_open_with_what_was_filled_in() {
    let world = World::new();
    let mut state = world.open(&at(SHARE).to_string());
    assert_eq!(state.run(Command::Begin(Task::RenameContext)), Ok(()));
    assert_eq!(state.dialog().unwrap().text(Field::Name), Some("share"));
    assert_eq!(
        state.run(Command::Write(Field::Name, "tour".into())),
        Ok(())
    );
    let rename = state.dialog().unwrap().command(state.zone()).unwrap();
    assert_eq!(state.run(rename.clone()), Ok(()));
    let taken = refusal(409, "the name is taken");
    state.settle_with(|request| Some(request.failed(taken.clone())));
    let reports = state.told();
    assert_eq!(reports[0].to_string(), "the name is taken");
    assert_eq!(state.trouble().as_deref(), Some("the name is taken"));
    assert_eq!(state.dialog().unwrap().text(Field::Name), Some("tour"));
    assert!(state.notices().is_empty());
    assert_eq!(state.run(rename), Ok(()));
    assert_eq!(state.trouble(), None);
    state.settle_with(|request| Some(request.failed(silence())));
    let trouble = state.trouble().unwrap();
    assert!(
        trouble.starts_with("No answer came, so it may have been done"),
        "{trouble}"
    );
}

#[test]
fn a_delete_asks_with_the_count_and_is_sent_again_with_it() {
    let world = World::new();
    let mut state = world.open(&at(SHARE).to_string());
    assert_eq!(state.run(Command::Begin(Task::DeleteContext)), Ok(()));
    assert_eq!(state.focus_moved(), Some(Focus::Dialog(InDialog::Top)));
    let confirm = |state: &State| {
        let control = state.control(&Focus::Dialog(InDialog::Confirm)).unwrap();
        (
            control.label,
            control.role.click().cloned().unwrap().unwrap(),
        )
    };
    let (label, first) = confirm(&state);
    assert_eq!(
        (label.as_str(), &first),
        ("Delete", &Command::Change(delete(SHARE, 0)))
    );
    state.focus_is(Focus::Dialog(InDialog::Confirm));
    world.run(&mut state, first);
    let top = Some(Focus::Dialog(InDialog::Top));
    assert_eq!(state.focus_moved(), top, "a second Enter confirms nothing");
    let (label, second) = confirm(&state);
    assert_eq!(label, "Delete it and its 2 descendants");
    assert_eq!(
        (&second, state.trouble()),
        (&Command::Change(delete(SHARE, 2)), None)
    );
    assert_eq!(state.run(create(PSYOPS, "late")), Err(Refusal::Covered));
    let late = make(
        context(50),
        Some(context(PSYOPS)),
        "late",
        Contents::Explicit,
    );
    world.contexts.borrow_mut().push(late);
    world.run(&mut state, second);
    assert_eq!(state.told(), ["the context has 3 descendants"]);
    assert_eq!(confirm(&state).0, "Delete it and its 3 descendants");
    let (_, third) = confirm(&state);
    world.run(&mut state, third);
    assert_eq!(state.told(), ["Deleted the context."]);
    assert_eq!((state.location(), state.dialog()), (Location::HOME, None));
    assert_eq!(state.focus(), &Focus::View(InView::Top));
}

#[test]
fn a_deleted_context_is_not_behind_the_person() {
    let world = World::new();
    let mut state = world.open("/");
    world.run(&mut state, Command::Open(at(TOUR)));
    world.run(&mut state, Command::Change(delete(TOUR, 0)));
    assert_eq!(state.location(), Location::HOME);
    world.run(&mut state, Command::Back);
    assert_eq!(state.location(), Location::HOME);
    world.run(&mut state, Command::Open(at(ZULU)));
    world.run(&mut state, Command::Change(delete(SHARE, 2)));
    assert_eq!(state.location(), at(ZULU));
}

#[test]
fn an_item_is_deleted_and_its_place_taken_by_its_context() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    let place = Location::Item {
        context: context(PSYOPS),
        item: item(PLAIN),
    };
    world.run(&mut state, Command::Open(place));
    assert_eq!(state.run(Command::Begin(Task::DeleteItem)), Ok(()));
    let Some(Dialog::DeleteItem {
        name, placements, ..
    }) = state.dialog()
    else {
        panic!("{:?}", state.dialog());
    };
    assert_eq!((name.as_str(), *placements), ("item 3", 1));
    let delete = state.dialog().unwrap().command(state.zone()).unwrap();
    world.run(&mut state, delete);
    assert_eq!(state.told(), ["Deleted the item."]);
    assert_eq!(state.location(), at(PSYOPS));
    assert_eq!(state.run(Command::Forward), Err(Refusal::NowhereToGo));
}

#[test]
fn only_an_ingest_that_ended_unfinished_is_retried() {
    let world = World::new();
    let open = |number| {
        let item = item(number);
        world.open(&format!("/contexts/{}/items/{item}", context(PSYOPS)))
    };
    let retry = |number| Command::Change(Change::RetryIngest(item(number)));
    let plain = open(PLAIN);
    assert_eq!(plain.check(&retry(PLAIN)), Err(Refusal::NotRetryable));
    assert_eq!(plain.control(&Focus::View(InView::Retry)), None);
    let mut failed = open(FAILED);
    let control = failed.control(&Focus::View(InView::Retry)).unwrap();
    assert_eq!(control.role.click(), Some(&Ok(retry(FAILED))));
    failed.focus_is(Focus::View(InView::Retry));
    world.run(&mut failed, retry(FAILED));
    let events = failed.events();
    assert_eq!(told_of(events.clone()), ["The ingest is pending."]);
    let View::Item(view) = failed.view() else {
        panic!("{:?}", failed.view());
    };
    let ingest = &view.detail().shown().unwrap().item.ingest;
    assert_eq!(ingest, &IngestState::Pending);
    assert_eq!(
        events.last(),
        Some(&Event::FocusMoved(Focus::View(InView::Top)))
    );
}

#[test]
fn a_rename_and_a_move_are_taken_back_the_last_first() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    assert_eq!(state.run(Command::Undo), Err(Refusal::NothingToUndo));
    let rename = Change::RenameContext(context(PSYOPS), name("ops"));
    world.run(&mut state, Command::Change(rename.clone()));
    let to = Move {
        parent: context(ZULU),
        name: Some(name("moved")),
    };
    world.run(
        &mut state,
        Command::Change(Change::MoveContext(context(PSYOPS), to)),
    );
    assert_eq!(state.search_prompt(), "Search zulu/moved");
    world.run(&mut state, Command::Undo);
    assert_eq!(state.search_prompt(), "Search share/ops");
    world.run(&mut state, Command::Undo);
    assert_eq!(state.search_prompt(), "Search share/psyops");
    assert_eq!(state.run(Command::Undo), Err(Refusal::NothingToUndo));
    world.run(&mut state, Command::Change(rename.clone()));
    world.run(&mut state, Command::Change(rename));
    world.run(&mut state, Command::Undo);
    assert_eq!(state.run(Command::Undo), Err(Refusal::NothingToUndo));
}

#[test]
fn an_undo_that_is_refused_is_dropped_and_one_with_no_answer_is_kept() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    let rename = Change::RenameContext(context(PSYOPS), name("ops"));
    world.run(&mut state, Command::Change(rename));
    for (error, after) in [(silence(), Ok(())), (gone(), Err(Refusal::NothingToUndo))] {
        assert_eq!(state.run(Command::Undo), Ok(()));
        state.settle_with(|request| Some(request.failed(error.clone())));
        assert_eq!(state.check(&Command::Undo), after);
    }
    assert_eq!(state.notices().len(), 1);
}

#[test]
fn a_closed_dialog_still_learns_of_its_change_and_moves_nobody() {
    let world = World::new();
    let send = |state: &mut State| {
        assert_eq!(state.run(Command::Begin(Task::CreateContext)), Ok(()));
        assert_eq!(
            state.run(Command::Write(Field::Name, "alpha".into())),
            Ok(())
        );
        assert_eq!(state.run(create(SHARE, "alpha")), Ok(()));
        assert_eq!(state.run(Command::Close), Ok(()));
    };
    let mut state = world.open(&at(SHARE).to_string());
    send(&mut state);
    let opener = Focus::Pane(InPane::Begin(Task::CreateContext));
    assert_eq!(state.focus_moved(), Some(opener));
    state.settle_with(|request| Some(request.failed(gone())));
    assert_eq!(state.told(), ["gone"]);
    let Command::Change(change) = create(SHARE, "alpha") else {
        unreachable!();
    };
    let key = NoticeKey::Failed(change);
    let notice = state.notices().get(&key).unwrap();
    assert_eq!((notice.text.as_str(), &notice.to), ("gone", &at(SHARE)));
    send(&mut state);
    world.settle(&mut state);
    assert_eq!(state.told(), ["Created alpha."]);
    assert_eq!(state.location(), at(SHARE));
    assert!(state.notices().is_empty(), "what worked clears its notice");
}

#[test]
fn a_notice_is_followed_and_dismissed() {
    let world = World::new();
    let mut state = world.open("/");
    let change = delete(TOUR, 0);
    assert_eq!(state.run(Command::Change(change.clone())), Ok(()));
    state.settle_with(|request| Some(request.failed(refusal(403, "no"))));
    let bell = state.control(&Focus::Header(InHeader::Notices)).unwrap();
    assert_eq!(bell.label, "Notices, 1");
    assert_eq!(state.run(Command::ToggleNotices), Ok(()));
    world.run(&mut state, Command::Open(at(TOUR)));
    assert!(!state.shows_notices());
    let dismiss = Command::Dismiss(NoticeKey::Failed(change));
    assert_eq!(state.run(dismiss.clone()), Ok(()));
    assert_eq!(state.run(dismiss), Err(Refusal::NotThere));
}

#[test]
fn a_delete_with_no_dialog_opens_one_that_asks() {
    let world = World::new();
    let mut state = world.open("/");
    let deep = delete(SHARE, 0);
    let error = Error::Unconfirmed { descendants: 2 };
    world.run(&mut state, Command::Change(deep.clone()));
    assert_eq!(state.told(), [error.to_string()]);
    let Some(Dialog::DeleteContext {
        context: asked,
        descendants,
    }) = state.dialog()
    else {
        panic!("{:?}", state.dialog());
    };
    assert_eq!((asked.to_string().as_str(), *descendants), ("share", 2));
    assert_eq!(state.run(Command::Close), Ok(()));
    assert_eq!(state.run(Command::Change(deep)), Ok(()));
    assert_eq!(state.run(Command::ShowHelp), Ok(()));
    world.settle(&mut state);
    assert_eq!(state.dialog(), Some(&Dialog::Help));
    assert_eq!(state.notices().len(), 1);
}

#[test]
fn the_side_pane_is_beside_the_view_or_a_drawer_over_it() {
    let world = World::new();
    let mut state = world.open("/");
    assert!(state.shows_contexts() && !state.has_drawer());
    state.focus_is(Focus::Pane(InPane::Begin(Task::CreateContext)));
    assert_eq!(state.run(Command::ToggleContexts), Ok(()));
    assert_eq!(state.focus_moved(), Some(Focus::View(InView::Top)));
    state.set_wide(false);
    assert!(!state.shows_contexts());
    assert_eq!(state.run(Command::ToggleContexts), Ok(()));
    let row = Focus::Pane(InPane::Row(mikoshi_state::tree::RowKey::Context(ROOT)));
    assert_eq!(state.focus_moved(), Some(row));
    world.run(&mut state, Command::Open(at(TOUR)));
    assert!(!state.shows_contexts(), "going somewhere closes the drawer");
    state.set_wide(true);
    assert!(!state.shows_contexts(), "it was hidden there");
}

#[test]
fn a_move_picks_its_target_in_a_tree_of_its_own() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    let side = support::drawn(&state);
    world.run(&mut state, Command::Begin(Task::MoveContext));
    let confirm = |state: &State| state.dialog().unwrap().command(state.zone());
    assert!(matches!(confirm(&state), Err(Refusal::Unfinished(_))));
    let target = TreeId::Target;
    world.run(&mut state, Command::ReadMore(target, ROOT));
    assert_eq!(support::drawn(&state), side);
    world.run(&mut state, Command::ChooseParent(context(ZULU)));
    assert_eq!(state.marked(target), Some(context(ZULU)));
    let to = Move {
        parent: context(ZULU),
        name: None,
    };
    let moving = Command::Change(Change::MoveContext(context(PSYOPS), to));
    assert_eq!(confirm(&state), Ok(moving.clone()));
    world.run(&mut state, moving);
    assert_eq!(
        (state.dialog(), state.search_prompt().as_str()),
        (None, "Search zulu/psyops")
    );
}

#[test]
fn a_kind_is_chosen_without_losing_the_filter() {
    let world = World::new();
    let mut state = world.open("/");
    world.run(&mut state, Command::Begin(Task::CreateContext));
    world.run(&mut state, Command::ChooseKind(Kind::Query));
    world.run(
        &mut state,
        Command::Write(Field::Condition(0), "audio".into()),
    );
    world.run(&mut state, Command::ChooseKind(Kind::Explicit));
    let write = Command::Write(Field::Condition(0), "video".into());
    assert_eq!(state.run(write), Err(Refusal::NotThere));
    world.run(&mut state, Command::ChooseKind(Kind::Query));
    let text = state.dialog().unwrap().text(Field::Condition(0));
    assert_eq!(text, Some("audio"));
}

#[test]
fn the_focus_the_state_asked_for_outlasts_an_old_report() {
    let world = World::new();
    let mut state = world.open("/");
    let was = Focus::Header(InHeader::Help);
    state.focus_is(was.clone());
    assert_eq!(state.run(Command::EditSearch), Ok(()));
    state.focus_is(was.clone());
    let asked = Focus::Header(InHeader::Search);
    assert_eq!(state.focus(), &asked);
    assert_eq!(state.focus_moved(), Some(asked));
    assert_eq!(state.focus_moved(), None);
    state.focus_is(was.clone());
    assert_eq!(state.focus(), &was);
}

#[test]
fn an_answer_for_another_change_is_not_this_ones() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(state.run(create(TOUR, "a")), Ok(()));
    let mut other = state.waits_for().remove(0);
    other.request = Request::Change(delete(TOUR, 0), None);
    state.answer(&other, other.request.failed(gone()));
    assert_eq!(state.told(), [""; 0]);
    assert!(state.sending().is_some());
}

#[test]
fn a_command_given_under_a_dialog_is_refused_like_the_controls_it_covers() {
    let world = World::new();
    let mut state = world.open(&at(SHARE).to_string());
    assert_eq!(state.run(Command::Begin(Task::RenameContext)), Ok(()));
    let before = state.clone();
    for command in [
        Command::Open(at(TOUR)),
        Command::Back,
        Command::Reload,
        Command::Undo,
        Command::EditSearch,
        Command::ToggleNotices,
        Command::ToggleContexts,
        Command::Write(Field::Search, "a".into()),
        Command::Expand(TreeId::Side, context(SHARE)),
        create(TOUR, "a"),
    ] {
        assert_eq!(state.run(command), Err(Refusal::Covered));
        assert_eq!(state, before);
    }
    let own = state.dialog().unwrap().command(state.zone()).unwrap();
    assert_eq!(state.check(&own), Ok(()));
    assert_eq!(state.run(Command::Close), Ok(()));
    assert_eq!(state.check(&Command::Open(at(TOUR))), Ok(()));
}

#[test]
fn nothing_opens_under_the_drawer() {
    let mut state = World::new().open_as(Start {
        is_wide: false,
        ..Start::default()
    });
    assert_eq!(state.run(Command::ToggleContexts), Ok(()));
    for command in [
        Command::ToggleNotices,
        Command::ShowHelp,
        Command::EditSearch,
        Command::Open(Location::Signals),
    ] {
        assert_eq!(state.run(command), Err(Refusal::Covered));
    }
    let signals = Focus::Header(InHeader::Signals);
    let used = state.place(&signals).role;
    assert_eq!(used.click(), Some(&Err(Refusal::Covered)));
    let own = state.control(&signals).unwrap().role;
    assert_eq!(own.click(), Some(&Ok(Command::Open(Location::Signals))));
    assert!(state.covers(&signals));
    assert_eq!(state.run(Command::Begin(Task::CreateContext)), Ok(()));
}

#[test]
fn a_read_sent_before_a_change_does_not_answer_after_it() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    assert_eq!(state.run(Command::Reload), Ok(()));
    let early = state.waits_for();
    let stale: Vec<_> = early.iter().map(|it| world.answer(&it.request)).collect();
    let rename = Change::RenameContext(context(PSYOPS), name("new"));
    assert_eq!(state.run(Command::Change(rename)), Ok(()));
    assert_eq!(state.waits_for()[1..], early, "sending disturbs no read");
    let change = state.waits_for().remove(0);
    world.give(&mut state, &change);
    for (wait, answer) in early.iter().zip(stale) {
        state.answer(wait, answer.unwrap());
    }
    assert_eq!(state.waits_for().len(), early.len());
    world.settle(&mut state);
    assert_eq!(state.search_prompt(), "Search share/new");
    assert!(support::drawn(&state).contains(&"    +new".to_owned()));
}

#[test]
fn a_reload_is_not_answered_by_a_read_already_on_its_way() {
    let world = World::new();
    let mut state = State::default();
    let early = state.waits_for();
    assert_eq!(state.run(Command::Reload), Ok(()));
    let before = state.clone();
    for wait in &early {
        world.give(&mut state, wait);
    }
    assert_eq!(state, before);
    world.settle(&mut state);
}

#[test]
fn a_change_whose_work_died_may_have_been_done_and_can_still_be_taken_back() {
    let world = World::new();
    let mut state = world.open("/");
    let rename = Change::RenameContext(context(TOUR), name("new"));
    world.run(&mut state, Command::Change(rename));
    assert_eq!(state.told(), ["Renamed tour to new."]);
    assert_eq!(state.run(Command::Undo), Ok(()));
    let died = |request: &Request| match request {
        Request::Change(..) => Some(request.died()),
        _ => world.answer(request),
    };
    state.settle_with(died);
    let reports = state.told();
    let told = "The work for it ended early, so it may have been done.";
    assert_eq!(reports[0].to_string(), told);
    let notices: Vec<&str> = state.notices().iter().map(|(_, it)| &*it.text).collect();
    assert_eq!(notices, [told]);
    assert_eq!(state.check(&Command::Undo), Ok(()));
    let read = Request::Path(ROOT).died();
    let Answer::Path(Err(error)) = read else {
        panic!("{read:?}");
    };
    assert_eq!(
        error.to_string(),
        "network error: the work ended before its answer"
    );
}

#[test]
fn an_undo_is_kept_only_while_it_may_still_be_done() {
    let theirs = make(context(TOUR), Some(ROOT), "theirs", Contents::Explicit);
    for (trouble, is_kept) in [
        (Trouble::NotSent(silence()), true),
        (Trouble::Unsure(refusal(503, "busy")), true),
        (Trouble::Failed(refusal(503, "busy")), true),
        (Trouble::Failed(refusal(409, "taken")), false),
        (Trouble::Changed { now: theirs }, false),
    ] {
        let world = World::new();
        let mut state = world.open("/");
        let rename = Change::RenameContext(context(TOUR), name("new"));
        world.run(&mut state, Command::Change(rename));
        assert_eq!(state.run(Command::Undo), Ok(()));
        let wait = state.waits_for().remove(0);
        let Request::Change(_, Some(left)) = &wait.request else {
            panic!("{wait:?}");
        };
        assert_eq!(left.name(), &name("new"));
        state.answer(&wait, Answer::Change(Err(trouble.clone())));
        assert_eq!(state.check(&Command::Undo).is_ok(), is_kept, "{trouble:?}");
    }
}

#[test]
fn what_someone_else_changed_shows_as_they_left_it() {
    let to = Move {
        parent: context(ZULU),
        name: None,
    };
    let rename = Change::RenameContext(context(PSYOPS), name("mine"));
    for (change, parent, text, shown) in [
        (rename, SHARE, "theirs", "Search share/theirs"),
        (
            Change::MoveContext(context(PSYOPS), to),
            TOUR,
            "psyops",
            "Search tour/psyops",
        ),
    ] {
        let world = World::new();
        let mut state = world.open(&at(PSYOPS).to_string());
        assert_eq!(state.run(Command::Change(change)), Ok(()));
        let wait = state.waits_for().remove(0);
        let parent = Some(context(parent));
        let now = make(context(PSYOPS), parent, text, Contents::Explicit);
        let mut contexts = world.contexts.borrow_mut();
        contexts.retain(|it| it.id() != context(PSYOPS));
        contexts.push(now.clone());
        drop(contexts);
        state.answer(&wait, Answer::Change(Err(Trouble::Changed { now })));
        world.settle(&mut state);
        assert_eq!(state.search_prompt(), shown);
        let tree = state.tree(TreeId::Side).unwrap();
        assert_eq!(tree.parent(context(PSYOPS)), parent);
        assert_eq!(tree.names(context(PSYOPS)).unwrap().last().unwrap(), text);
        assert_eq!(state.notices().len(), 1);
    }
}
