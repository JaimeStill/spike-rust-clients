//! Places, dialogs, changes, and notices, as commands and answers move a state through them.

use crate::support;

use std::num::{NonZeroU16, NonZeroU64};

use crate::support::chat::{agent, chat_path, happened, here, message, quiet, said, the_events};
use crate::support::states::run;
use crate::support::{
    ANALYSIS, FAILED, PLAIN, PSYOPS, ROOT, SHARE, TAPES, TOUR, VIEWS, World, ZULU, conditions,
    context, gone, held, item, make, name, refusal, silence, terms,
};
use crate::support::{Frame, told_of};
use mikoshi_domain::contexts::{Contents, Move, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::IngestState;
use mikoshi_domain::search::Conditions;
use mikoshi_domain::time::Zone;
use mikoshi_fixture::store::Held;
use mikoshi_state::command::{Change, Command, Field, Kind, NoticeKey, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InHeader, InPane, InView};
use mikoshi_state::kit::load::Load;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Expected, Gone, Names, Request, Trouble, Wait};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::tree::TreeId;
use mikoshi_state::view::{Lead, View};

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
    let reload = state.place(&reload).kind.click().cloned().unwrap();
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

/// What each link of an analysis's origin says and leads to, in the order they are gone through.
fn leads(state: &State) -> Vec<(Lead, String, String)> {
    let links = state.controls().into_iter().filter_map(|focus| {
        let Focus::View(InView::Origin(lead)) = focus else {
            return None;
        };
        let control = state.control(&focus)?;
        let Some(Ok(Command::Open(to))) = control.kind.click() else {
            panic!("{control:?}");
        };
        Some((lead, control.label, to.to_string()))
    });
    links.collect()
}

#[test]
fn an_analysis_links_to_what_it_came_from_by_name() {
    let world = World::new();
    let path = format!("/contexts/{}/items/{}", context(PSYOPS), item(ANALYSIS));
    let mut state = world.open(&path);
    let home = context(PSYOPS);
    let place = format!("/contexts/{home}");
    let cited = format!("{place}/items/{}", item(PLAIN));
    let expected = |home_named: &str, cited_named: &str| {
        let cited = (cited_named.to_owned(), cited.clone());
        vec![
            (Lead::Context, home_named.to_owned(), place.clone()),
            (
                Lead::Session,
                home.to_string(),
                format!("{place}/chat/{home}"),
            ),
            (Lead::Cited(0, 0), cited.0.clone(), cited.1.clone()),
            (Lead::Cited(0, 1), cited.0, cited.1),
        ]
    };
    assert_eq!(leads(&state), expected("share/psyops", "item 3"));
    // No system prompt is kept of an extraction.
    assert_eq!(state.control(&Focus::View(InView::Prompt)), None);
    assert_eq!(state.check(&Command::TogglePrompt), Err(Refusal::NotThere));

    // The names can't be read, and then what it cites is gone, which isn't the same.
    let start = || {
        State::new(Start {
            location: Location::read(&path),
            ..Start::in_zone(Zone::UTC)
        })
    };
    state = start();
    state.settle_with(|request| match request {
        Request::Names(..) => Some(request.failed(silence())),
        _ => world.answer(request),
    });
    let (home, plain) = (home.to_string(), item(PLAIN).to_string());
    assert_eq!(leads(&state), expected(&home, &plain));
    assert_eq!(state.waits_for(), []);
    let asked = std::cell::Cell::new(0);
    state = start();
    state.settle_with(|request| match request {
        Request::Names(_, contexts, items) => {
            asked.set(asked.get() + 1);
            assert_eq!(
                (contexts.len(), items.len()),
                (1, 1),
                "each is asked for once"
            );
            let gone = Gone {
                contexts: contexts.clone(),
                items: items.clone(),
            };
            let names = Names {
                gone,
                ..Names::default()
            };
            Some(Answer::Names(names))
        }
        _ => world.answer(request),
    });
    let deleted = |id: &str| format!("{id} (deleted)");
    let mut gone = expected(&deleted(&home), &deleted(&plain));
    // A session goes with its context.
    gone[1].1 = deleted(&home);
    assert_eq!(leads(&state), gone);
    assert_eq!(asked.get(), 1);
}

