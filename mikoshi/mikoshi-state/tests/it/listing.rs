//! A layout whose list stays while something from it is open: moving down it opens one thing after the other, and the list is the
//! one place that a person was at.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::num::NonZeroU64;

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::events::Happening;
use mikoshi_domain::id::SessionId;
use mikoshi_state::area::Areas;
use mikoshi_state::command::{Address, Change, Command, Field, ListRow, NoticeKey, Refusal, Task};
use mikoshi_state::details::Fit;
use mikoshi_state::focus::{Focus, InHeader, InView, Part};
use mikoshi_state::kit::controls::{Key, Kind};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Wait};
use mikoshi_state::state::State;
use mikoshi_state::view::View;

use crate::support::chat::{
    calls, chat_path, ended, happened, hear, here, is_active, message, number, plain, posts, quiet,
    run_all, the_events, waiting,
};
use crate::support::files::{content, save};
use crate::support::states::{at, of_item, run};
use crate::support::{
    ANALYSIS, FAILED, Frame, PLAIN, PSYOPS, ROOT, SHARE, TOUR, World, context, detail, gone, item,
    name,
};

fn row(number: u32) -> ListRow {
    ListRow::Item(item(number))
}

fn look(row: ListRow) -> Command {
    Command::Look(row)
}

fn stay() -> Command {
    Command::SetAreas(Areas::List, Focus::Elsewhere)
}

fn part(focus: Focus) -> Command {
    Command::SetAreas(Areas::Tabs, focus)
}

fn chats() -> String {
    format!("{}/chat", at(PSYOPS))
}

/// A world whose list of all chats begins with the one that waits and the quiet one.
fn world() -> World {
    let world = World::new();
    is_active(&world, waiting(), "2026-12-28T12:00:00Z");
    is_active(&world, quiet(), "2026-12-28T11:00:00Z");
    world
}

/// The list at `path`, which stays, come to from the root.
fn list_at(world: &World, path: &str) -> State {
    let mut state = world.open("/");
    let go = Command::Open(Location::read(path));
    run_all(world, &mut state, [stay(), go]);
    world.settle(&mut state);
    state.take();
    state
}

/// What shows: the list beside the view by its step, and the view.
fn shown(state: &State) -> (Option<u64>, String) {
    (state.list_step(), state.view_place().to_string())
}

/// What the state asks the service for.
fn asked(state: &State) -> Vec<Request> {
    let waits = state.waits_for().into_iter().map(|it| it.request);
    waits
        .filter(|it| !matches!(it, Request::Place(_)))
        .collect()
}

/// The read of this item that is under way.
fn read_of(state: &State, number: u32) -> Wait {
    let mut waits = state.waits_for().into_iter();
    let own = |it: &Wait| it.request == Request::Item(item(number));
    waits.find(own).unwrap()
}

/// The rows of the list, with what a click and Enter do at each.
fn rows(state: &State) -> Vec<(ListRow, Command, Command)> {
    let order = state.order_in(Part::List).into_iter();
    let rows = order.filter_map(|it| match state.place(&it).kind {
        Kind::Row { activate, acts, .. } => {
            let clicked = activate.unwrap().unwrap();
            let [(Key::Enter, entered)] = &acts[..] else {
                panic!("{acts:?}");
            };
            let Command::Look(row) = clicked else {
                panic!("{clicked:?}");
            };
            Some((row, clicked, entered.clone().unwrap()))
        }
        _ => None,
    });
    rows.collect()
}

/// In each kind of list a click looks at a row's thing beside the list and Enter goes into it, and with room for one part both
/// follow a link, as in every other layout.
#[test]
fn each_row_of_every_list_opens_beside_it_and_the_list_stays_as_it_is() {
    let world = world();
    let search = format!("{}/search?q=ghost", at(SHARE));
    let lists = [
        (at(PSYOPS), 2),
        (search, 1),
        (chats(), 2),
        ("/chats".to_owned(), 2),
    ];
    for (path, count) in lists {
        let mut state = list_at(&world, &path);
        let (list, step) = (state.view().clone(), state.step());
        assert_eq!(state.list(), None, "{path}: nothing from it is open");
        let rows = rows(&state);
        assert_eq!(rows.len(), count, "{path}");
        for (row, clicked, entered) in &rows {
            assert_eq!(*entered, Command::GoInto(*row));
            world.run(&mut state, clicked.clone());
            assert_eq!(state.list(), Some(&list), "{path}");
            assert_eq!(state.row_open(), Some(*row), "{path}");
            assert_eq!(state.list_step(), Some(step), "{path}: scrolled as it was");
            assert!(state.steps().any(|it| it == step), "{path}");
            assert_ne!(state.step(), step, "{path}");
            assert_eq!(self::rows(&state), rows, "{path}");
            // Each control is of one of the two.
            let here = state.order_in(Part::View);
            assert!(here.contains(&Focus::View(InView::Top)), "{path}");
            let tabs = [InView::Context, InView::Chat, InView::Undo];
            assert!(
                tabs.iter()
                    .all(|it| !here.contains(&Focus::View(it.clone())))
            );
            let taken = state.take();
            assert_eq!(taken.focus, None, "{path}");
            // Of what opens beside the list nothing is told but what the row doesn't say: that a call waits, which one of all
            // chats does.
            let is_told = path == chats() && *row == ListRow::Chat(waiting());
            assert_eq!(
                taken.told.len(),
                usize::from(is_told),
                "{path}: {:?}",
                taken.told
            );
        }
        run(&mut state, [part(Focus::List(InView::Top))]);
        assert_eq!(state.order_in(Part::List), [], "{path}");
        let links = state.order_in(Part::View).into_iter();
        let links = links.filter(|it| match it {
            Focus::View(InView::Item(_) | InView::Match(..) | InView::Session(_)) => {
                matches!(state.place(it).kind, Kind::Link(Ok(_)))
            }
            _ => false,
        });
        assert_eq!(links.count(), count, "{path}");
    }
}

