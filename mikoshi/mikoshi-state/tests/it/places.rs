//! Back and Forward: a place comes back as it was left, at once, and is read again.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::io::Read as _;
use std::num::{NonZeroU16, NonZeroU64};
use std::path::{Path, PathBuf};

use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::server::{SOON, Service, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::command::{Address, Change, Command, Field, FilterEdit, Refusal, Task};
use mikoshi_state::details::{Fit, Tab};
use mikoshi_state::disk::{Disk, Left};
use mikoshi_state::focus::{Focus, InDetails, InDialog, InView};
use mikoshi_state::handed::Handed;
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::kit::list::Rest;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Trouble, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::View;
use native_core::page::At;

use crate::support::chat::{
    chat_path, happened, hear, plain, posts, quiet, said, say, the_events, waiting,
};
use crate::support::files::{Place, share};
use crate::support::finished;
use crate::support::states::{at, of_item, run};
use crate::support::{
    ANALYSIS, FAILED, PLAIN, PSYOPS, ROOT, SHARE, TOUR, World, context, gone, item, refusal,
    silence,
};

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

/// Its rows stay where the service can't be asked, beside why, and are let go of where it refuses them, or where another page
/// was asked for, which these rows aren't.
#[test]
fn a_list_come_back_to_keeps_its_rows_while_the_service_is_away_alone() {
    let world = World::new();
    for (why, stays) in [
        (silence(), true),
        (refusal(503, "it restarts"), true),
        (gone(), false),
        (refusal(403, "not yours"), false),
        (refusal(401, "who are you"), false),
    ] {
        let mut state = world.open(&format!("/contexts/{ROOT}"));
        let rows = page(&state).1;
        go(&world, &mut state, &of_item(PLAIN));
        state.run(Command::Back).unwrap();
        let fails = |request: &Request| {
            matches!(request, Request::Covered(..)).then(|| request.failed(why.clone()))
        };
        state.settle_with(fails);
        let shown = |state: &State| {
            let View::Context(view) = state.view() else {
                panic!("{:?}", state.view());
            };
            let covered = view.covered();
            assert_eq!(covered.error(), Some(&why));
            covered.shown().map(|it| it.page.items.len())
        };
        assert_eq!(shown(&state), stays.then_some(rows), "{why}");
        // It can be read again by hand, and what fails again keeps them again.
        let again = Focus::View(InView::Reload);
        assert!(state.control(&again).is_some(), "{why}");
        state.run(Command::Reload).unwrap();
        state.settle_with(fails);
        assert_eq!(shown(&state), stays.then_some(rows), "{why}: again");
        // Those say nothing of what is there now, so whatever happens reads them again, also to a content that isn't among them.
        let digest = "f".repeat(64).parse().unwrap();
        let event = happened(Happening::Ingest(digest));
        state.hear(&the_events(&state), event);
        let is_list = |it: Wait| matches!(it.request, Request::Covered(..));
        assert!(
            state.waits_for().into_iter().any(is_list),
            "{why}: an event"
        );
        state.settle_with(fails);
        let second = Command::ShowPage(NonZeroU64::new(2).unwrap());
        state.run(second).unwrap();
        state.settle_with(fails);
        assert_eq!(shown(&state), None, "{why}: another page");
    }
}

/// The reason stays while it is tried again, so nothing on the page moves by that, but where another page is asked for.
#[test]
fn a_list_that_is_tried_again_says_why_until_a_read_comes_through() {
    let world = World::new();
    let mut state = world.open(&format!("/contexts/{ROOT}"));
    let covered = |state: &State| match state.view() {
        View::Context(view) => view.covered().clone(),
        other => panic!("{other:?}"),
    };
    let away = |it: &Request| matches!(it, Request::Covered(..)).then(|| it.failed(silence()));
    state.run(Command::Reload).unwrap();
    state.settle_with(away);
    world.settle(&mut state);
    state.run(Command::Reload).unwrap();
    assert!(covered(&state).is_reading());
    assert_eq!(covered(&state).error(), Some(&silence()));
    let mut turned = state.clone();
    let second = Command::ShowPage(NonZeroU64::new(2).unwrap());
    turned.run(second).unwrap();
    assert_eq!(covered(&turned).error(), None);
    assert!(covered(&turned).shown().is_some());
    world.settle(&mut state);
    assert_eq!(covered(&state).error(), None);
}

/// Whether a request is of one kind.
type Is = fn(&Request) -> bool;

/// What reads it again stands where it stood while that is under way, and says so.
#[test]
fn what_tries_again_says_that_it_does_and_a_press_then_asks_for_nothing_twice() {
    let world = World::new();
    let list = format!("/contexts/{ROOT}");
    let view = Focus::View(InView::Reload);
    let rules = Focus::Dialog(InDialog::Reload);
    let begin = Some(Command::Begin(Task::EditRules));
    let is_path: Is = |it| matches!(it, Request::Path(_));
    let cases: [(&str, _, _, Is, _); 5] = [
        (
            &list,
            None,
            &view,
            |it| matches!(it, Request::Covered(..)),
            "Try again",
        ),
        (
            &of_item(PLAIN),
            None,
            &view,
            |it| matches!(it, Request::Item(_)),
            "Try again",
        ),
        (
            &chat_path(quiet()),
            None,
            &view,
            |it| matches!(it, Request::Session(..)),
            "Read the session again",
        ),
        (
            &at(PSYOPS),
            begin,
            &rules,
            |it| matches!(it, Request::Rules(_)),
            "Try again",
        ),
        (
            &at(PSYOPS),
            None,
            &view,
            is_path,
            "Try again. The service took",
        ),
    ];
    for (path, dialog, button, is_own, says) in cases {
        let mut state = world.open(path);
        if let Some(command) = dialog {
            world.run(&mut state, command);
        }
        let fails = |it: &Request| match it {
            it if is_own(it) => Some(it.failed(silence())),
            it => world.answer(it),
        };
        let own = |state: &State| state.control(button).unwrap();
        run(&mut state, [Command::Reload]);
        for _ in 0..2 {
            state.settle_with(fails);
            assert!(
                own(&state).label.starts_with(says),
                "{path}: {:?}",
                own(&state)
            );
            let click = state.place(button).kind.click().cloned().unwrap();
            assert_eq!(state.run(click.unwrap()), Ok(()), "{path}");
            let tries = own(&state);
            assert!(
                tries.label.starts_with("Trying again\u{2026}"),
                "{path}: {tries:?}"
            );
            assert_eq!(tries.label.contains("took"), says.contains("took"));
            // It works all the same, and what is under way goes on.
            let waits = state.waits_for();
            let click = state.place(button).kind.click().cloned().unwrap();
            assert_eq!(state.run(click.unwrap()), Ok(()), "{path}");
            assert_eq!(state.waits_for(), waits, "{path}");
            assert_eq!(own(&state), tries, "{path}");
        }
        world.settle(&mut state);
        assert_eq!(state.control(button), None, "{path}");
    }

    // While one of two that failed is tried alone, the button is for the other.
    let mut state = world.open(&list);
    run(&mut state, [Command::Reload]);
    state.settle_with(|it| Some(it.failed(silence())));
    run(&mut state, [Command::Reload]);
    state.settle_with(|it| is_path(it).then(|| it.failed(silence())));
    let again = state.control(&view).unwrap();
    assert!(again.label.starts_with("Try again"), "{again:?}");
}

/// What was read of an item shows on where the service is away, with all that can be done with it, also on the way back to it.
/// Where it is refused that all goes.
#[test]
fn an_item_that_can_t_be_read_again_shows_on_while_the_service_is_away_alone() {
    let world = World::new();
    let away = [silence(), refusal(503, "it restarts")];
    let refused = [refusal(403, "not yours"), refusal(401, "who are you")];
    let cases = away.map(|it| (it, true)).into_iter();
    for (why, stays) in cases.chain(refused.map(|it| (it, false))) {
        for comes_back in [false, true] {
            let case = format!("{why}, comes back: {comes_back}");
            let mut state = world.open(&of_item(PLAIN));
            if comes_back {
                go(&world, &mut state, &at(PSYOPS));
                state.run(Command::Back).unwrap();
            } else {
                state.run(Command::Reload).unwrap();
            }
            let fails = |it: &Request| match it {
                Request::Item(_) => Some(it.failed(why.clone())),
                _ => world.answer(it),
            };
            for _ in 0..2 {
                state.settle_with(fails);
                let View::Item(view) = state.view() else {
                    panic!("{case}: {:?}", state.view());
                };
                assert_eq!(view.detail().error(), Some(&why), "{case}");
                assert_eq!(view.detail().shown().is_some(), stays, "{case}");
                assert_eq!(view.content().is_some(), stays, "{case}");
                let has = |it: InView| state.control(&Focus::View(it)).is_some();
                assert_eq!(has(InView::Delete), stays, "{case}");
                assert!(has(InView::Reload), "{case}");
                assert_eq!(has(InView::Save), stays, "{case}");
                // Whatever happens to any content may be about this one.
                let digest = "f".repeat(64).parse().unwrap();
                state.hear(&the_events(&state), happened(Happening::Ingest(digest)));
                let mut waits = state.waits_for().into_iter();
                assert!(
                    waits.any(|it| matches!(it.request, Request::Item(_))),
                    "{case}"
                );
            }
            world.settle(&mut state);
            let View::Item(view) = state.view() else {
                panic!("{case}: {:?}", state.view());
            };
            assert_eq!(view.detail().error(), None, "{case}");
            assert!(view.detail().shown().is_some(), "{case}");
        }
    }
}

/// So does the way down to the selected context, and with it what the context is called and what can be done with it.
#[test]
fn the_way_down_stays_while_the_service_is_away_alone() {
    let world = World::new();
    for (why, stays) in [(silence(), true), (refusal(403, "not yours"), false)] {
        let mut state = world.open(&at(PSYOPS));
        let before = state.path_shown();
        assert!(before.is_some());
        state.run(Command::Reload).unwrap();
        state.settle_with(|it| match it {
            Request::Path(_) => Some(it.failed(why.clone())),
            _ => world.answer(it),
        });
        assert_eq!(state.path().error(), Some(&why));
        assert_eq!(state.path_shown(), before.filter(|_| stays), "{why}");
        let rename = Command::Begin(Task::RenameContext);
        let refused = (!stays).then_some(Refusal::NotRead);
        assert_eq!(state.check(&rename).err(), refused, "{why}");
        // It may have changed since, by a context that wasn't on it.
        let put = Happening::ContextPut {
            context: context(TOUR),
            parent: None,
            how: Put::Renamed,
        };
        state.hear(&the_events(&state), happened(put));
        let mut waits = state.waits_for().into_iter();
        let is_asked = waits.any(|it| matches!(it.request, Request::Path(_)));
        assert!(is_asked, "{why}");
        world.settle(&mut state);
        assert_eq!(state.path().error(), None, "{why}");
    }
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

#[test]
fn a_place_that_is_gone_before_any_of_it_showed_is_one_where_nothing_lives() {
    let world = World::new();
    let nowhere = |state: &State, path: &str| {
        matches!(state.view(), View::Unknown(_)) && state.location().to_string() == path
    };
    let asked = |request: &Request| matches!(request, Request::Path(_) | Request::Item(_));
    for path in [at(PSYOPS), of_item(PLAIN)] {
        let mut state = State::new(Start {
            location: Location::read(&path),
            ..Start::in_zone(Zone::UTC)
        });
        state.run(Command::ShowHelp).unwrap();
        state.settle_with(|request| {
            let is_gone = asked(request) && !matches!(request, Request::Path(it) if *it == ROOT);
            is_gone.then(|| request.failed(gone()))
        });
        assert!(nowhere(&state, &path), "{path}: {:?}", state.view());
        assert!(state.dialog().is_some(), "it closes nothing");
        assert_eq!(state.selected(), ROOT, "{path}");
        state.run(Command::Close).unwrap();
        world.settle(&mut state);
        assert!(state.path().shown().is_some());
        // Its way out, and back to it.
        world.run(&mut state, Command::Open(Location::HOME));
        world.run(&mut state, Command::Back);
        assert!(nowhere(&state, &path), "{path}");
    }
}

/// Another client deletes the context that shows, or one above it. What a person had typed in the search stays.
#[test]
fn a_context_that_another_client_deletes_while_it_shows_is_nowhere() {
    let views = ["", "/chat", "/search?q=ghost"];
    for (view, deleted) in views.into_iter().zip([PSYOPS, SHARE, PSYOPS]) {
        let world = World::new();
        let path = format!("{}{view}", at(PSYOPS));
        let mut state = world.open(&path);
        let events = the_events(&state);
        world.run(&mut state, Command::Write(Field::Search, "typed".into()));
        let id = context(deleted);
        let below = if deleted == SHARE { 2 } else { 1 };
        world.store.contexts.delete(&id.to_string(), below).unwrap();
        hear(
            &mut state,
            &events,
            [happened(Happening::ContextDeleted(id))],
        );
        world.settle(&mut state);
        assert!(matches!(state.view(), View::Unknown(_)), "{path}");
        assert_eq!(state.location().to_string(), path);
        assert_eq!((state.selected(), state.query()), (ROOT, "typed"), "{path}");
        assert!(state.path().shown().is_some(), "{path}");
    }
}

/// Another client deletes the context, or one above it, while a person writes their first message there, or after they
/// sent it and before its answer. The words stay on view, and sending them is refused with why. With none, nothing is there.
#[test]
fn a_first_message_stays_with_its_view_when_another_client_deletes_the_context() {
    let path = format!("{}/chat", at(PSYOPS));
    let address = Address::New(context(PSYOPS));
    let write = |text: &str| Command::Write(Field::Message, text.to_owned());
    for deleted in [PSYOPS, SHARE] {
        for is_sent in [false, true] {
            let world = World::new();
            let mut state = world.open(&path);
            let events = the_events(&state);
            world.run(&mut state, Command::Write(Field::Search, "typed".into()));
            world.run(&mut state, write("my first words"));
            if is_sent {
                state.run(say(address, "my first words")).unwrap();
            }
            let below = if deleted == SHARE { 2 } else { 1 };
            let id = context(deleted);
            world.store.contexts.delete(&id.to_string(), below).unwrap();
            let gone_now = [happened(Happening::ContextDeleted(id))];
            hear(&mut state, &events, gone_now);
            world.settle(&mut state);
            if is_sent {
                let post = posts(&state).remove(0);
                let refused = Heard::Refused(Trouble::Failed(gone()));
                hear(&mut state, &post, [refused]);
            }
            let is_there = |state: &State| matches!(state.view(), View::Sessions(_));
            assert!(is_there(&state), "{deleted} {is_sent}");
            assert_eq!((state.draft(), state.query()), ("my first words", "typed"));
            assert_eq!(state.path_said().as_deref(), Some("share/psyops"));
            assert!(state.is_cut_off());
            let View::Sessions(view) = state.view() else {
                return;
            };
            // The list is no more told as if it were there.
            assert!(matches!(view.sessions().rest(), Rest::Failed(_, error) if error.is_gone()));
            let send = state.control(&Focus::View(InView::Send)).unwrap();
            assert_eq!(send.kind, Kind::Button(Err(Refusal::CutOff)));
            assert_eq!(state.run(say(address, "again")), Err(Refusal::CutOff));
            // Away and back, they are there still; once they are cleared, nothing is.
            world.run(&mut state, Command::Open(Location::HOME));
            assert!(!state.is_cut_off());
            world.run(&mut state, Command::Back);
            assert!(is_there(&state));
            assert_eq!(state.draft(), "my first words");
            assert_eq!(state.path_said().as_deref(), Some("share/psyops"));
            world.run(&mut state, write(""));
            world.run(&mut state, Command::Reload);
            assert!(matches!(state.view(), View::Unknown(_)));
        }
    }
}

/// A place in no context leaves the one selected that was, and coming back to it shows no other's name: not while the path
/// of the one selected since is read, nor once that fails, whether it was ever read or not.
#[test]
fn back_to_a_place_in_no_context_the_name_is_of_the_context_selected_since() {
    let of_share = |request: &Request| {
        let is_it = matches!(request, Request::Path(it) if *it == context(SHARE));
        is_it.then(|| request.failed(silence()))
    };
    for nowhere in ["/signals", "/no/such/place"] {
        for (was_read, is_answered) in [(false, false), (false, true), (true, true)] {
            let told = format!("{nowhere} {was_read} {is_answered}");
            let world = World::new();
            let mut state = world.open(&at(PSYOPS));
            go(&world, &mut state, nowhere);
            assert_eq!(state.selected(), context(PSYOPS), "{told}");
            let settle = |state: &mut State| {
                state.settle_with(|request| {
                    let failed = of_share(request);
                    failed.or_else(|| world.answer(request))
                });
            };
            state
                .run(Command::Open(Location::read(&at(SHARE))))
                .unwrap();
            if was_read {
                world.settle(&mut state);
                state.run(Command::Reload).unwrap();
            }
            if is_answered {
                settle(&mut state);
            }
            state.run(Command::Back).unwrap();
            assert_eq!(state.selected(), context(SHARE), "{told}");
            if is_answered {
                settle(&mut state);
            }
            let said = match (was_read, is_answered) {
                (_, false) => None,
                (false, true) => Some(context(SHARE).to_string()),
                (true, true) => Some("share".to_owned()),
            };
            assert_eq!(state.path_said(), said, "{told}");
            // It fails only now.
            settle(&mut state);
            let id = context(SHARE).to_string();
            assert_eq!(state.path_said(), Some(said.unwrap_or(id)), "{told}");
        }
    }
}

/// The dialog of a search's filters is about the search and not the view: what is written in it stays too.
#[test]
fn a_filter_being_written_stays_when_another_client_deletes_the_context() {
    let world = World::new();
    let mut state = world.open(&format!("{}/search?q=ghost", at(PSYOPS)));
    let events = the_events(&state);
    let value = Field::Condition(0);
    world.run(&mut state, Command::Begin(Task::FilterSearch));
    world.run(&mut state, Command::EditFilter(FilterEdit::Add));
    world.run(&mut state, Command::Write(value, "2026".into()));
    let id = context(PSYOPS);
    world.store.contexts.delete(&id.to_string(), 1).unwrap();
    let gone_now = [happened(Happening::ContextDeleted(id))];
    hear(&mut state, &events, gone_now);
    world.settle(&mut state);
    assert!(matches!(state.view(), View::Unknown(_)));
    let written = state.dialog().and_then(|dialog| dialog.text(value));
    assert_eq!(written, Some("2026"));
}

#[test]
fn an_item_that_is_gone_is_nowhere_however_a_person_comes_back_to_it() {
    let world = World::new();
    let is_nowhere = |state: &State| matches!(state.view(), View::Unknown(_));
    let path = of_item(PLAIN);
    // One step away it was kept as it showed, and six steps away it wasn't.
    for steps in [1, 6] {
        let mut state = world.open(&path);
        assert!(matches!(state.view(), View::Item(it) if it.detail().shown().is_some()));
        for step in 0..steps {
            let next = if step % 2 == 0 {
                at(PSYOPS)
            } else {
                format!("/contexts/{ROOT}")
            };
            world.run(&mut state, Command::Open(Location::read(&next)));
        }
        for step in 1..=steps {
            state.run(Command::Back).unwrap();
            state.settle_with(|request| {
                let is_it = step == steps && matches!(request, Request::Item(_));
                is_it.then(|| request.failed(gone()))
            });
            world.settle(&mut state);
        }
        assert_eq!(state.location().to_string(), path);
        assert!(is_nowhere(&state), "{steps}: {:?}", state.view());
    }
    // And as it is read again while it shows.
    let mut state = world.open(&path);
    state.run(Command::Reload).unwrap();
    state
        .settle_with(|request| matches!(request, Request::Item(_)).then(|| request.failed(gone())));
    assert!(is_nowhere(&state));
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
/// The foot of a page that can't be read: its number, its size, how many there are, and whether another follows.
fn foot(state: &State) -> (u64, usize, Option<u64>, bool) {
    let View::Context(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    assert!(view.covered().error().is_some());
    let it = view.paging().unwrap();
    (it.number.get(), it.size, it.total, it.has_more)
}

#[test]
fn a_page_that_cant_be_read_is_told_by_what_the_last_one_read_said() {
    for says_total in [true, false] {
        let world = World::new();
        let mut state = world.open(&format!("/contexts/{ROOT}"));
        let answer = |request: &Request| {
            let mut answer = world.answer(request);
            if let (Some(Answer::Covered(Ok(list))), false) = (&mut answer, says_total) {
                list.page.total = None;
            }
            answer
        };
        let fails = |state: &mut State, command: Command| {
            state.run(command).unwrap();
            state.settle_with(|request| {
                matches!(request, Request::Covered(..)).then(|| request.failed(silence()))
            });
        };
        state.run(Command::ShowPageSize(NonZeroU16::MIN)).unwrap();
        state.settle_with(answer);
        let total = says_total.then_some(3);
        let to = |number| Command::ShowPage(NonZeroU64::new(number).unwrap());
        fails(&mut state, to(2));
        assert_eq!(foot(&state), (2, 1, total, false));
        // Twice over, and back at the page that was read, whose next one is known.
        fails(&mut state, Command::Reload);
        assert_eq!(foot(&state), (2, 1, total, false));
        fails(&mut state, to(1));
        assert_eq!(foot(&state), (1, 1, total, true));
        // Another size, of which nothing is known but how many items there are.
        fails(
            &mut state,
            Command::ShowPageSize(NonZeroU16::new(2).unwrap()),
        );
        assert_eq!(foot(&state), (1, 2, total, false));
        state.run(Command::ShowPageSize(NonZeroU16::MIN)).unwrap();
        state.settle_with(answer);
        state.run(to(2)).unwrap();
        state.settle_with(answer);
        assert_eq!(page(&state).0, 2, "and the way on is there again");
    }
}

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

/// What a place shows as it comes back, before anything is read again.
fn has_loaded(state: &State) -> bool {
    match state.view() {
        View::Context(view) => view.covered().shown().is_some(),
        View::Item(view) => view.detail().shown().is_some() || view.names().is_some(),
        View::Search(view) => view.asked().unwrap().found.shown().is_some(),
        View::Sessions(view) => !view.sessions().entries().is_empty(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_place_keeps_what_it_loaded_for_five_steps_each_way_and_its_own_state_beyond() {
    let paths = [
        format!("/contexts/{ROOT}"),
        of_item(FAILED),
        format!("{}/search?q=ghost", at(PSYOPS)),
        format!("{}/chat", at(PSYOPS)),
    ];
    for path in paths {
        for (steps, is_kept) in [(5, true), (6, false)] {
            let world = World::new();
            let mut state = world.open(&path);
            let is_list = path.ends_with(&ROOT.to_string());
            if is_list {
                world.run(&mut state, Command::ShowPage(NonZeroU64::new(2).unwrap()));
            }
            assert!(has_loaded(&state), "{path}");
            let whole = state.view().clone();
            for place in 0..steps {
                go(&world, &mut state, &format!("/nowhere/{place}"));
            }
            for _ in 0..steps {
                assert_eq!(state.run(Command::Back), Ok(()));
            }
            assert_eq!(state.location(), Location::read(&path));
            assert_eq!(has_loaded(&state), is_kept, "{path} {steps} steps back");
            if let View::Context(view) = state.view() {
                assert_eq!(view.page().at, At::Number(NonZeroU64::new(2).unwrap()));
            }
            world.settle(&mut state);
            assert!(has_loaded(&state), "{path} is read again");
            match (state.view(), &whole) {
                (View::Item(_), _) => {}
                // It is another answer, with the same items.
                (View::Context(view), View::Context(whole)) => {
                    assert_eq!(
                        (view.page(), view.covered()),
                        (whole.page(), whole.covered())
                    );
                }
                (View::Search(view), View::Search(whole)) => {
                    assert_eq!(view.asked(), whole.asked());
                }
                (view, whole) => assert_eq!(view, whole),
            }
            // It was read there, and is as far away again.
            for _ in 0..steps {
                world.run(&mut state, Command::Forward);
            }
            for _ in 0..steps {
                assert_eq!(state.run(Command::Back), Ok(()));
            }
            assert_eq!(
                has_loaded(&state),
                is_kept,
                "{path} {steps} steps back again"
            );
        }
    }
}

#[test]
fn a_place_far_ahead_is_read_anew_too() {
    let world = World::new();
    let mut state = world.open("/nowhere/0");
    for place in 1..=6 {
        go(&world, &mut state, &format!("/nowhere/{place}"));
    }
    go(&world, &mut state, &at(PSYOPS));
    for (steps, is_kept) in [(5, true), (6, false)] {
        for _ in 0..steps {
            assert_eq!(state.run(Command::Back), Ok(()));
        }
        for _ in 0..steps {
            assert_eq!(state.run(Command::Forward), Ok(()));
        }
        assert_eq!(has_loaded(&state), is_kept, "{steps}");
        world.settle(&mut state);
    }
}

#[test]
fn a_search_comes_back_with_what_it_found_and_is_asked_again_only_where_that_failed() {
    let asks = |state: &State| {
        let mut waits = state.waits_for().into_iter();
        waits.any(|wait| matches!(wait.request, Request::Search(_)))
    };
    let path = format!("{}/search?q=ghost", at(PSYOPS));
    for has_failed in [false, true] {
        let world = World::new();
        let mut state = State::new(Start {
            location: Location::read(&path),
            ..Start::in_zone(Zone::UTC)
        });
        state.settle_with(|request| {
            let fails = has_failed && matches!(request, Request::Search(_));
            fails
                .then(|| request.failed(silence()))
                .or_else(|| world.answer(request))
        });
        go(&world, &mut state, &at(PSYOPS));
        assert_eq!(state.run(Command::Back), Ok(()));
        assert_eq!(
            (has_loaded(&state), asks(&state)),
            (!has_failed, has_failed)
        );
    }
}

/// An item knows the match that led to it for as long as its search is kept whole, and no other way leads to one.
#[test]
fn an_item_knows_the_match_that_led_to_it_while_that_is_kept() {
    let world = World::new();
    let search = format!("{}/search?q=ghost", at(SHARE));
    let by = |state: &State| {
        let found = state.found_by();
        found.map(|(query, it)| (query.as_str().to_owned(), it.text_sha256, it.item))
    };
    let mut state = world.open(&search);
    assert_eq!(by(&state), None, "it is no item");
    let text = match state.view() {
        View::Search(view) => view.found().unwrap().matches.found[0].text_sha256,
        other => panic!("{other:?}"),
    };
    // The item's own address leads there from the same search, by no match.
    go(&world, &mut state, &of_item(PLAIN));
    assert_eq!(by(&state), None);
    world.run(&mut state, Command::Back);
    world.run(&mut state, Command::OpenMatch(text, item(PLAIN)));
    let brought = Some(("ghost".to_owned(), text, item(PLAIN)));
    assert_eq!(by(&state), brought);
    world.run(&mut state, Command::Reload);
    assert_eq!(by(&state), brought, "read again");
    for (away, is_kept) in [(4, true), (5, false)] {
        for place in 0..away {
            go(&world, &mut state, &format!("/nowhere/{place}"));
            assert_eq!(by(&state), None);
        }
        for _ in 0..away {
            world.run(&mut state, Command::Back);
        }
        assert_eq!(by(&state).is_some(), is_kept, "{away} steps away");
    }
    // It is there again once the search is.
    world.run(&mut state, Command::Back);
    world.run(&mut state, Command::Forward);
    assert_eq!(by(&state), brought);
    // From another item, and as the client starts at one.
    go(&world, &mut state, &of_item(FAILED));
    assert_eq!(by(&state), None);
    assert_eq!(by(&world.open(&of_item(PLAIN))), None);
}

/// Beside the content they stay from one file to the next, and over it they close as the file is left.
#[test]
fn the_details_stay_beside_the_content_and_leave_with_the_item_that_they_lie_over() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    assert!(!state.shows_details(), "closed until a person asks");
    world.run(&mut state, Command::ToggleDetails);
    assert!(state.shows_details() && !state.has_modal());
    go(&world, &mut state, &of_item(PLAIN));
    assert!(state.shows_details());
    go(&world, &mut state, "/signals");
    assert!(!state.shows_details(), "there they say nothing");
    assert_eq!(state.check(&Command::ToggleDetails), Err(Refusal::NotThere));
    world.run(&mut state, Command::Back);
    assert!(state.shows_details());

    for fit in [Fit::Drawer, Fit::Whole] {
        world.run(&mut state, Command::FitDetails(fit));
        assert!(
            !state.shows_details(),
            "{fit:?}: nobody asked for them there"
        );
        world.run(&mut state, Command::ToggleDetails);
        assert!(state.shows_details() && state.has_modal(), "{fit:?}");
        let at = state.location();
        world.run(&mut state, Command::Back);
        assert!(!state.shows_details() && !state.has_modal(), "{fit:?}");
        assert_eq!(state.location(), at, "{fit:?}: back to the item");
    }
    world.run(&mut state, Command::FitDetails(Fit::Beside));
    assert!(state.shows_details(), "as they were left there");
}

/// Back from them is no step of its own: it is there at the very first place too, and leaves the way forward as it was.
#[test]
fn back_from_the_details_that_lie_over_an_item_only_closes_them() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    assert!(state.run(Command::Back).is_err(), "nothing came before");
    world.run(&mut state, Command::FitDetails(Fit::Whole));
    let closes = |state: &mut State| {
        world.run(state, Command::ToggleDetails);
        assert!(state.shows_details());
        world.run(state, Command::Back);
        assert!(!state.shows_details());
        assert_eq!(state.location().to_string(), of_item(FAILED));
    };
    closes(&mut state);
    assert!(state.run(Command::Back).is_err(), "nor does it now");
    go(&world, &mut state, &of_item(PLAIN));
    world.run(&mut state, Command::Back);
    closes(&mut state);
    world.run(&mut state, Command::Forward);
    assert_eq!(state.location().to_string(), of_item(PLAIN));
}

/// Whatever takes the item away closes what lay over it, and not a person's own step alone.
#[test]
fn details_that_lay_over_an_item_that_another_client_deleted_dont_come_over_the_next() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    let events = the_events(&state);
    world.run(&mut state, Command::FitDetails(Fit::Drawer));
    world.run(&mut state, Command::ToggleDetails);
    world.store.remove(&item(FAILED).to_string());
    let told = happened(Happening::ItemDeleted(item(FAILED)));
    hear(&mut state, &events, [told]);
    world.settle(&mut state);
    assert!(matches!(state.view(), View::Unknown(_)));
    assert!(!state.has_modal());
    assert_eq!(
        state.check(&Command::ToggleDetails),
        Err(Refusal::NotThere),
        "no file shows"
    );
    go(&world, &mut state, &of_item(PLAIN));
    assert!(!state.has_modal(), "nobody asked for them there");
}

/// While they lie over the item nothing under them can be used, and what closes them does.
#[test]
fn the_details_that_lie_over_an_item_cover_it() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    world.run(&mut state, Command::FitDetails(Fit::Drawer));
    world.run(&mut state, Command::ToggleDetails);
    let (tabs, save) = (Focus::Details(InDetails::Tabs), Focus::View(InView::Save));
    assert_eq!(state.first_control(), Some(tabs.clone()));
    assert!(state.covers(&save) && !state.covers(&tabs));
    // Nor does a dialog open over them, by a key, a script or files that are dropped there.
    let begins = [Task::CreateContext, Task::Upload, Task::DeleteItem].map(Command::Begin);
    let asks = [Command::Reload, Command::ShowHelp, Command::ShowSettings];
    let dropped = Handed::dropped(vec![PathBuf::from("/terms.md")], Vec::new());
    let drops = [Command::Take(dropped)];
    for command in asks.into_iter().chain(begins).chain(drops) {
        assert_eq!(state.check(&command), Err(Refusal::Covered), "{command:?}");
    }
    world.run(&mut state, Command::ShowTab(Tab::Events));
    assert_eq!(state.details_tab(), Tab::Events);
    assert_eq!(state.left_by(&tabs), Some(Ok(Command::Close)));
    world.run(&mut state, Command::Close);
    assert!(!state.shows_details() && !state.covers(&save));
    assert_eq!(state.check(&Command::Close), Err(Refusal::NotThere));
}

#[test]
fn words_typed_in_the_search_and_not_asked_come_back_with_their_place() {
    let world = World::new();
    let asked = format!("{}/search?q=ghost", at(PSYOPS));
    for (path, own) in [(at(PSYOPS), ""), (asked, "ghost")] {
        let mut state = world.open(&path);
        assert_eq!(state.query(), own);
        let types = |state: &mut State| {
            let typed = Command::Write(Field::Search, "tapes".to_owned());
            assert_eq!(state.run(typed), Ok(()));
        };
        types(&mut state);
        go(&world, &mut state, &of_item(PLAIN));
        assert_eq!(state.query(), "");
        world.run(&mut state, Command::Back);
        assert_eq!(state.query(), "tapes", "{path}");
        world.run(&mut state, Command::Forward);
        assert_eq!(state.query(), "");
        world.run(&mut state, Command::Back);
        // Once they are asked, they are the search's.
        go(
            &world,
            &mut state,
            &format!("{}/search?q=tapes", at(PSYOPS)),
        );
        assert_eq!(state.query(), "tapes");
        world.run(&mut state, Command::Back);
        assert_eq!(state.query(), own, "{path}");
    }
}

/// Every file under `folder`, as text. Whatever holds one of them has to be dropped before: a [`Disk`], and an app with
/// one, keeps a file locked as long as it lives. Windows refuses to read that, and it is held to here on every system.
fn files(folder: &Path) -> Vec<(PathBuf, String)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .flat_map(|entry| match entry.path() {
            path if path.is_dir() => files(&path),
            path => {
                let mut file = fs::File::open(&path).unwrap();
                let is_free = file.try_lock().is_ok();
                assert!(is_free, "{} is still held", path.display());
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).unwrap();
                vec![(path, String::from_utf8_lossy(&bytes).into_owned())]
            }
        })
        .collect()
}

#[test]
fn a_search_is_kept_as_its_context_and_its_words_reach_no_file() {
    let place = Place::new("kept-search", Store::new(4, |it| it));
    let search = format!("{}/search?q=clandestine&route[eq]=clandestine", share());
    let mut app = place.open(&search);
    finished(&mut app, SOON);
    drop(app);
    assert_eq!(left(&place, &place.service).0, Location::read(&share()));
    // Nor does an address that leads nowhere, which may be a search that can't be read.
    let mut app = place.open(&format!("{}/search?q=clandestine&no=such", share()));
    finished(&mut app, SOON);
    drop(app);
    let held = files(&place.folder);
    let told: Vec<_> = held
        .iter()
        .filter(|(path, text)| {
            text.contains("clandestine") || path.to_string_lossy().contains("clandestine")
        })
        .collect();
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn the_disk_itself_keeps_no_words_of_a_search() {
    let place = Place::new("kept-search-disk", Store::new(4, |it| it));
    let search = Location::read(&format!("{}/search?q=clandestine", share()));
    let (disk, _) = Disk::open(&place.folders(), place.service.client());
    runtime().block_on(disk.keep_place(&search)).unwrap();
    drop(disk);
    assert_eq!(left(&place, &place.service).0, Location::read(&share()));
    let mut held = files(&place.folder).into_iter();
    assert!(held.all(|(_, text)| !text.contains("clandestine")));
}

/// Where a client of `service` was left, and what it is told of that.
fn left(place: &Place, service: &Service) -> (Location, Vec<String>) {
    let (_, left) = Disk::open(&place.folders(), service.client());
    (left.place, left.news)
}

#[test]
fn where_the_client_was_left_is_kept_for_its_own_service_and_no_other() {
    let place = Place::new("kept-place", Store::new(4, |it| it));
    let other = Place::new("kept-place-other", Store::new(4, |it| it));
    let (here, there) = (&place.service, &other.service);
    let mut app = place.open("/");
    let step = Location::read(&share());
    assert_eq!(app.run(Command::Open(step.clone())), Ok(()));
    finished(&mut app, SOON);
    assert_eq!(left(&place, here).0, step);
    assert_eq!(
        left(&place, there),
        (Location::HOME, vec![]),
        "another service"
    );
    let mut app = place.open_at("/signals", &there.client());
    finished(&mut app, SOON);
    assert_eq!(left(&place, there).0, Location::Signals);
    assert_eq!(left(&place, here).0, step, "each its own");
}

#[test]
fn a_file_of_the_place_that_is_damaged_costs_the_place_and_is_mended_by_the_next() {
    let place = Place::new("kept-damaged", Store::new(4, |it| it));
    let mut app = place.open("/signals");
    finished(&mut app, SOON);
    drop(app);
    let kept = files(&place.folders().state).into_iter();
    let mut kept = kept.filter(|(_, text)| text.contains("/signals"));
    let (path, _) = kept.next().unwrap();
    fs::write(path, r#"{"place":"/sig"#).unwrap();
    let (at_first, news) = left(&place, &place.service);
    assert_eq!(at_first, Location::HOME);
    assert_eq!(news, ["Where you left off last time couldn't be read."]);
    let mut app = place.open("/signals");
    finished(&mut app, SOON);
    assert_eq!(left(&place, &place.service), (Location::Signals, vec![]));
}

/// The writes of where the client is that are under way.
fn place_writes(state: &State) -> Vec<(Location, Wait)> {
    let waits = state.waits_for().into_iter();
    let writes = waits.filter_map(|wait| match &wait.request {
        Request::Place(at) => Some((at.clone(), wait.clone())),
        _ => None,
    });
    writes.collect()
}

fn place_written(state: &mut State, written: Result<(), mikoshi_domain::error::Error>) {
    let (_, wait) = place_writes(state).remove(0);
    state.answer(&wait, Answer::Place(written));
}

#[test]
fn where_the_client_is_goes_to_the_disk_one_write_at_a_time_and_a_refusal_tells_nobody() {
    let world = World::new();
    let mut state = world.open("/");
    assert_eq!(place_writes(&state), [], "it is where it opens");
    let step = Location::read(&at(PSYOPS));
    assert_eq!(state.run(Command::Open(step.clone())), Ok(()));
    // Two steps while one is written are one write more, of the last.
    for command in [
        Command::Open(Location::HOME),
        Command::Open(Location::Signals),
    ] {
        assert_eq!(state.run(command), Ok(()));
        let writes: Vec<_> = place_writes(&state).into_iter().map(|it| it.0).collect();
        assert_eq!(writes, std::slice::from_ref(&step));
    }
    place_written(&mut state, Ok(()));
    assert_eq!(place_writes(&state)[0].0, Location::Signals);
    assert!(state.is_keeping());
    state.events();
    place_written(&mut state, Err(silence()));
    assert_eq!(place_writes(&state), [], "not again until it is elsewhere");
    assert!(!state.is_keeping());
    assert_eq!(state.events(), [], "nobody chose it");
    // A search is the context it is of, so it isn't written for each question.
    let search = Location::read(&format!("{}/search?q=tape", at(PSYOPS)));
    assert_eq!(state.run(Command::Open(search)), Ok(()));
    assert_eq!(place_writes(&state)[0].0, step);
    place_written(&mut state, Ok(()));
    let again = Location::read(&format!("{}/search?q=decoy", at(PSYOPS)));
    assert_eq!(state.run(Command::Open(again)), Ok(()));
    assert_eq!(place_writes(&state), []);
}

#[test]
fn a_kept_place_that_is_gone_is_not_opened_again_the_next_time() {
    let world = World::new();
    let place = Location::read(&of_item(PLAIN));
    let mut state = State::new(Start {
        location: place.clone(),
        left: Left {
            place,
            ..Left::default()
        },
        ..Start::in_zone(Zone::UTC)
    });
    assert_eq!(place_writes(&state), []);
    state
        .settle_with(|request| matches!(request, Request::Item(_)).then(|| request.failed(gone())));
    assert!(matches!(state.view(), View::Unknown(_)));
    assert_eq!(place_writes(&state)[0].0, Location::HOME);
    world.settle(&mut state);
}