/// What an open origin names is read again as that is renamed or deleted, with the names there were shown until then.
#[test]
fn an_open_origin_follows_what_becomes_of_what_it_names() {
    let world = World::new();
    let (home, target, own) = (context(PSYOPS), context(TOUR), quiet());
    let origin = format!(
        r#"{{"context_id":"{target}","session_id":"{own}","model":"m","instruction":"i","schema":{{}},"citations":[]}}"#
    );
    let places = [home.to_string()];
    let mut held = Held::file(
        &item(50).to_string(),
        "kept",
        "text/markdown",
        b"",
        &[&places[0]],
    );
    held.origin = Some(origin);
    world.store.put(held);
    let mut state = world.open(&format!("/contexts/{home}/items/{}", item(50)));
    let labels =
        |state: &State| -> Vec<String> { leads(state).into_iter().map(|it| it.1).collect() };
    let own = own.to_string();
    assert_eq!(labels(&state), ["tour", &own]);
    let events = the_events(&state);

    world
        .store
        .contexts
        .rename(&target.to_string(), "voyage")
        .unwrap();
    let put = Happening::ContextPut {
        context: target,
        parent: Some(ContextId::ROOT),
        how: Put::Renamed,
    };
    state.hear(&events, happened(put));
    assert_eq!(labels(&state), ["tour", &own], "until it is read");
    world.settle(&mut state);
    assert_eq!(labels(&state), ["voyage", &own]);

    world.store.contexts.remove(&target.to_string());
    state.hear(&events, happened(Happening::ContextDeleted(target)));
    world.settle(&mut state);
    let deleted = |id: &str| format!("{id} (deleted)");
    assert_eq!(
        labels(&state),
        [deleted(&target.to_string()), deleted(&own)]
    );

    // Nothing is read for what it doesn't name.
    state.hear(&events, happened(Happening::ContextDeleted(context(TAPES))));
    let reads = state.waits_for().into_iter();
    let mut reads = reads.filter(|it| matches!(it.request, Request::Item(_)));
    assert_eq!(reads.next(), None);
}

/// A file is said to be in its own contexts, wherever it was opened from, and by what they are called now.
#[test]
fn a_file_is_said_to_be_where_it_is_placed_and_not_where_it_was_opened() {
    let world = World::new();
    let (far, near) = (context(PSYOPS), context(TOUR));
    let places = [far.to_string(), near.to_string()];
    let places: Vec<&str> = places.iter().map(String::as_str).collect();
    let own = item(50);
    let held = Held::file(&own.to_string(), "kept", "text/markdown", b"", &places);
    world.store.put(held);
    let from = |at: ContextId| world.open(&format!("/contexts/{at}/items/{own}"));
    let both = ["share/psyops", "tour"];
    let opened = [ContextId::ROOT, far, near].map(from);
    for state in &opened {
        assert_eq!(state.places_said(), both, "from {:?}", state.path_said());
    }

    let [mut state, ..] = opened;
    let events = the_events(&state);
    let contexts = &world.store.contexts;
    contexts.rename(&near.to_string(), "voyage").unwrap();
    let put = Happening::ContextPut {
        context: near,
        parent: Some(ContextId::ROOT),
        how: Put::Renamed,
    };
    state.hear(&events, happened(put));
    world.settle(&mut state);
    assert_eq!(state.places_said(), ["share/psyops", "voyage"]);
}