/// A row that is left before its thing was read takes that read with it, and what comes of it late changes nothing. A person who
/// saves a file to their disk has that go on.
#[test]
fn what_is_left_before_it_was_read_is_dropped() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    run(&mut state, [look(row(FAILED))]);
    let first = read_of(&state, FAILED);
    run(&mut state, [look(row(ANALYSIS))]);
    assert_eq!(asked(&state), [Request::Item(item(ANALYSIS))]);
    let before = state.clone();
    world.give(&mut state, &first);
    assert_eq!(state, before);

    // The same of what is in it, and of its stages.
    world.settle(&mut state);
    let held = Box::new(detail(item(ANALYSIS)).item);
    run(&mut state, [Command::Save(held, "a".into())]);
    let saving = save(&state).unwrap();
    let coming = content(&state).unwrap();
    hear(&mut state, &coming, [Heard::Read(5)]);
    world.run(&mut state, look(row(FAILED)));
    let listens = state.listens();
    assert!(!listens.contains(&coming));
    assert!(listens.contains(&saving));
    let before = state.clone();
    state.hear(&coming, Heard::Failed(gone()));
    assert_eq!(state, before);
}

/// Going down a list is no way that a person went: one step back they are where they were before the list, and one forward at
/// the last that they looked at. A link in what is open is a step of its own.
#[test]
fn the_list_with_what_is_open_from_it_is_one_step() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    let step = Some(state.step());
    let looks = [ANALYSIS, FAILED, ANALYSIS].map(|it| look(row(it)));
    run_all(&world, &mut state, looks);
    let last = (step, of_item(ANALYSIS));
    assert_eq!(shown(&state), last);
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), (None, Location::HOME.to_string()));
    assert_eq!(state.check(&Command::Back), Err(Refusal::NowhereToGo));
    world.run(&mut state, Command::Forward);
    assert_eq!(shown(&state), last);
    assert_eq!(state.check(&Command::Forward), Err(Refusal::NowhereToGo));

    // The analysis leads to the item it cites, seen from the same context, and to that context itself.
    let View::Item(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    let to = Location::read(&format!("{}/items/{}", at(PSYOPS), item(PLAIN)));
    let mut leads = view.leads().into_iter().map(|it| it.1);
    let cited = leads.find(|it| *it == to).unwrap();
    world.run(&mut state, Command::Open(cited.clone()));
    assert_eq!(shown(&state), (step, cited.to_string()));
    world.run(&mut state, look(row(FAILED)));
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), last);
    world.run(&mut state, Command::Open(Location::read(&at(PSYOPS))));
    assert_eq!(shown(&state), (None, at(PSYOPS)), "nothing is open from it");
    assert_eq!(Some(state.step()), step);
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), last);
}

/// Enter goes into what is open, and opens it first where it isn't. What a person comes back to by its row is as they left it.
#[test]
fn a_row_that_is_open_is_gone_into_and_not_read_again() {
    let world = world();
    let into = Some(Focus::View(InView::Top));
    let mut state = list_at(&world, &at(PSYOPS));
    world.run(&mut state, Command::GoInto(row(FAILED)));
    assert_eq!(state.row_open(), Some(row(FAILED)));
    assert_eq!(state.take().focus, into);
    let before = state.clone();
    run(&mut state, [look(row(FAILED))]);
    assert_eq!(state, before);
    run(&mut state, [Command::GoInto(row(FAILED))]);
    assert_eq!((state.waits_for(), state.take().focus), (vec![], into));

    // The side of a sub-agent is still that of the row's chat.
    let mut state = list_at(&world, "/chats");
    run_all(&world, &mut state, [look(ListRow::Chat(quiet()))]);
    let side = format!(
        "{}?agent={}",
        chat_path(quiet()),
        crate::support::chat::agent()
    );
    world.run(&mut state, Command::Open(Location::read(&side)));
    world.run(&mut state, look(ListRow::Chat(quiet())));
    assert_eq!(state.view_place().to_string(), side);
}

/// Only a layout that has the place for it opens something beside a list, only from a row that is there, and never under what is
/// open over the page: that stays, with what a person wrote there.
#[test]
fn a_row_that_is_not_there_opens_nothing() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    for other in [row(99), row(PLAIN), ListRow::Chat(quiet())] {
        assert_eq!(state.check(&look(other)), Err(Refusal::NotThere));
        let into = Command::GoInto(other);
        assert_eq!(state.check(&into), Err(Refusal::NotThere));
    }
    let named = Command::Write(Field::Name, "new".to_owned());
    run(&mut state, [Command::Begin(Task::CreateContext), named]);
    let before = state.clone();
    assert_eq!(state.run(look(row(FAILED))), Err(Refusal::Covered));
    assert_eq!(state, before);
    for areas in [Areas::Tabs, Areas::OneAtATime, Areas::Both] {
        let mut state = world.open(&at(PSYOPS));
        run(&mut state, [Command::SetAreas(areas, Focus::Elsewhere)]);
        assert_eq!(state.check(&look(row(FAILED))), Err(Refusal::NotThere));
    }
}