/// However many contexts hold a file, the names of 20 are read.
#[test]
fn of_a_file_in_many_contexts_some_are_named_and_the_others_counted() {
    let world = World::new();
    let places: Vec<String> = (100..122).map(|it| context(it).to_string()).collect();
    let places: Vec<&str> = places.iter().map(String::as_str).collect();
    let own = item(50);
    let held = Held::file(&own.to_string(), "kept", "text/markdown", b"", &places);
    world.store.put(held);
    let mut state = State::new(Start {
        location: Location::read(&format!("/contexts/{}/items/{own}", ContextId::ROOT)),
        ..Start::in_zone(Zone::UTC)
    });
    let asked = std::cell::Cell::new(0);
    state.settle_with(|request| {
        if let Request::Names(_, contexts, _) = request {
            asked.set(asked.get() + contexts.len());
        }
        world.answer(request)
    });
    assert_eq!(asked.get(), 20);
    let said = state.places_said();
    assert_eq!((said.len(), said[20].as_str()), (21, "and 2 more"));
}

#[test]
fn a_bound_analysis_leads_to_both_contexts_and_to_what_its_sub_agent_did() {
    let world = World::new();
    let (home, target, own) = (context(PSYOPS), context(TOUR), quiet());
    let origin = format!(
        r#"{{"context_id":"{home}","target_context_id":"{target}","session_id":"{own}","model":"m","instruction":"i","system_prompt":"p","subagent_session_id":"{}","continues":"{}","citations":[]}}"#,
        agent(),
        item(PLAIN)
    );
    let mut held = Held::file(
        &item(50).to_string(),
        "bound",
        "text/markdown",
        b"",
        &[&home.to_string()],
    );
    held.origin = Some(origin);
    world.store.put(held);
    let mut state = world.open(&format!("/contexts/{home}/items/{}", item(50)));
    let chat = format!("/contexts/{home}/chat/{own}");
    let expected = [
        (
            Lead::Context,
            "share/psyops".to_owned(),
            format!("/contexts/{home}"),
        ),
        (
            Lead::Target,
            "tour".to_owned(),
            format!("/contexts/{target}"),
        ),
        (Lead::Session, own.to_string(), chat.clone()),
        (
            Lead::Subagent,
            agent().to_string(),
            format!("{chat}?agent={}", agent()),
        ),
        (
            Lead::Continues,
            "item 3".to_owned(),
            format!("/contexts/{target}/items/{}", item(PLAIN)),
        ),
    ];
    assert_eq!(leads(&state), expected);
    let prompt = Focus::View(InView::Prompt);
    let shows = |state: &State| {
        let View::Item(view) = state.view() else {
            panic!("{:?}", state.view());
        };
        (state.control(&prompt).unwrap().label, view.shows_prompt())
    };
    assert_eq!(shows(&state), ("Show the system prompt".to_owned(), false));
    let toggle = state.place(&prompt).kind.click().cloned().unwrap().unwrap();
    run(&mut state, [toggle]);
    assert_eq!(shows(&state), ("Hide the system prompt".to_owned(), true));
    let (_, _, there) = leads(&state).remove(3);
    world.run(&mut state, Command::Open(Location::read(&there)));
    assert_eq!(said(&state, own, Some(agent())), "survey|surveyed");
}

#[test]
fn a_search_keeps_its_filters_on_the_search_view_and_starts_with_none_elsewhere() {
    let world = World::new();
    let mut state = world.open(&at(SHARE).to_string());
    let field = Focus::Header(InHeader::Search);
    let submit = |state: &State| match state.control(&field).unwrap().kind {
        mikoshi_state::kit::controls::Kind::Field { submit } => submit,
        kind => panic!("{kind:?}"),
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
        assert_eq!(
            root.control(&Focus::View(InView::Begin(task)))
                .unwrap()
                .kind
                .click(),
            Some(&Err(Refusal::Root))
        );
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
        ..Start::in_zone(Zone::UTC)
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
    assert_eq!(state.first_control(), Some(Focus::Dialog(InDialog::Name)));
    let confirm = Focus::Dialog(InDialog::Confirm);
    let offer = |state: &State| state.place(&confirm).kind.click().cloned().unwrap();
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
    let below = world.path(context(TAPES));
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
    assert_eq!(reports[0].to_string(), "T: the name is taken.");
    assert_eq!(state.trouble().as_deref(), Some("T: the name is taken."));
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
    assert_eq!(state.first_control(), Some(Focus::Dialog(InDialog::Top)));
    let confirm = |state: &State| {
        let control = state.control(&Focus::Dialog(InDialog::Confirm)).unwrap();
        (
            control.label,
            control.kind.click().cloned().unwrap().unwrap(),
        )
    };
    let (label, first) = confirm(&state);
    assert_eq!(
        (label.as_str(), &first),
        ("Delete", &Command::Change(delete(SHARE, 0)))
    );
    world.run(&mut state, first);
    let top = Some(Focus::Dialog(InDialog::Top));
    assert_eq!(state.take().focus, top, "a second Enter confirms nothing");
    let (label, second) = confirm(&state);
    assert_eq!(label, "Delete it and its 2 descendants");
    assert_eq!(
        (&second, state.trouble()),
        (&Command::Change(delete(SHARE, 2)), None)
    );
    assert_eq!(state.run(create(PSYOPS, "late")), Err(Refusal::Covered));
    let late = held(context(50), context(PSYOPS), "late");
    world.store.contexts.put(late);
    world.run(&mut state, second);
    assert_eq!(state.told(), ["The context has 3 descendants."]);
    assert_eq!(confirm(&state).0, "Delete it and its 3 descendants");
    let (_, third) = confirm(&state);
    world.run(&mut state, third);
    let taken = state.take();
    assert_eq!(taken.told, ["Deleted share and its 3 descendants."]);
    assert_eq!((state.location(), state.dialog()), (Location::HOME, None));
    // The dialog closed as its change was made, and the UI gives the focus back to its opener, as the web's dialog
    // does; the state asks for nothing.
    assert_eq!(taken.focus, None);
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
    let early = state.dialog().unwrap().command(state.zone());
    assert!(matches!(early, Err(Refusal::Unfinished(_))), "{early:?}");
    world.settle(&mut state);
    let asked = state.removal().map(ToString::to_string);
    let asks = "Delete item 3? It is placed in 1 context, which loses it: share.";
    assert_eq!(asked.as_deref(), Some(asks));
    let delete = state.dialog().unwrap().command(state.zone()).unwrap();
    world.run(&mut state, delete);
    assert_eq!(state.told(), ["Deleted item 3."]);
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
    assert_eq!(control.kind.click(), Some(&Ok(retry(FAILED))));
    world.run(&mut failed, retry(FAILED));
    let events = failed.events();
    assert_eq!(
        told_of(events.clone()),
        ["The ingest of item 1 is pending."]
    );
    let View::Item(view) = failed.view() else {
        panic!("{:?}", failed.view());
    };
    let ingest = &view.detail().shown().unwrap().item.ingest;
    assert_eq!(ingest, &IngestState::Pending);
    // Retry is gone, and the UI takes the focus from it to the view's heading, as the page declares: the state
    // asks for nothing.
    assert_eq!(failed.control(&Focus::View(InView::Retry)), None);
    let asked = events
        .iter()
        .any(|event| matches!(event, Event::FocusRequested(_)));
    assert!(!asked, "{events:?}");
}

/// What the line over the view says, and whether Undo can be used.
fn line(state: &State) -> (Option<String>, bool) {
    let said = state.altered().map(str::to_owned);
    let undo = state.control(&Focus::View(InView::Undo));
    assert_eq!(undo.is_some(), said.is_some());
    let is_offered = undo.is_some_and(|it| it.kind.click().is_some_and(|it| it.is_ok()));
    assert_eq!(is_offered, state.check(&Command::Undo).is_ok());
    (said, is_offered)
}

fn says(said: &str, is_offered: bool) -> (Option<String>, bool) {
    (Some(said.to_owned()), is_offered)
}

#[test]
fn the_last_rename_or_move_is_taken_back_and_no_other() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    assert_eq!(line(&state), (None, false));
    assert_eq!(state.run(Command::Undo), Err(Refusal::NothingToUndo));
    let rename = Change::RenameContext(context(PSYOPS), name("ops"));
    world.run(&mut state, Command::Change(rename.clone()));
    assert_eq!(line(&state), says("Renamed psyops to ops.", true));
    let to = Move {
        parent: context(TOUR),
        name: Some(name("moved")),
    };
    world.run(
        &mut state,
        Command::Change(Change::MoveContext(context(PSYOPS), to)),
    );
    assert_eq!(state.search_prompt(), "Search tour/moved");
    assert_eq!(line(&state), says("Moved moved to tour.", true));
    world.run(&mut state, Command::Undo);
    assert_eq!(state.search_prompt(), "Search share/ops");
    assert_eq!(line(&state), says("Moved ops back to share.", false));
    assert_eq!(state.run(Command::Undo), Err(Refusal::NothingToUndo));
    // One that changes nothing isn't one to take back.
    world.run(&mut state, Command::Change(rename));
    assert_eq!(line(&state), says("Moved ops back to share.", false));
    let back = Change::RenameContext(context(PSYOPS), name("psyops"));
    world.run(&mut state, Command::Change(back));
    world.run(&mut state, Command::Undo);
    assert_eq!(line(&state), says("Renamed back to ops.", false));
}