/// With room for one of the two, what a person is in stays. The list is a step behind what was opened from it, at its page and
/// place, and is taken back from there: however often the window changes no step is doubled or lost, those ahead included.
#[test]
fn as_the_window_narrows_and_widens_the_list_is_a_step_behind_and_is_taken_back() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    let step = state.step();
    run_all(
        &world,
        &mut state,
        [
            look(row(ANALYSIS)),
            Command::Open(Location::read(&at(TOUR))),
            Command::Back,
        ],
    );
    let list = state.list().cloned();
    let open = (Some(step), of_item(ANALYSIS));
    assert_eq!(shown(&state), open);
    let back = |mut state: State| {
        let mut all = Vec::new();
        while state.check(&Command::Back).is_ok() {
            world.run(&mut state, Command::Back);
            all.push(shown(&state));
        }
        all
    };
    let forward = |mut state: State| {
        world.run(&mut state, Command::Forward);
        assert_eq!(state.check(&Command::Forward), Err(Refusal::NowhereToGo));
        shown(&state)
    };
    let home = (None, Location::HOME.to_string());
    let after = (None, at(TOUR));
    let opened = state.step();
    for round in 0..4 {
        for focus in [Focus::View(InView::Top), Focus::Elsewhere] {
            state.take();
            world.run(&mut state, part(focus.clone()));
            assert_eq!(shown(&state), (None, of_item(ANALYSIS)), "{round}");
            assert_eq!(state.step(), opened);
            assert_eq!(back(state.clone()), [(None, at(PSYOPS)), home.clone()]);
            assert_eq!(forward(state.clone()), after);
            let mut behind = state.clone();
            run(&mut behind, [Command::Back]);
            assert_eq!(behind.step(), step, "scrolled as it was");
            world.settle(&mut behind);
            assert_eq!(Some(behind.view()), list.as_ref());
            world.run(&mut state, stay());
            assert_eq!(state.take().focus, None, "it is where it was");
            assert_eq!(shown(&state), open, "{round}");
            assert_eq!(state.list(), list.as_ref());
            assert_eq!(back(state.clone()), std::slice::from_ref(&home), "{round}");
            assert_eq!(forward(state.clone()), after);
        }
    }
}

/// A person in the list has that alone as the window narrows, at the control that they were at, with what was open one step ahead,
/// before all that was ahead already. As it widens that is open again, unless they went from it or elsewhere themselves.
#[test]
fn what_was_open_beside_the_list_is_open_again_as_the_window_widens() {
    let world = world();
    let lists = [
        (at(PSYOPS), row(ANALYSIS), InView::Item(item(ANALYSIS))),
        (
            "/chats".to_owned(),
            ListRow::Chat(quiet()),
            InView::Session(quiet()),
        ),
        (
            chats(),
            ListRow::Chat(waiting()),
            InView::Session(waiting()),
        ),
    ];
    for (path, own, control) in lists {
        let mut state = list_at(&world, &path);
        let step = state.step();
        let elsewhere = Command::Open(Location::read(&at(TOUR)));
        run_all(
            &world,
            &mut state,
            [look(own), elsewhere.clone(), Command::Back],
        );
        let open = shown(&state);
        let (opened, list) = (state.step(), state.list().cloned());
        assert_eq!(open.0, Some(step), "{path}");
        let widen = Command::SetAreas(Areas::List, Focus::View(control.clone()));
        let narrow = part(Focus::List(control.clone()));
        for _ in 0..3 {
            state.take();
            world.run(&mut state, narrow.clone());
            assert_eq!(state.take().focus, Some(Focus::View(control.clone())));
            assert_eq!((shown(&state), state.step()), ((None, path.clone()), step));
            assert_eq!(Some(state.view()), list.as_ref());

            // Each step is there once, both ways.
            let mut goes = state.clone();
            for there in [open.1.clone(), at(TOUR)] {
                world.run(&mut goes, Command::Forward);
                assert_eq!(shown(&goes), (None, there));
            }
            assert_eq!(goes.check(&Command::Forward), Err(Refusal::NowhereToGo));
            for there in [&open.1, &path, "/"] {
                world.run(&mut goes, Command::Back);
                assert_eq!(goes.view_place(), Location::read(there));
            }
            assert_eq!(goes.check(&Command::Back), Err(Refusal::NowhereToGo));
            // Gone forward to from the list, it has that behind it once, and Back leaves both as there is room again.
            let mut wide = state.clone();
            for _ in 0..2 {
                let there = [Command::Forward, stay(), part(Focus::Elsewhere), stay()];
                run_all(&world, &mut wide, there);
                assert_eq!(shown(&wide), open, "{path}");
                world.run(&mut wide, Command::Back);
                assert_eq!(shown(&wide), (None, "/".to_owned()), "{path}");
                run_all(&world, &mut wide, [Command::Forward, narrow.clone()]);
            }

            world.run(&mut state, widen.clone());
            assert_eq!(state.take().focus, Some(Focus::List(control.clone())));
            assert_eq!((shown(&state), state.step()), (open.clone(), opened));
            assert_eq!(state.list(), list.as_ref());
        }
        // They went back from it, or on to something else.
        run_all(&world, &mut state, [narrow]);
        let mut back = state.clone();
        run_all(
            &world,
            &mut back,
            [Command::Forward, Command::Back, widen.clone()],
        );
        assert_eq!(shown(&back), (None, path.clone()));
        run_all(&world, &mut state, [elsewhere, Command::Back, widen]);
        assert_eq!(shown(&state), (None, path.clone()));
    }
}

/// What was gone through with room for one part, as every layout has it, is gone back through with room for both, and the other
/// way round.
#[test]
fn a_way_that_was_gone_in_one_layout_leads_back_in_the_other() {
    let world = world();
    let to = |path: &str| Command::Open(Location::read(path));
    let mut state = world.open("/");
    let ways = [to(&at(PSYOPS)), to(&of_item(FAILED)), to("/signals")];
    run_all(&world, &mut state, ways);
    run_all(&world, &mut state, [stay(), Command::Back]);
    assert!(state.list_step().is_some());
    assert_eq!(state.view_place().to_string(), of_item(FAILED));
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), (None, Location::HOME.to_string()));
    run_all(&world, &mut state, [Command::Forward, to("/signals")]);

    run_all(&world, &mut state, [part(Focus::Elsewhere), Command::Back]);
    assert_eq!(shown(&state), (None, of_item(FAILED)));
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), (None, at(PSYOPS)));
    world.run(&mut state, Command::Forward);
    assert_eq!(shown(&state), (None, of_item(FAILED)));
}