/// Each of these leaves the line where it stands, so that nothing under it moves, or shows another view.
#[test]
fn an_undo_is_offered_until_something_else_is_done_or_the_person_goes_elsewhere() {
    let made = "Renamed tour to new.";
    let renamed = || {
        let world = World::new();
        let mut state = world.open(&at(TOUR).to_string());
        let rename = Change::RenameContext(context(TOUR), name("new"));
        world.run(&mut state, Command::Change(rename));
        assert_eq!(line(&state), says(made, true));
        (world, state)
    };
    for stays in [
        Command::Reload,
        Command::ToggleNotices,
        Command::Open(at(TOUR)),
    ] {
        let (world, mut state) = renamed();
        world.run(&mut state, stays.clone());
        assert_eq!(line(&state), says(made, true), "{stays:?}");
    }
    for goes in [
        Command::Open(at(SHARE)),
        Command::Open(Location::Sessions(context(TOUR))),
        Command::Open(Location::Signals),
    ] {
        let (world, mut state) = renamed();
        world.run(&mut state, goes.clone());
        assert_eq!(line(&state), (None, false), "{goes:?}");
        world.run(&mut state, Command::Back);
        assert_eq!(line(&state), (None, false), "{goes:?}");
    }
    // It isn't under a dialog.
    let (world, mut state) = renamed();
    assert_eq!(state.run(Command::ShowHelp), Ok(()));
    assert_eq!(state.check(&Command::Undo), Err(Refusal::Covered));
    assert_eq!(state.run(Command::Close), Ok(()));
    assert_eq!(state.check(&Command::Undo), Ok(()));
    let delete = Change::DeleteItem(item(FAILED));
    world.run(&mut state, Command::Change(delete));
    assert_eq!(line(&state), says(made, false));
    assert_eq!(state.run(Command::Undo), Err(Refusal::NothingToUndo));
}

/// A message isn't something to take back, so Undo doesn't go on to what was done before it.
#[test]
fn an_undo_is_offered_no_more_once_a_message_is_sent() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let rename = Change::RenameContext(context(PSYOPS), name("ops"));
    world.run(&mut state, Command::Change(rename));
    assert_eq!(line(&state), says("Renamed psyops to ops.", true));
    let say = Command::Say(here(quiet()), message("go"));
    assert_eq!(state.run(say), Ok(()));
    assert_eq!(line(&state), says("Renamed psyops to ops.", false));
}

/// Nothing is offered of a context that doesn't show: nothing would say what it takes back.
#[test]
fn an_undo_is_offered_in_the_view_of_its_context_alone() {
    let world = World::new();
    let mut state = world.open("/");
    let rename = Change::RenameContext(context(TOUR), name("new"));
    world.run(&mut state, Command::Change(rename));
    assert_eq!(state.told(), ["Renamed tour to new."]);
    assert_eq!(line(&state), (None, false));
}

#[test]
fn an_undo_is_offered_no_more_once_it_is_read_that_someone_else_changed_the_context() {
    for (parent, text) in [(ROOT, "theirs"), (context(ZULU), "new")] {
        let world = World::new();
        let mut state = world.open(&at(TOUR).to_string());
        let rename = Change::RenameContext(context(TOUR), name("new"));
        world.run(&mut state, Command::Change(rename));
        world.store.contexts.put(held(context(TOUR), parent, text));
        world.run(&mut state, Command::Reload);
        let said = "Someone else has changed new since.";
        assert_eq!(line(&state), says(said, false));
        assert!(state.altered_may_say().iter().any(|it| it == said));
    }
}

/// What it would take back stays said beside why it wasn't, for as long as it is offered.
#[test]
fn an_undo_that_is_refused_is_dropped_and_one_with_no_answer_is_kept() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    let rename = Change::RenameContext(context(PSYOPS), name("ops"));
    world.run(&mut state, Command::Change(rename));
    assert_eq!(state.told(), ["Renamed psyops to ops."]);
    assert_eq!(state.run(Command::Undo), Ok(()));
    state.settle_with(|request| Some(request.failed(silence())));
    let (said, is_offered) = line(&state);
    let said = said.unwrap();
    assert!(is_offered);
    let (did, why) = said.split_at("Renamed psyops to ops. ".len());
    assert_eq!(did, "Renamed psyops to ops. ");
    assert!(why.contains("may have been done"), "{why}");
    assert_eq!(state.told(), [said], "once");
    assert_eq!(state.run(Command::Undo), Ok(()));
    state.settle_with(|request| Some(request.failed(gone())));
    let gone = "ops is gone: it was deleted.";
    assert_eq!(line(&state), says(gone, false));
    assert_eq!(state.told(), [gone], "once");
    assert!(state.notices().is_empty(), "the line says it");
}

/// Each time the line comes to say something, by the person's own act or by itself, that is told, once.
#[test]
fn what_the_line_comes_to_say_is_told_once() {
    let renamed = || {
        let world = World::new();
        let mut state = world.open(&at(TOUR).to_string());
        let rename = Change::RenameContext(context(TOUR), name("new"));
        world.run(&mut state, Command::Change(rename));
        assert_eq!(state.told(), ["Renamed tour to new."]);
        (world, state)
    };
    let (world, mut state) = renamed();
    world.run(&mut state, Command::Undo);
    assert_eq!(state.told(), ["Renamed back to tour."]);
    world.run(&mut state, Command::Reload);
    assert_eq!(state.told(), [""; 0]);
    let changed = "Someone else has changed new since.";
    // Read by itself, and found as it is to be taken back.
    for is_read in [true, false] {
        let (world, mut state) = renamed();
        let theirs = held(context(TOUR), ROOT, "theirs");
        world.store.contexts.put(theirs);
        if is_read {
            world.run(&mut state, Command::Reload);
        } else {
            world.run(&mut state, Command::Undo);
        }
        assert_eq!(line(&state), says(changed, false), "{is_read}");
        assert_eq!(state.told(), [changed], "{is_read}");
        world.run(&mut state, Command::Reload);
        assert_eq!(state.told(), [""; 0], "{is_read}");
    }
}