/// A chat that was left beside its list is come back to in every other layout with that list one step behind it.
#[test]
fn a_chat_that_is_come_back_to_has_its_list_behind_it_in_every_other_layout() {
    let world = world();
    for path in ["/chats".to_owned(), chats()] {
        for areas in [Areas::Tabs, Areas::OneAtATime, Areas::Both] {
            let mut state = list_at(&world, &path);
            let away = Command::Open(Location::Signals);
            run_all(&world, &mut state, [look(ListRow::Chat(waiting())), away]);
            world.run(&mut state, Command::SetAreas(areas, Focus::Elsewhere));
            // Beside the view the chat shows already, and its list is what Back shows there.
            let there = |state: &State| {
                let beside = state.beside();
                beside.unwrap_or_else(|| state.location()).to_string()
            };
            let chat = chat_path(waiting());
            let way = match areas {
                Areas::Both => [chat, path.clone(), path.clone()],
                _ => ["/signals".to_owned(), chat, path.clone()],
            };
            for _ in 0..2 {
                let mut behind = vec![there(&state)];
                for _ in 0..2 {
                    world.run(&mut state, Command::Back);
                    behind.push(there(&state));
                }
                assert_eq!(behind, way, "{areas:?}");
                run_all(&world, &mut state, [Command::Forward, Command::Forward]);
                assert_eq!(state.view_place(), Location::Signals, "{areas:?}");
            }
        }
    }
}

/// What isn't opened from the list that shows has its own beside it: as the client starts at it, or by a link from elsewhere.
#[test]
fn what_is_opened_from_elsewhere_has_the_list_of_its_context() {
    let world = world();
    let own = |state: &State| match state.list() {
        Some(View::Context(_)) => format!("items of {}", state.selected()),
        Some(View::Sessions(_)) => format!("chats of {}", state.selected()),
        other => panic!("{other:?}"),
    };
    let items = format!("items of {}", context(PSYOPS));
    let mut state = world.open(&of_item(FAILED));
    world.run(&mut state, stay());
    assert_eq!(own(&state), items);
    assert_eq!(state.check(&Command::Back), Err(Refusal::NowhereToGo));
    let mut state = list_at(&world, "/chats");
    world.run(&mut state, Command::Open(Location::read(&of_item(FAILED))));
    assert_eq!(own(&state), items);
    let chat = Command::Open(Location::read(&chat_path(quiet())));
    world.run(&mut state, chat);
    assert_eq!(own(&state), format!("chats of {}", context(PSYOPS)));
    world.run(&mut state, Command::Open(Location::Signals));
    assert_eq!(state.list(), None);
    assert_eq!(state.order_in(Part::List), []);

    // The list that they had beside it a few steps before comes back as it was, and with what was typed over it.
    let page = |state: &State| match state.listing() {
        View::Context(view) => view.paging().unwrap().number.get(),
        other => panic!("{other:?}"),
    };
    let mut state = list_at(&world, "/");
    let second = Command::ShowPage(NonZeroU64::new(2).unwrap());
    world.run(&mut state, second);
    let step = state.step();
    let own = rows(&state)[0].0;
    let ListRow::Item(id) = own else {
        panic!("{own:?}");
    };
    let typed = Command::Write(Field::Search, "gho".to_owned());
    run(&mut state, [typed]);
    let link = Command::Open(Location::Item {
        context: ROOT,
        item: id,
    });
    world.run(&mut state, link.clone());
    assert_eq!((state.row_open(), state.query()), (Some(own), "gho"));
    let away = Command::Open(Location::Signals);
    run_all(&world, &mut state, [away, link]);
    assert_eq!((page(&state), state.list_step()), (2, Some(step)));
}

/// What a person wrote is there once they come back, in each chat that they pass, and what they typed over the list and didn't
/// ask stays while they go down it.
#[test]
fn going_down_a_list_loses_nothing_that_was_written() {
    let world = world();
    let write = |text: &str| Command::Write(Field::Message, text.to_owned());
    let mut state = list_at(&world, "/chats");
    let [one, other] = [waiting(), quiet()].map(ListRow::Chat);
    for (row, text) in [(one, "to one"), (other, "to the other")] {
        run_all(&world, &mut state, [look(row), write(text)]);
    }
    for (row, text) in [(one, "to one"), (other, "to the other")] {
        world.run(&mut state, look(row));
        assert_eq!(state.draft(), text);
    }

    let typed = |field, text: &str| Command::Write(field, text.to_owned());
    let mut state = list_at(&world, &at(PSYOPS));
    run(&mut state, [typed(Field::Search, "gho")]);
    for number in [FAILED, ANALYSIS] {
        world.run(&mut state, look(row(number)));
        assert_eq!(state.query(), "gho");
    }

    // A rename can be taken back while the list stays.
    let renamed = Change::RenameContext(context(PSYOPS), name("b"));
    world.run(&mut state, Command::Change(renamed));
    let said = state.altered().map(str::to_owned);
    assert!(said.is_some());
    world.run(&mut state, look(row(FAILED)));
    assert_eq!(state.altered(), said.as_deref());
    assert!(state.control(&Focus::List(InView::Undo)).is_some());
    world.run(&mut state, Command::Open(Location::HOME));
    assert_eq!(state.altered(), None);
}

/// A chat begins beside the list of those there are, and the answer to its first message opens it there, as one of the list's.
#[test]
fn a_new_chat_begins_beside_the_list() {
    let world = world();
    let mut state = list_at(&world, &chats());
    let step = state.step();
    let here = state.order_in(Part::View);
    let own = [InView::Top, InView::Message, InView::Send].map(Focus::View);
    assert_eq!(here, own);
    assert!(own.iter().skip(1).all(|it| {
        let Focus::View(it) = it else { return false };
        state.control(&Focus::List(it.clone())).is_none()
    }));
    let say = Command::Say(Address::New(context(PSYOPS)), message("hi"));
    run(&mut state, [say]);
    let post = posts(&state).remove(0);
    let made = world.chats.borrow_mut().make();
    let session = made.id;
    hear(&mut state, &post, [Heard::Made(made)]);
    assert_eq!(state.row_open(), Some(ListRow::Chat(session)));
    assert_eq!(state.list_step(), Some(step));
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), (None, Location::HOME.to_string()));
}

/// A chat that is begun from the list of every context's stands beside that, and its first message has it be one of the list's.
/// All of it is one step.
#[test]
fn a_chat_begun_from_the_list_of_all_leaves_that_where_it_is() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    world.run(&mut state, Command::Open(Location::Chats));
    let step = state.step();
    let list = state.order_in(Part::List);
    let new = Focus::List(InView::NewChat);
    let Kind::Link(Ok(begin)) = state.control(&new).unwrap().kind else {
        panic!("it isn't a link");
    };
    let on = state.selected();
    assert_eq!(begin, Command::Open(Location::NewChat(on)));
    world.run(&mut state, begin.clone());
    let here = (Some(step), Location::NewChat(on).to_string());
    assert_eq!((shown(&state), state.row_open()), (here.clone(), None));
    assert_eq!(state.order_in(Part::List), list);
    let own = [InView::Top, InView::Message, InView::Send].map(Focus::View);
    assert_eq!(state.order_in(Part::View), own);
    assert_eq!(state.control(&own[0]).unwrap().label, "New chat");

    // Without room for both, and as the client starts where it was left, it is the same.
    let mut narrow = state.clone();
    world.run(&mut narrow, part(Focus::View(InView::Message)));
    assert_eq!(shown(&narrow), (None, here.1.clone()));
    let has = |control| narrow.control(&Focus::View(control)).is_some();
    assert!(
        [InView::Top, InView::Message, InView::Send]
            .into_iter()
            .all(has)
    );
    let mut behind = narrow.clone();
    world.run(&mut behind, Command::Back);
    assert_eq!(*behind.view(), View::Chats);
    world.run(&mut narrow, stay());
    assert_eq!(shown(&narrow), here);
    let mut again = world.open(&here.1);
    world.run(&mut again, stay());
    assert_eq!(
        (again.list(), again.view()),
        (Some(&View::Chats), &View::NewChat)
    );

    // The chats of a context are a place of their own, and Back leads to the new chat.
    let mut others = state.clone();
    let theirs = Command::Open(Location::Sessions(on));
    run_all(&world, &mut others, [theirs]);
    assert_eq!(shown(&others), (None, chats()));
    world.run(&mut others, Command::Back);
    assert_eq!(shown(&others), here);

    let say = Command::Say(Address::New(on), message("hi"));
    run(&mut state, [say]);
    let post = posts(&state).remove(0);
    let made = world.chats.borrow_mut().make();
    let session = made.id;
    hear(&mut state, &post, [Heard::Made(made)]);
    assert_eq!(state.row_open(), Some(ListRow::Chat(session)));
    assert_eq!(state.list_step(), Some(step));
    world.run(&mut state, Command::Back);
    assert_eq!(shown(&state), (None, at(PSYOPS)));

    // From a chat that is open it is a step of its own, as a link in one is.
    let mut state = list_at(&world, "/chats");
    let step = state.step();
    run_all(&world, &mut state, [look(ListRow::Chat(quiet())), begin]);
    assert_eq!(state.list_step(), Some(step));
    world.run(&mut state, Command::Back);
    assert_eq!(state.row_open(), Some(ListRow::Chat(quiet())));
}

/// What the client does itself reads again what shows that, and nothing else: another item than the one that is open, a context
/// that neither of the two names.
#[test]
fn a_change_of_ones_own_reads_what_it_is_about() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    world.run(&mut state, look(row(FAILED)));
    let delete = Command::Change(Change::DeleteItem(item(FAILED)));
    run(&mut state, [delete]);
    // They go on before the answer comes.
    let sent = state.waits_for().into_iter();
    let sent = sent
        .clone()
        .find(|it| matches!(it.request, Request::Change(..)))
        .unwrap();
    run(&mut state, [look(row(ANALYSIS))]);
    let others = state.waits_for().into_iter();
    let others: Vec<Wait> = others
        .filter(|it| !matches!(it.request, Request::Change(..)))
        .collect();
    for wait in others {
        world.give(&mut state, &wait);
    }
    world.give(&mut state, &sent);
    let read = asked(&state);
    assert!(read.iter().any(|it| matches!(it, Request::Covered(..))));
    assert!(!read.contains(&Request::Item(item(ANALYSIS))), "{read:?}");
    world.settle(&mut state);

    // What a list covers can go by a context's name, and what is open says nothing of that one.
    let rename = Change::RenameContext(context(TOUR), name("b"));
    run(&mut state, [Command::Change(rename)]);
    let sent = state.waits_for().into_iter();
    let sent = sent
        .clone()
        .find(|it| matches!(it.request, Request::Change(..)))
        .unwrap();
    world.give(&mut state, &sent);
    let read = asked(&state);
    assert!(read.iter().any(|it| matches!(it, Request::Covered(..))));
    assert!(!read.contains(&Request::Item(item(ANALYSIS))), "{read:?}");
}