/// What is read then is the person's own undo and nobody else's change, whether or not the doubt of it is still there to say so.
#[test]
fn an_undo_without_an_answer_that_was_done_is_nobody_else_s() {
    // The notice of it may be gone by then, and with it all that is known of the undo.
    for is_dismissed in [false, true] {
        let world = World::new();
        let mut state = world.open(&at(TOUR).to_string());
        let rename = Change::RenameContext(context(TOUR), name("new"));
        world.run(&mut state, Command::Change(rename));
        let is_change = |wait: &Wait| matches!(wait.request, Request::Change(..));
        let is_way = |wait: &Wait| matches!(wait.request, Request::Path(it) if it == context(TOUR));
        assert_eq!(state.run(Command::Undo), Ok(()));
        let undo = state.waits_for().into_iter().find(is_change).unwrap();
        world.answer(&undo.request).unwrap();
        state.answer(&undo, undo.request.failed(silence()));
        assert!(line(&state).1);
        if is_dismissed {
            let keys = state.notices().iter().map(|(key, _)| key.clone());
            for key in keys.collect::<Vec<_>>() {
                assert_eq!(state.run(Command::Dismiss(key)), Ok(()));
            }
        }
        _ = state.told();
        if state.waits_for().iter().all(|it| !is_way(it)) {
            assert_eq!(state.run(Command::Reload), Ok(()));
        }
        let way = state.waits_for().into_iter().find(is_way).unwrap();
        state.answer(&way, world.answer(&way.request).unwrap());
        let back = "Renamed back to tour.";
        assert_eq!(line(&state), says(back, false), "{is_dismissed}");
        world.settle(&mut state);
        assert_eq!(line(&state), says(back, false), "{is_dismissed}");
        assert_eq!(state.told(), [back], "{is_dismissed}");
        assert!(state.notices().is_empty());
    }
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
    // The UI gives the focus back to the opener as the dialog closes: the state asks for nothing.
    assert_eq!(state.take().focus, None);
    state.settle_with(|request| Some(request.failed(gone())));
    let gone = "share is gone: it was deleted.";
    assert_eq!(state.told(), [gone]);
    let Command::Change(change) = create(SHARE, "alpha") else {
        unreachable!();
    };
    let key = NoticeKey::Failed(change);
    let notice = state.notices().get(&key).unwrap();
    assert_eq!((notice.text.as_str(), &notice.to), (gone, &at(SHARE)));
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
    let asked = state.removal().map(ToString::to_string);
    let asks = "Delete share? It has 2 descendants, which the delete removes too.";
    assert_eq!(asked.as_deref(), Some(asks));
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
    assert_eq!(state.run(Command::ToggleContexts), Ok(()));
    // What had the focus in the pane is gone: the UI takes it from there, as the page declares.
    assert_eq!(state.take().focus, None);
    state.set_wide(false);
    assert!(!state.shows_contexts());
    assert_eq!(state.run(Command::ToggleContexts), Ok(()));
    let row = Focus::Pane(InPane::Row(mikoshi_state::tree::RowKey::Context(ROOT)));
    assert_eq!(state.first_control(), Some(row));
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
        ..Start::in_zone(Zone::UTC)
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
    let used = state.place(&signals).kind;
    assert_eq!(used.click(), Some(&Err(Refusal::Covered)));
    let own = state.control(&signals).unwrap().kind;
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
    let mut state = State::new(Start::in_zone(Zone::UTC));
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
    let mut state = world.open(&at(TOUR).to_string());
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
    let told = "Renamed tour to new. The work for it ended early, so it may have been done.";
    assert_eq!(reports[0], told);
    let notices: Vec<&str> = state.notices().iter().map(|(_, it)| &*it.text).collect();
    // It is read by then.
    let read = "Renaming new: No answer came, but it is called new, so it wasn't renamed. You can try again.";
    assert_eq!(notices, [read]);
    assert_eq!(state.check(&Command::Undo), Ok(()));
    let read = Request::Path(ROOT).died();
    let Answer::Path(Err(error)) = read else {
        panic!("{read:?}");
    };
    assert_eq!(error.to_string(), "The work for it ended early.");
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
        let mut state = world.open(&at(TOUR).to_string());
        let rename = Change::RenameContext(context(TOUR), name("new"));
        world.run(&mut state, Command::Change(rename));
        assert_eq!(state.run(Command::Undo), Ok(()));
        let wait = state.waits_for().remove(0);
        let Request::Change(_, Some(Expected::Left(left))) = &wait.request else {
            panic!("{wait:?}");
        };
        assert_eq!(left.name(), &name("new"));
        state.answer(&wait, Answer::Change(Err(trouble.clone())));
        assert_eq!(state.check(&Command::Undo).is_ok(), is_kept, "{trouble:?}");
        let theirs = "Someone else has changed new since.";
        let said = match &trouble {
            Trouble::Changed { .. } => theirs.to_owned(),
            // Who tries again sees what they do.
            trouble if is_kept => format!("Renamed tour to new. {trouble}"),
            trouble => trouble.to_string(),
        };
        assert_eq!(line(&state), says(&said, is_kept));
        // What may have been done has a notice until it is known.
        let is_open = matches!(trouble, Trouble::Unsure(_));
        assert_eq!(state.notices().is_empty(), !is_open, "{trouble:?}");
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
        let theirs = held(context(PSYOPS), context(parent), text);
        world.store.contexts.put(theirs);
        let parent = Some(context(parent));
        let now = make(context(PSYOPS), parent, text, Contents::Explicit);
        state.answer(&wait, Answer::Change(Err(Trouble::Changed { now })));
        world.settle(&mut state);
        assert_eq!(state.search_prompt(), shown);
        let tree = state.tree(TreeId::Side).unwrap();
        assert_eq!(tree.parent(context(PSYOPS)), parent);
        assert_eq!(tree.names(context(PSYOPS)).unwrap().last().unwrap(), text);
        assert_eq!(state.notices().len(), 1);
    }
}

/// An undo whose answer was lost, and that was done, is one that was done: there is no other to take back.
#[test]
fn an_undo_that_was_done_though_its_answer_was_lost_is_done() {
    let world = World::new();
    let mut state = world.open(&at(TOUR).to_string());
    for to in ["one", "two"] {
        let rename = Change::RenameContext(context(TOUR), name(to));
        world.run(&mut state, Command::Change(rename));
    }
    assert_eq!(state.run(Command::Undo), Ok(()));
    let sent = state.waits_for().into_iter();
    let mut sent = sent.filter(|it| matches!(it.request, Request::Change(..)));
    let sent = sent.next_back().unwrap();
    world.answer(&sent.request).unwrap();
    state.answer(&sent, sent.request.failed(silence()));
    world.settle(&mut state);
    assert_eq!(state.search_prompt(), "Search one");
    assert_eq!(line(&state), says("Renamed back to one.", false));
}

/// Nobody asked to go where the answer to a delete leads, once its dialog is closed.
/// As a click on the tab or the tree row that is current does.
#[test]
fn what_is_typed_in_the_search_stays_as_a_person_opens_the_place_that_shows() {
    let world = World::new();
    let searched = format!("{}/search?q=a", at(SHARE));
    for path in [at(SHARE).to_string(), searched, "/signals".to_owned()] {
        let mut state = world.open(&path);
        let typed = Command::Write(Field::Search, "half a".to_owned());
        assert_eq!(state.run(typed), Ok(()));
        assert_eq!(state.run(Command::Open(Location::read(&path))), Ok(()));
        assert_eq!(state.query(), "half a", "{path}");
        assert_eq!(state.run(Command::Open(at(TAPES))), Ok(()));
        assert_eq!(state.query(), "", "{path}: it was typed there");
    }
}

#[test]
fn what_is_typed_in_the_search_stays_as_the_answer_to_a_delete_shows_another_view() {
    let paths = [
        (at(PSYOPS).to_string(), Task::DeleteContext),
        (crate::support::states::of_item(ANALYSIS), Task::DeleteItem),
    ];
    for (path, task) in paths {
        let world = World::new();
        let mut state = world.open(&path);
        assert_eq!(
            world.store.contexts.delete(&context(TAPES).to_string(), 0),
            Ok(())
        );
        world.run(&mut state, Command::Begin(task));
        let button = state.control(&Focus::Dialog(InDialog::Confirm)).unwrap();
        let delete = button.kind.click().unwrap().clone().unwrap();
        assert_eq!(state.run(delete), Ok(()));
        assert_eq!(state.run(Command::Close), Ok(()));
        let typed = Command::Write(Field::Search, "half a".to_owned());
        assert_eq!(state.run(typed), Ok(()));
        world.settle(&mut state);
        assert_ne!(state.location(), Location::read(&path));
        assert_eq!(state.query(), "half a", "{path}");
    }
}