/// A list that was being read as what is open from it turned out to be gone is read once more after that: the answer that was on
/// its way may have it still.
#[test]
fn a_list_that_may_have_what_is_gone_is_read_again() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    world.run(&mut state, look(row(ANALYSIS)));
    run(&mut state, [Command::Reload]);
    let of_list = |state: &State| {
        let waits = state.waits_for().into_iter();
        waits
            .filter(|it| matches!(it.request, Request::Covered(..)))
            .collect::<Vec<_>>()
    };
    let before = of_list(&state);
    let wait = read_of(&state, ANALYSIS);
    state.answer(&wait, wait.request.failed(gone()));
    world.give(&mut state, &before[0]);
    let after = of_list(&state);
    assert_eq!(after.len(), 1);
    assert_ne!(after, before);
    world.give(&mut state, &after[0]);
    assert_eq!(of_list(&state), []);
}

/// Who only goes past a chat hasn't read what went wrong in it. The notice stays, also of what goes wrong while they pass, until
/// they go into the chat.
#[test]
fn what_went_wrong_in_a_chat_is_noticed_until_a_person_goes_into_it() {
    let world = world();
    let own = ListRow::Chat(quiet());
    let has = |state: &State| state.notices().get(&NoticeKey::Broke(quiet())).is_some();
    let breaks = |state: &mut State, post: &Listen| {
        hear(state, post, [Heard::Started, ended(Ending::Cut(None))]);
    };
    let begun = || {
        let mut state = list_at(&world, "/chats");
        run_all(&world, &mut state, [Command::GoInto(own)]);
        run(&mut state, [Command::Say(here(quiet()), message("go"))]);
        let post = posts(&state).remove(0);
        world.run(&mut state, look(ListRow::Chat(waiting())));
        (state, post)
    };
    // It went wrong before they came past, or as they did.
    let (mut before, post) = begun();
    breaks(&mut before, &post);
    world.run(&mut before, look(own));
    let (mut meanwhile, post) = begun();
    world.run(&mut meanwhile, look(own));
    breaks(&mut meanwhile, &post);
    for state in [before, meanwhile] {
        assert!(has(&state));
        let step = state.step();
        let mut on = state.clone();
        run_all(&world, &mut on, [look(ListRow::Chat(waiting()))]);
        // That is told late, of the one that they passed.
        world.run(&mut on, look(own));
        world.run(&mut on, Command::SeeOpened(step));
        assert!(has(&on));
        let ways = [
            Command::GoInto(own),
            Command::SeeOpened(step),
            Command::Open(Location::read(&chat_path(quiet()))),
            part(Focus::Elsewhere),
        ];
        for way in ways {
            let mut state = state.clone();
            world.run(&mut state, way.clone());
            assert!(!has(&state), "{way:?}");
        }
    }
    // In it already, they see what goes wrong.
    let (mut state, post) = begun();
    world.run(&mut state, Command::GoInto(own));
    state.take();
    breaks(&mut state, &post);
    assert!(!has(&state));
    assert_eq!(state.told().len(), 1, "once, and not by the notice too");
}

/// That a row said a call waits holds as long as its chat is open: of a chat that was passed before it was read, a call is told
/// where no row says it.
#[test]
fn a_call_is_told_though_its_chat_was_passed_before_it_was_read() {
    let world = world();
    let mut state = world.open("/");
    let to = |path: &str| Command::Open(Location::read(path));
    // It is kept for coming back to, and was never read.
    run(
        &mut state,
        [to(&chat_path(waiting())), to("/chats"), stay()],
    );
    let list = state.waits_for().into_iter();
    let list = list.filter(|it| !matches!(it.request, Request::Session(..)));
    for wait in list.collect::<Vec<_>>() {
        world.give(&mut state, &wait);
    }
    state.take();
    let passes = [waiting(), quiet()].map(|it| look(ListRow::Chat(it)));
    run(&mut state, passes);
    world.settle(&mut state);
    assert_eq!(state.told(), Vec::<String>::new());
    run_all(&world, &mut state, [to(&at(PSYOPS)), to(&chats())]);
    world.run(&mut state, look(ListRow::Chat(waiting())));
    assert_eq!(state.told().len(), 1);
}

/// The two are read at the same time, and what happens reads again the one that it is about, also where the list was being read
/// as it was the view still.
#[test]
fn a_list_and_what_is_open_from_it_are_each_read_by_themselves() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    let events = the_events(&state);
    world.run(&mut state, look(row(ANALYSIS)));
    let is_of_list = |it: &Request| matches!(it, Request::Covered(..));
    let kinds = |state: &State| {
        let mut asked = asked(state);
        let list = asked.extract_if(.., |it| is_of_list(it)).count();
        (list, asked)
    };
    let deleted = |number| happened(Happening::ItemDeleted(item(number)));
    hear(&mut state, &events, [deleted(TOUR)]);
    assert_eq!(kinds(&state), (1, vec![]));
    world.settle(&mut state);
    // The analysis names it.
    hear(&mut state, &events, [deleted(PLAIN)]);
    assert_eq!(kinds(&state), (1, vec![Request::Item(item(ANALYSIS))]));
    world.settle(&mut state);
    // Of the item alone: what a search found is no news of what happens.
    let mut found = list_at(&world, &format!("{}/search?q=ghost", at(SHARE)));
    let first = rows(&found)[0].0;
    let ListRow::Match(_, own) = first else {
        panic!("{first:?}");
    };
    world.run(&mut found, look(first));
    let events = the_events(&found);
    hear(&mut found, &events, [happened(Happening::ItemDeleted(own))]);
    assert_eq!(asked(&found), [Request::Item(own)]);

    let mut state = list_at(&world, &at(PSYOPS));
    run(&mut state, [Command::Reload]);
    let waits = state.waits_for().into_iter();
    let read = waits.clone().find(|it| is_of_list(&it.request)).unwrap();
    let events = the_events(&state);
    hear(&mut state, &events, [deleted(TOUR)]);
    run(&mut state, [look(row(ANALYSIS))]);
    let of_item = state.waits_for().into_iter();
    let of_item = of_item.filter(|it| matches!(it.request, Request::Item(_)));
    for wait in of_item.collect::<Vec<_>>() {
        world.give(&mut state, &wait);
    }
    world.give(&mut state, &read);
    let (list, others) = kinds(&state);
    assert_eq!(list, 1, "what was owed to it is the list's still");
    assert!(!others.contains(&Request::Item(item(ANALYSIS))));
}

/// Where what is open is gone, the list stays, whoever deleted it: with nothing open from it, or with word that it is gone where a
/// read alone says so.
#[test]
fn the_list_stays_as_what_is_open_from_it_is_deleted() {
    let world = world();
    let gone_from = |state: &State, step: u64| {
        assert_eq!((state.list(), state.step()), (None, step));
        assert!(state.view().is_list());
    };
    let mut state = list_at(&world, &at(PSYOPS));
    let step = state.step();
    let delete = Command::Change(Change::DeleteItem(item(FAILED)));
    run_all(&world, &mut state, [look(row(FAILED))]);
    // They go on before the answer comes, or wait for it.
    let mut goes_on = state.clone();
    run(&mut goes_on, [delete.clone(), look(row(ANALYSIS))]);
    world.settle(&mut goes_on);
    assert_eq!(goes_on.row_open(), Some(row(ANALYSIS)));
    assert_eq!(rows(&goes_on).len(), 1);
    world.store.put(crate::support::placed_item(FAILED));
    world.run(&mut state, delete);
    gone_from(&state, step);
    assert_eq!(rows(&state).len(), 1);

    let mut state = list_at(&world, "/chats");
    let step = state.step();
    let delete = Command::Change(Change::DeleteSession(context(PSYOPS), quiet()));
    let begin = Command::Begin(Task::DeleteChat(context(PSYOPS), quiet()));
    let deletes = [look(ListRow::Chat(quiet())), begin, delete];
    run_all(&world, &mut state, deletes);
    gone_from(&state, step);

    let mut state = list_at(&world, &at(PSYOPS));
    let step = state.step();
    run(&mut state, [look(row(ANALYSIS))]);
    let wait = read_of(&state, ANALYSIS);
    state.answer(&wait, wait.request.failed(gone()));
    assert!(matches!(state.view(), View::Unknown(_)));
    assert_eq!(state.list_step(), Some(step));
    assert!(matches!(asked(&state)[..], [Request::Covered(..)]));
    world.settle(&mut state);
    world.run(&mut state, look(row(ANALYSIS)));
    assert_eq!(state.row_open(), Some(row(ANALYSIS)));

    // With the context the list of its items goes too, and not that of all chats, with a chat that stays for its words beside it or
    // with an empty one that goes.
    let new_there = Command::Open(Location::NewChat(context(PSYOPS)));
    for (path, own, stays) in [
        (at(PSYOPS), look(row(ANALYSIS)), false),
        ("/chats".to_owned(), look(ListRow::Chat(plain())), true),
        ("/chats".to_owned(), new_there, true),
    ] {
        let mut state = list_at(&world, &path);
        world.run(&mut state, own);
        run(&mut state, [Command::Reload]);
        let waits = state.waits_for().into_iter();
        let way = |it: &Request| *it == Request::Path(state.selected());
        let wait = waits.clone().find(|it| way(&it.request)).unwrap();
        state.answer(&wait, wait.request.failed(gone()));
        assert_eq!(state.list().is_some(), stays, "{path}");
    }
}

/// The details beside an item stay as a person goes down the list. Over it they are closed first, and where the item is deleted
/// under them, the focus goes to the list's heading: the view has none then.
#[test]
fn the_details_of_what_is_open_go_with_it() {
    let world = world();
    let mut state = list_at(&world, &at(PSYOPS));
    let opens = [look(row(ANALYSIS)), Command::ToggleDetails];
    run_all(&world, &mut state, opens);
    assert!(state.shows_details());
    world.run(&mut state, look(row(FAILED)));
    assert!(state.shows_details());
    assert_eq!(state.take().focus, None);

    let step = state.list_step().unwrap();
    let over = [Command::FitDetails(Fit::Drawer), Command::ToggleDetails];
    run(&mut state, over);
    assert_eq!(state.check(&look(row(ANALYSIS))), Err(Refusal::Covered));
    state.take();
    let events = the_events(&state);
    let mut deleted = state.clone();
    let gone_now = happened(Happening::ItemDeleted(item(FAILED)));
    hear(&mut deleted, &events, [gone_now]);
    let wait = read_of(&deleted, FAILED);
    deleted.answer(&wait, wait.request.failed(gone()));
    assert_eq!(
        (deleted.shows_details(), deleted.list_step()),
        (false, Some(step))
    );
    assert_eq!(deleted.take().focus, Some(Focus::View(InView::Top)));

    world.run(&mut state, Command::Back);
    assert_eq!(state.take().focus, None, "the details alone close");
    assert_eq!(
        (state.has_details_over(), state.list_step()),
        (false, Some(step))
    );
    // The answer to their own delete comes once they have closed its question and opened the details.
    let own = Command::Change(Change::DeleteItem(item(FAILED)));
    let ask = Command::Begin(Task::DeleteItem);
    world.run(&mut state, ask);
    for command in [own, Command::Close, Command::ToggleDetails] {
        assert_eq!(state.run(command.clone()), Ok(()), "{command:?}");
    }
    assert!(state.has_details_over());
    state.take();
    world.settle(&mut state);
    assert_eq!((state.list(), state.step()), (None, step));
    assert_eq!(state.take().focus, Some(Focus::List(InView::Top)));
}

/// A page of the list is turned while something is open from it, whose row is marked only where it stands.
#[test]
fn the_pages_of_the_list_turn_beside_what_is_open() {
    let world = world();
    let mut state = list_at(&world, "/");
    let marked = |state: &State| {
        let open = state.row_open();
        rows(state).iter().any(|it| Some(it.0) == open)
    };
    let first = rows(&state)[0].0;
    world.run(&mut state, look(first));
    assert!(marked(&state));
    let place = state.view_place();
    let second = Command::ShowPage(NonZeroU64::new(2).unwrap());
    world.run(&mut state, second);
    assert_eq!((state.view_place(), marked(&state)), (place, false));
    let next = rows(&state)[0].0;
    run(&mut state, [part(Focus::View(InView::Top)), Command::Back]);
    let View::Context(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(view.paging().unwrap().number.get(), 2);
    run(&mut state, [stay()]);
    world.run(&mut state, look(next));
    assert!(marked(&state));
}

/// A match brings a person to its item with what they looked for, and another in the same item only has it go to that: what was
/// read of it stays.
#[test]
fn a_match_beside_its_search_is_known_by_it() {
    let world = world();
    let mut state = world.open("/");
    let search = format!("{}/search?q=ghost", at(SHARE));
    let go = Command::Open(Location::read(&search));
    run(&mut state, [stay(), go]);
    // The text is found twice, the second time as another.
    let is_search = |it: &Wait| matches!(it.request, Request::Search(_));
    let wait = state.waits_for().into_iter().find(is_search).unwrap();
    let Some(Answer::Search(Ok(mut found))) = world.answer(&wait.request) else {
        panic!("{wait:?}");
    };
    let mut again = found.matches.found[0].clone();
    again.text_sha256 = "0".repeat(64).parse().unwrap();
    found.matches.found.push(again);
    state.answer(&wait, Answer::Search(Ok(found)));
    world.settle(&mut state);
    let [first, second] = [0, 1].map(|it| rows(&state)[it].0);
    let [ListRow::Match(_, one), ListRow::Match(text, other)] = [first, second] else {
        panic!("{first:?}, {second:?}");
    };
    assert_eq!(one, other);
    world.run(&mut state, look(first));
    let (step, visits) = (state.step(), state.visits());
    run(&mut state, [look(second)]);
    assert_eq!(asked(&state), [], "nothing is read again");
    assert_eq!((state.step(), state.visits()), (step, visits));
    assert_eq!(state.row_open(), Some(second));
    let by = |state: &State| {
        state
            .found_by()
            .map(|(query, it)| (query.as_str().to_owned(), it.text_sha256))
    };
    assert_eq!(by(&state), Some(("ghost".to_owned(), text)));
    run(&mut state, [part(Focus::View(InView::Top))]);
    assert_eq!(by(&state), Some(("ghost".to_owned(), text)));
    run(&mut state, [stay()]);
    // The search is asked from the list's own field, and narrows by its own conditions.
    let filter = Command::Begin(Task::FilterSearch);
    assert_eq!(state.check(&filter), Ok(()));
    assert!(state.control(&Focus::List(InView::Filters)).is_some());
    run(&mut state, [Command::LeaveSearch]);
    assert_eq!(state.take().focus, Some(Focus::View(InView::Top)));
    assert!(state.control(&Focus::Header(InHeader::Search)).is_some());
}

/// A person who goes down the chats, a key held, has the focus in the list: a request that comes in the one that is open asks for
/// no focus, and nothing in the list decides, sends or stops.
#[test]
fn a_request_that_comes_while_a_person_goes_down_the_list_takes_no_focus() {
    for path in ["/chats".to_owned(), chats()] {
        takes_no_focus_at(&path);
    }
}

fn takes_no_focus_at(path: &str) {
    let world = world();
    let mut state = list_at(&world, path);
    let session: SessionId = waiting();
    run(&mut state, [look(ListRow::Chat(session))]);
    world.settle(&mut state);
    let events = the_events(&state);
    hear(&mut state, &events, [happened(Happening::Asks(session))]);
    world.settle(&mut state);
    assert_eq!(state.take().focus, None);
    let main = number(&state, calls()[0]);
    let deciding = [
        InView::Approve(main),
        InView::Deny(main),
        InView::Always(main),
        InView::Message,
        InView::Send,
        InView::Stop,
    ];
    for control in deciding {
        assert_eq!(state.control(&Focus::List(control)), None);
    }
    assert!(state.control(&Focus::View(InView::Approve(main))).is_some());

    // Escape leaves the list, and what goes on beside it goes on.
    run(
        &mut state,
        [Command::Open(Location::read(&chat_path(quiet())))],
    );
    world.settle(&mut state);
    let say = Command::Say(here(quiet()), message("go"));
    run(&mut state, [say]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    for focus in state.order_in(Part::List) {
        assert_eq!(state.left_by(&focus), None, "{focus:?}");
    }
    let stop = Some(Ok(Command::Stop(quiet())));
    assert_eq!(state.left_by(&Focus::View(InView::Top)), stop);
}

/// The layouts that show the chats beside the files, and the list beside what is open from it, take over from each other.
#[test]
fn from_both_areas_to_the_list_and_back_what_is_open_stays() {
    let world = world();
    let both = |focus| Command::SetAreas(Areas::Both, focus);
    let mut state = list_at(&world, "/chats");
    world.run(&mut state, look(ListRow::Chat(quiet())));
    let write = Command::Write(Field::Message, "well".to_owned());
    run(&mut state, [write]);
    state.take();
    for _ in 0..3 {
        world.run(&mut state, both(Focus::View(InView::Message)));
        assert_eq!(state.beside(), Some(Location::read(&chat_path(quiet()))));
        assert_eq!((state.list(), state.draft()), (None, "well"));
        assert_eq!(state.take().focus, Some(Focus::Chat(InView::Message)));
        let list = Command::SetAreas(Areas::List, Focus::Chat(InView::Message));
        world.run(&mut state, list);
        assert_eq!(state.beside(), None);
        assert_eq!(state.row_open(), Some(ListRow::Chat(quiet())));
        assert_eq!(state.draft(), "well");
        assert_eq!(state.take().focus, Some(Focus::View(InView::Message)));
    }
}
