//! A layout that shows both areas at once: the view, and the chats beside it. Each is read, kept up to date and acted on by
//! itself, and what a person sends, decides or stops goes by the control that has the focus.

use std::collections::BTreeSet;

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::{Session, Transcript};
use mikoshi_domain::events::{Happening, Heard as Told};
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::answers::SHARE as SHARE_ID;
use mikoshi_fixture::chat::{self as fixture, numbered};
use mikoshi_state::area::{Area, Areas};
use mikoshi_state::chat::Chat;
use mikoshi_state::command::{Address, Change, Choice, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InView, Part};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Source, Trouble};
use mikoshi_state::state::State;
use mikoshi_state::view::View;

use crate::support::chat::{
    agent, ask_of, calls, chat_path, ended, happened, hear, here, number, parse, posts, quiet,
    said, say, the_events, took, waiting,
};
use crate::support::states::{at, of_item, run, states};
use crate::support::{
    ANALYSIS, Frame, PLAIN, PSYOPS, SHARE, TOUR, World, context, gone, item, name, refusal,
};

fn chat(session: SessionId) -> Location {
    Location::read(&chat_path(session))
}

fn open(number: u32) -> Command {
    Command::Open(Location::read(&of_item(number)))
}

fn write(text: &str) -> Command {
    Command::Write(Field::Message, text.to_owned())
}

/// An item, with this beside it, which was opened last.
fn both(world: &World, beside: Location) -> State {
    let mut state = world.open(&of_item(PLAIN));
    world.run(&mut state, Command::SetAreas(Areas::Both, Focus::Elsewhere));
    world.run(&mut state, Command::Open(beside));
    state.take();
    state
}

/// What is open: where the view is, and what is beside it.
fn places(state: &State) -> (String, Option<Location>) {
    (state.view_place().to_string(), state.beside())
}

/// The same, as the window has room for one, which is what was opened last.
fn with_room_for_one(state: &State) -> State {
    let mut alone = state.clone();
    run(
        &mut alone,
        [Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere)],
    );
    alone
}

/// What shows of the chats, wherever it stands.
fn shown_of_chats(state: &State) -> Option<Location> {
    let alone = Some(state.view_place()).filter(|it| Area::of(it) == Some(Area::Chats));
    state.beside().or(alone)
}

/// What the click of a control does.
fn does(state: &State, at: &Focus) -> Option<Command> {
    state.place(at).kind.click()?.clone().ok()
}

/// A person who decides on a call, sends or stops has the focus at the chat: the view has none of these, whatever it shows,
/// and what the chat has names its session.
#[test]
fn what_sends_decides_and_stops_is_the_chats_alone() {
    let world = World::new();
    let mut state = both(&world, chat(waiting()));
    run(&mut state, [write("go on")]);
    let alone = with_room_for_one(&state);
    let main = number(&state, calls()[0]);
    let deciding = [
        InView::Approve(main),
        InView::Deny(main),
        InView::Always(main),
        InView::AddNote(main),
        InView::Message,
        InView::Send,
    ];
    for control in deciding {
        assert_eq!(state.control(&Focus::View(control.clone())), None);
        assert!(state.control(&Focus::Chat(control.clone())).is_some());
        assert_eq!(alone.control(&Focus::Chat(control.clone())), None);
        assert!(alone.control(&Focus::View(control)).is_some());
    }
    let approve = does(&state, &Focus::Chat(InView::Approve(main)));
    let expected = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Approve);
    assert_eq!(approve, Some(expected));
    let send = does(&state, &Focus::Chat(InView::Send));
    assert_eq!(send, Some(say(here(waiting()), "go on")));

    world.run(&mut state, Command::Open(chat(quiet())));
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    let stop = Some(Command::Stop(quiet()));
    assert_eq!(does(&state, &Focus::Chat(InView::Stop)), stop);
    assert_eq!(state.control(&Focus::View(InView::Stop)), None);
}

/// Escape leaves what has the focus, so it stops an answer from the chat and from nowhere else.
#[test]
fn escape_stops_an_answer_only_from_the_chat() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    let stops = |state: &State| -> BTreeSet<&str> {
        let order = state.order().into_iter();
        let stops = order.filter(|it| state.left_by(it) == Some(Ok(Command::Stop(quiet()))));
        let part = |at: Focus| match at {
            Focus::Chat(_) => "chat",
            Focus::View(_) => "view",
            _ => "elsewhere",
        };
        stops.map(part).collect()
    };
    assert_eq!(stops(&state), ["chat"].into());
    assert_eq!(state.left_by(&Focus::Elsewhere), None);
    // Alone, it is what a person leaves wherever they are, as before.
    run(
        &mut state,
        [Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere)],
    );
    assert_eq!(stops(&state), ["elsewhere", "view"].into());
}

/// A press that was on its way meant what the control said before, wherever the chat stands.
#[test]
fn a_press_on_a_call_means_what_it_said_in_the_chat_beside_too() {
    let world = World::new();
    let mut state = both(&world, chat(waiting()));
    let alone = with_room_for_one(&state);
    let main = number(&state, calls()[0]);
    for control in [
        InView::Approve(main),
        InView::Deny(main),
        InView::Always(main),
    ] {
        let at = Focus::Chat(control.clone());
        let offer = match &state.control(&at).unwrap().kind {
            Kind::Check { toggle, .. } => toggle.clone().unwrap(),
            kind => kind.click().unwrap().clone().unwrap(),
        };
        let meant = |state: &State, at: &Focus| state.meaning(at, &offer);
        let own = alone.meaning(&Focus::View(control), &offer);
        assert_eq!(meant(&state, &at), own, "{at:?}");
        assert_ne!(
            meant(&state, &at),
            meant(&state, &Focus::Elsewhere),
            "{at:?}"
        );
    }
    let at = Focus::Chat(InView::Approve(main));
    let press = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Approve);
    let before = state.meaning(&at, &press);
    let deny = Command::Choose(waiting(), ask_of(calls()[1]), Choice::Deny);
    run(&mut state, [deny]);
    assert_ne!(state.meaning(&at, &press), before, "it sends them all now");
}

/// What a person chose for a call, and what they are writing, belong to the chat, whatever the view goes to.
#[test]
fn a_decision_waits_in_a_chat_while_the_view_beside_it_changes() {
    let world = World::new();
    let mut state = both(&world, chat(waiting()));
    assert_eq!(places(&state), (of_item(PLAIN), Some(chat(waiting()))));
    let [main, side] = calls();
    let choose = |call, choice| Command::Choose(waiting(), ask_of(call), choice);
    // The sub-agent's, whose side doesn't show.
    run(&mut state, [choose(side, Choice::Deny), write("half")]);
    world.run(&mut state, open(ANALYSIS));
    assert_eq!(places(&state), (of_item(ANALYSIS), Some(chat(waiting()))));
    world.run(&mut state, Command::Open(Location::read(&at(SHARE))));
    assert_eq!(state.selected(), context(SHARE));
    let approve = Focus::Chat(InView::Approve(number(&state, main)));
    let decide = does(&state, &approve).unwrap();
    assert!(matches!(&decide, Command::Decide(session, ..) if *session == waiting()));
    world.run(&mut state, decide);
    // It is the chat's own context, and not the one that is selected.
    let sent = posts(&state).remove(0);
    assert!(
        matches!(&sent.source, Source::Decisions(to, session, _) if (*to, *session) == (context(PSYOPS), waiting())),
        "{sent:?}"
    );
    assert_eq!(state.draft(), "half");
}

/// Each step of the history is all that was open, so Back undoes the last thing that was opened and nothing besides.
#[test]
fn back_undoes_what_was_opened_last_and_leaves_the_other() {
    let world = World::new();
    let mut state = both(&world, chat(waiting()));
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
    let (all, one) = (Some(Location::Chats), Some(chat(waiting())));
    let expected = [
        (of_item(ANALYSIS), one.clone()),
        (of_item(PLAIN), one.clone()),
        (of_item(PLAIN), all),
        (of_item(PLAIN), one.clone()),
        (of_item(ANALYSIS), one),
    ];
    assert_eq!(seen, expected);
}

/// Steps that were made with room for one say of one alone, and those that were made with room for both say of both. A person
/// who presses Back sees something else each time, whichever room there is by then.
#[test]
fn each_press_of_back_shows_something_else_whatever_room_there_was_and_is() {
    let world = World::new();
    for (then, now) in [
        (Areas::OneAtATime, Areas::Both),
        (Areas::Both, Areas::OneAtATime),
        (Areas::Both, Areas::Both),
    ] {
        let mut state = world.open(&of_item(PLAIN));
        world.run(&mut state, Command::SetAreas(then, Focus::Elsewhere));
        for to in [
            chat(quiet()),
            Location::read(&of_item(ANALYSIS)),
            chat(waiting()),
            chat(quiet()),
            Location::read(&of_item(PLAIN)),
        ] {
            world.run(&mut state, Command::Open(to));
        }
        world.run(&mut state, Command::SetAreas(now, Focus::Elsewhere));
        let from = places(&state);
        let mut before = from.clone();
        let mut presses = 0;
        while state.check(&Command::Back).is_ok() {
            world.run(&mut state, Command::Back);
            let after = places(&state);
            assert_ne!(after, before, "{then:?}, {now:?}");
            before = after;
            presses += 1;
        }
        assert_eq!(before.0, of_item(PLAIN), "{then:?}, {now:?}");
        assert!((3..=5).contains(&presses), "{then:?}, {now:?}: {presses}");
        // Each way leads as far again, and to where they were.
        for (way, end) in [(Command::Forward, &from), (Command::Back, &before)] {
            for _ in 0..presses {
                let shown = places(&state);
                assert_eq!(state.check(&way), Ok(()), "{then:?}, {now:?}: {way:?}");
                world.run(&mut state, way.clone());
                assert_ne!(places(&state), shown, "{then:?}, {now:?}: {way:?}");
            }
            assert!(state.check(&way).is_err(), "{then:?}, {now:?}: {way:?}");
            assert_eq!(&places(&state), end, "{then:?}, {now:?}: {way:?}");
        }
    }
}

/// A step that Back passes, since what it had alone shows already beside the view, is there still once there is room for one.
#[test]
fn what_back_passed_is_there_again_once_it_shows_something_else() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let one = Command::SetAreas(Areas::OneAtATime, Focus::View(InView::Top));
    world.run(&mut state, one.clone());
    for to in [chat(quiet()), Location::read(&of_item(ANALYSIS))] {
        world.run(&mut state, Command::Open(to));
    }
    run(
        &mut state,
        [Command::SetAreas(Areas::Both, Focus::Elsewhere)],
    );
    assert_eq!(places(&state), (of_item(ANALYSIS), Some(chat(quiet()))));
    world.run(&mut state, Command::Back);
    assert_eq!(places(&state), (of_item(PLAIN), Some(chat(quiet()))));
    assert_eq!(state.check(&Command::Back), Err(Refusal::NowhereToGo));
    run(&mut state, [one]);
    let mut seen = Vec::new();
    while state.check(&Command::Forward).is_ok() {
        world.run(&mut state, Command::Forward);
        seen.push(places(&state).0);
    }
    assert_eq!(seen, [chat_path(quiet()), of_item(ANALYSIS)]);
}

/// Back isn't offered where all that is behind shows already, and is again as soon as it doesn't.
#[test]
fn back_is_offered_only_where_it_shows_something_else() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let areas = |areas| Command::SetAreas(areas, Focus::View(InView::Top));
    run(&mut state, [areas(Areas::OneAtATime), open(PLAIN)]);
    assert_eq!(state.check(&Command::Back), Ok(()));
    run(&mut state, [areas(Areas::Both)]);
    assert_eq!(places(&state), (of_item(PLAIN), Some(chat(quiet()))));
    assert_eq!(state.check(&Command::Back), Err(Refusal::NowhereToGo));
    run(&mut state, [areas(Areas::OneAtATime)]);
    assert_eq!(state.check(&Command::Back), Ok(()));
}

/// The room changes where a chat stands, and never which one is open or what is written in it.
#[test]
fn a_chat_keeps_its_words_and_its_choices_as_the_room_changes() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let choice = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Approve);
    run(&mut state, [choice, write("half")]);
    let kept = |state: &State| {
        let chat = state.shown_chat().unwrap();
        let main = chat.number(chat.waits_with(calls()[0]).unwrap()).unwrap();
        (chat.id(), chat.chosen(main), state.draft().to_owned())
    };
    let before = kept(&state);
    world.run(&mut state, Command::SetAreas(Areas::Both, Focus::Elsewhere));
    assert_eq!(places(&state), (at(PSYOPS), Some(chat(waiting()))));
    assert_eq!(state.location(), chat(waiting()));
    assert_eq!(kept(&state), before);
    // With room for one it is what the person went to last that stays.
    world.run(
        &mut state,
        Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
    );
    assert_eq!(places(&state), (chat_path(waiting()), None));
    assert_eq!(kept(&state), before);
    world.run(&mut state, Command::SetAreas(Areas::Both, Focus::Elsewhere));
    world.run(&mut state, open(PLAIN));
    world.run(
        &mut state,
        Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
    );
    assert_eq!(places(&state), (of_item(PLAIN), None));
    world.run(&mut state, Command::SetAreas(Areas::Both, Focus::Elsewhere));
    assert_eq!(places(&state), (of_item(PLAIN), Some(chat(waiting()))));
    assert_eq!(kept(&state), before);
}

/// Of the two, the one that a person is in stays as the room for both goes, whichever they opened last, and what they are at in
/// the chat has the focus where that stands then. What they opened last decides only where they are in neither.
#[test]
fn what_a_person_is_in_stays_as_the_window_gets_narrower() {
    let world = World::new();
    let narrow = |focus: &Focus| Command::SetAreas(Areas::OneAtATime, focus.clone());
    let (in_chat, alone) = (Focus::Chat(InView::Message), Focus::View(InView::Message));
    let in_view = Focus::View(InView::Save);
    // They look something up in an item, and write on.
    let mut writes = both(&world, chat(quiet()));
    world.run(&mut writes, open(ANALYSIS));
    run(&mut writes, [write("half")]);
    writes.take();
    // They open a chat, and go back to the item.
    let mut reads = both(&world, chat(quiet()));
    let item = (of_item(PLAIN), None);
    for (state, focus, stays) in [
        (&writes, &in_chat, (chat_path(quiet()), None)),
        (&writes, &Focus::Elsewhere, (of_item(ANALYSIS), None)),
        (&reads, &in_view, item),
        (&reads, &Focus::Elsewhere, (chat_path(quiet()), None)),
    ] {
        let mut state = state.clone();
        run(&mut state, [narrow(focus)]);
        assert_eq!(places(&state), stays, "{focus:?}");
    }
    run(&mut writes, [narrow(&in_chat)]);
    assert_eq!(writes.take().focus, Some(alone.clone()));
    assert_eq!(writes.draft(), "half");
    run(&mut writes, [Command::SetAreas(Areas::Both, alone)]);
    assert_eq!(writes.take().focus, Some(in_chat));
    assert_eq!(places(&writes), (of_item(ANALYSIS), Some(chat(quiet()))));
    assert_eq!(writes.draft(), "half");
    run(&mut reads, [narrow(&in_view)]);
    assert_eq!(reads.take().focus, None, "it stands where it stood");
}

/// What an answer brings into the view opens nothing for a person: the chat that they opened since stays with room for one.
#[test]
fn an_answer_that_changes_the_view_takes_no_chat_away() {
    let world = World::new();
    let mut state = both(&world, Location::Chats);
    run(
        &mut state,
        [Command::Change(Change::DeleteItem(item(PLAIN)))],
    );
    run(&mut state, [Command::Open(chat(quiet())), write("half")]);
    world.settle(&mut state);
    assert_eq!(places(&state), (at(PSYOPS), Some(chat(quiet()))));
    run(
        &mut state,
        [Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere)],
    );
    assert_eq!(places(&state), (chat_path(quiet()), None));
    assert_eq!(state.draft(), "half");
}

/// The line that offers to take a rename back stays with the chat too, as the view that it stood over has no room.
#[test]
fn a_rename_can_be_taken_back_still_as_the_window_gets_narrower() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    let rename = Change::RenameContext(context(PSYOPS), name("ops"));
    world.run(&mut state, Command::Change(rename));
    let said = state.altered().map(str::to_owned);
    assert!(said.is_some());
    for at in [Focus::Chat(InView::Message), Focus::View(InView::Top)] {
        let mut state = state.clone();
        run(&mut state, [Command::SetAreas(Areas::OneAtATime, at)]);
        assert_eq!(state.altered(), said.as_deref());
        assert_eq!(state.check(&Command::Undo), Ok(()));
    }
}

/// What was asked of the service for one of the two arrives there, however late, and whatever shows in the other by then.
#[test]
fn a_late_answer_reaches_the_one_it_was_asked_for() {
    let world = World::new();
    let mut state = both(&world, Location::Chats);
    let session = Request::Session(context(PSYOPS), quiet());
    run(&mut state, [Command::Open(chat(quiet()))]);
    let asked = |state: &State, what: &Request| {
        let mut waits = state.waits_for().into_iter();
        waits.find(|it| it.request == *what)
    };
    let late = asked(&state, &session).unwrap();
    run(&mut state, [open(ANALYSIS)]);
    state.settle_with(|request| (*request != session).then(|| world.answer(request))?);
    assert_eq!(
        asked(&state, &session),
        Some(late.clone()),
        "it is waited for"
    );
    let answer = world.answer(&session).unwrap();
    // Not where another chat has taken its place.
    let mut other = state.clone();
    world.run(&mut other, Command::Open(chat(waiting())));
    let before = other.shown_chat().map(Chat::id);
    other.answer(&late, answer.clone());
    assert_eq!(other.shown_chat().map(Chat::id), before);
    assert_eq!(places(&other), (of_item(ANALYSIS), Some(chat(waiting()))));
    state.answer(&late, answer);
    assert!(said(&state, quiet(), None).contains("A ghost."));
    assert_eq!(places(&state), (of_item(ANALYSIS), Some(chat(quiet()))));
}

/// A window that is made narrow for a moment has the item again as it was, and where the person had scrolled to.
#[test]
fn an_item_that_a_chat_took_the_place_of_comes_back_whole() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    let step = state.step();
    let read = |state: &State| match state.view() {
        View::Item(view) => view.detail().shown().map(|it| it.item.name.clone()),
        _ => None,
    };
    assert!(read(&state).is_some());
    run(
        &mut state,
        [Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere)],
    );
    assert_ne!(state.step(), step);
    assert!(state.steps().any(|it| it == step), "the UI keeps its place");
    run(
        &mut state,
        [Command::SetAreas(Areas::Both, Focus::Elsewhere)],
    );
    assert_eq!(state.step(), step);
    assert!(read(&state).is_some(), "it shows before it is read again");
}

/// Nobody sees a chat that has no room, so what goes wrong in it is told elsewhere.
#[test]
fn a_chat_that_has_no_room_leaves_a_notice_of_what_goes_wrong() {
    let world = World::new();
    for areas in [Areas::Both, Areas::OneAtATime] {
        let mut state = both(&world, chat(quiet()));
        run(&mut state, [say(here(quiet()), "go")]);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [Heard::Started, took(61, "go")]);
        run(
            &mut state,
            [open(ANALYSIS), Command::SetAreas(areas, Focus::Elsewhere)],
        );
        hear(&mut state, &post, [ended(Ending::Cut(None))]);
        let told = state.notices().get(&NoticeKey::Broke(quiet())).is_some();
        assert_eq!(told, areas == Areas::OneAtATime, "{areas:?}");
    }
}

/// The chats have the controls that they have as the view, after the view's, and each is there once.
#[test]
fn the_chats_have_their_controls_after_the_views() {
    let world = World::new();
    let new = Location::Sessions(context(PSYOPS));
    for place in [Location::Chats, new, chat(waiting())] {
        let state = both(&world, place.clone());
        let mut alone = world.open(&place.to_string());
        // Where they aren't beside themselves.
        run(&mut alone, [Command::SetWide(false)]);
        world.run(
            &mut alone,
            Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
        );
        let labels = |state: &State, part: Part| -> Vec<String> {
            let order = state.order_in(part).into_iter();
            order.map(|it| state.control(&it).unwrap().label).collect()
        };
        assert_eq!(labels(&state, Part::Chat), labels(&alone, Part::View));
        let order = state.order();
        let first = order.iter().position(|it| matches!(it, Focus::Chat(_)));
        let last = order.iter().rposition(|it| matches!(it, Focus::View(_)));
        assert!(first > last && last.is_some(), "{place:?}");
        assert!(state.is_heading(&Focus::Chat(InView::Top)));
    }
}

/// One walk over every kind of state there is, for each layout: what is open of the chats, and what a person wrote and chose,
/// are the same in all, and each control is there once. A chat that has no room for a while has them again as it is back.
#[test]
fn every_state_keeps_what_is_written_in_every_layout() {
    let mut left = 0;
    for (name, state) in states() {
        // What isn't chosen yet may be read again first, and says so.
        let chat = |state: &State| state.shown_chat().map(|it| (it.id(), it.decisions().ok()));
        let unsent = |state: &State| state.unsent().map(|it| it.id()).collect::<Vec<_>>();
        let kept = |state: &State| {
            let of_chat = (chat(state), state.draft().to_owned(), unsent(state));
            (shown_of_chats(state), of_chat)
        };
        let own = kept(&state);
        let dialog = state.dialog().cloned();
        let mut turned = state.clone();
        let (view, message) = (Focus::View(InView::Top), Focus::Chat(InView::Message));
        for (areas, focus) in [
            (Areas::Both, Focus::Elsewhere),
            (Areas::OneAtATime, view.clone()),
            (Areas::Both, Focus::Elsewhere),
            (Areas::OneAtATime, message.clone()),
            (Areas::Both, Focus::Elsewhere),
            (Areas::Tabs, view),
            (Areas::Both, Focus::Elsewhere),
            (Areas::Tabs, message.clone()),
            (Areas::List, Focus::Elsewhere),
            (Areas::Tabs, Focus::Elsewhere),
            (Areas::List, Focus::Elsewhere),
            (Areas::Both, Focus::Elsewhere),
            (Areas::List, message),
        ] {
            let told = format!("{name}, {areas:?}, {focus:?}");
            let is_one = matches!(areas, Areas::Tabs | Areas::OneAtATime);
            let has_no_room = is_one && matches!(focus, Focus::View(_));
            run(&mut turned, [Command::SetAreas(areas, focus)]);
            if has_no_room {
                assert_eq!(turned.shown_chat(), None, "{told}");
                left += usize::from(own.0.is_some());
            } else if own.0.is_some() {
                assert_eq!(kept(&turned), own, "{told}");
            }
            assert_eq!(turned.dialog(), dialog.as_ref(), "{told}");
            let order = turned.order();
            let mut once: Vec<String> = order.iter().map(|it| format!("{it:?}")).collect();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), order.len(), "{told}");
        }
    }
    assert!(left > 20, "{left}");
}

/// The two are read at the same time, and what happens in the service reads again the one that it is about.
#[test]
fn a_view_and_the_chat_beside_it_are_each_read_by_themselves() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let ways = [open(PLAIN), Command::Open(chat(quiet()))];
    run(
        &mut state,
        [Command::SetAreas(Areas::Both, Focus::Elsewhere)]
            .into_iter()
            .chain(ways),
    );
    let of_item = Request::Item(item(PLAIN));
    let of_chat = Request::Session(context(PSYOPS), quiet());
    let asked = |state: &State| -> Vec<Request> {
        let waits = state.waits_for().into_iter().map(|it| it.request);
        waits
            .filter(|it| [&of_item, &of_chat].contains(&it))
            .collect()
    };
    let both = asked(&state);
    assert!(both.contains(&of_item) && both.contains(&of_chat));
    world.settle(&mut state);
    let turn = Happening::Turn {
        context: context(PSYOPS),
        session: quiet(),
    };
    for (what, expected) in [
        (turn, of_chat.clone()),
        (Happening::ItemDeleted(item(PLAIN)), of_item.clone()),
        // The way down is read of the selected context alone, so the chat's own read says whether it went.
        (Happening::ContextDeleted(context(TOUR)), of_chat.clone()),
    ] {
        let events = the_events(&state);
        hear(&mut state, &events, [happened(what)]);
        assert_eq!(asked(&state), [expected]);
        world.settle(&mut state);
    }
}

/// Each says of itself alone that it couldn't be read, and offers to try again. What failed in a break that was too short to be
/// told of is read again as after a long one, beside the view too.
#[test]
fn a_chat_that_cannot_be_read_says_so_beside_a_view_that_can() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    let of_chat = Request::Session(context(PSYOPS), quiet());
    let read = |state: &State| {
        let waits = state.waits_for().into_iter();
        waits.map(|it| it.request).any(|it| it == of_chat)
    };
    run(&mut state, [Command::Reload]);
    state.settle_with(|request| {
        let fails = *request == of_chat;
        fails
            .then(|| request.failed(refusal(500, "no")))
            .or_else(|| world.answer(request))
    });
    let again = |part: fn(InView) -> Focus| part(InView::Reload);
    assert_eq!(state.control(&again(Focus::View)), None);
    assert_eq!(does(&state, &again(Focus::Chat)), Some(Command::Reload));
    assert!(!read(&state));
    let events = the_events(&state);
    hear(&mut state, &events, [Heard::Events(Told::Reconnecting)]);
    let back = Told::Connected { missed: false };
    hear(&mut state, &events, [Heard::Events(back)]);
    assert!(read(&state));
}

/// What a person wrote in a chat whose context is gone stays, and the view isn't kept for it.
#[test]
fn a_chat_whose_context_is_gone_keeps_its_words_while_the_view_goes() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    run(&mut state, [write("half"), Command::Reload]);
    for wait in state.waits_for() {
        let is_gone = matches!(wait.request, Request::Path(_) | Request::Session(..));
        if is_gone {
            state.answer(&wait, wait.request.failed(gone()));
        }
    }
    assert!(
        matches!(state.view(), View::Unknown(_)),
        "{:?}",
        state.view()
    );
    assert_eq!(state.beside(), Some(chat(quiet())));
    let kept: Vec<_> = state.unsent().map(|it| it.text()).collect();
    assert_eq!(kept, ["half"]);
}

/// A new chat goes on beside the view as its session is made, and nothing asks for the focus: the person types on.
#[test]
fn a_new_chat_goes_on_where_it_was_begun() {
    let world = World::new();
    let new = Location::Sessions(context(TOUR));
    let mut state = both(&world, new.clone());
    assert_eq!(state.selected(), context(PSYOPS));
    run(&mut state, [write("begin")]);
    let send = does(&state, &Focus::Chat(InView::Send)).unwrap();
    assert_eq!(send, say(Address::New(context(TOUR)), "begin"));
    run(&mut state, [send, write("and more")]);
    let post = posts(&state).remove(0);
    // They look at the item meanwhile, and are there still once the session is made.
    world.run(&mut state, open(PLAIN));
    state.take();
    let made = fixture::session(&numbered(900)).replace(SHARE_ID, &context(TOUR).to_string());
    let made = parse::<Session>(&made);
    let there = Location::Session {
        context: context(TOUR),
        session: made.id,
        agent: None,
    };
    hear(&mut state, &post, [Heard::Made(made)]);
    assert_eq!(places(&state), (of_item(PLAIN), Some(there)));
    assert_eq!(state.draft(), "and more");
    assert_eq!(state.take().focus, None);
    assert_eq!(state.area(), Some(Area::Files));
}

/// Nothing tells a new chat beside the view that its context is gone, but the message that is refused. Its words come back to where
/// they were written, and the view stays.
#[test]
fn the_words_of_a_new_chat_come_back_whose_context_is_gone() {
    let world = World::new();
    let new = Location::Sessions(context(TOUR));
    let mut state = both(&world, new.clone());
    run(&mut state, [write("begin")]);
    let events = the_events(&state);
    let is_gone = Happening::ContextDeleted(context(TOUR));
    hear(&mut state, &events, [happened(is_gone)]);
    world.settle(&mut state);
    let send = does(&state, &Focus::Chat(InView::Send)).unwrap();
    run(&mut state, [send]);
    assert_eq!(state.draft(), "");
    let post = posts(&state).remove(0);
    let refused = Heard::Refused(Trouble::Failed(gone()));
    hear(&mut state, &post, [refused]);
    assert_eq!(state.draft(), "begin");
    assert!(state.returned().is_some());
    assert_eq!(places(&state), (of_item(PLAIN), Some(new)));
}

/// Who opens a chat goes to it, wherever they were, and who turns to another of its agents stays at the choice of these.
#[test]
fn the_focus_goes_to_a_chat_that_is_opened_and_stays_at_the_choice_of_its_agents() {
    let world = World::new();
    let mut state = both(&world, Location::Chats);
    world.run(&mut state, Command::Open(chat(waiting())));
    assert_eq!(state.take().focus, Some(Focus::Chat(InView::Top)));
    let side = Location::Session {
        context: context(PSYOPS),
        session: waiting(),
        agent: Some(agent()),
    };
    world.run(&mut state, Command::Open(side.clone()));
    assert_eq!(state.beside(), Some(side));
    assert_eq!(state.take().focus, None);
}

/// The key of the chats leads to them, and from there to the list of all, as the way there does with room for one.
#[test]
fn the_ways_lead_to_what_shows_and_from_there_to_where_that_begins() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    let item = Location::read(&of_item(PLAIN));
    assert_eq!(state.area(), Some(Area::Chats));
    assert_eq!(state.way_to(Area::Files), item);
    assert_eq!(state.way_to(Area::Chats), Location::Chats);
    world.run(&mut state, Command::Open(item));
    assert_eq!(state.area(), Some(Area::Files));
    assert_eq!(state.way_to(Area::Chats), chat(quiet()));
    let files = Location::Context(context(PSYOPS));
    assert_eq!(state.way_to(Area::Files), files);
    assert!(!state.pane_has_chats());
}

/// A chat that is deleted leaves the list of all in its place, and the view as it was.
#[test]
fn a_chat_that_is_deleted_leaves_the_list_beside_the_view() {
    let world = World::new();
    let mut state = both(&world, chat(quiet()));
    let begin = does(&state, &Focus::Chat(InView::Delete)).unwrap();
    assert_eq!(
        begin,
        Command::Begin(Task::DeleteChat(context(PSYOPS), quiet()))
    );
    world.run(&mut state, begin);
    let confirm = does(&state, &Focus::Dialog(InDialog::Confirm)).unwrap();
    world.run(&mut state, confirm);
    assert_eq!(places(&state), (of_item(PLAIN), Some(Location::Chats)));
    assert!(state.dialog().is_none());
}

/// The chats' list is read while it stands there, and only then.
#[test]
fn the_list_of_the_chats_is_read_beside_the_view() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let reads = |state: &State| {
        let waits = state.waits_for();
        waits
            .iter()
            .any(|it| matches!(it.request, Request::Conversations(..)))
    };
    run(
        &mut state,
        [Command::SetAreas(Areas::Both, Focus::Elsewhere)],
    );
    assert_eq!(state.beside(), Some(Location::Chats));
    assert_eq!(state.location(), Location::read(&of_item(PLAIN)));
    assert!(reads(&state));
    world.settle(&mut state);
    run(&mut state, [Command::Open(chat(quiet()))]);
    assert!(!state.shows_conversations());
    let answers = state.waits_for().into_iter();
    let own = answers
        .filter(|it| matches!(it.request, Request::Session(..)))
        .collect::<Vec<_>>();
    assert_eq!(own.len(), 1);
    let read = world.answer(&own[0].request);
    assert!(matches!(&read, Some(Answer::Session(it)) if matches!(**it, Ok(Transcript { .. }))));
}

/// The list has its own ways to find a chat beside the view too, by the same controls. Escape empties the field there, and stops
/// nothing, as no chat is open. A chat that was found opens beside the view, which stays.
#[test]
fn a_chat_is_found_in_the_list_beside_the_view() {
    let world = World::new();
    let mut state = both(&world, Location::Chats);
    let view = state.view_place();
    let field = Focus::Chat(InView::FindChat);
    let within = Focus::Chat(InView::ChatsWithin);
    assert_eq!(
        does(&state, &within),
        Some(Command::Begin(Task::LookWithin))
    );
    assert_eq!(state.control(&Focus::View(InView::FindChat)), None);
    assert_eq!(state.left_by(&field), None);
    world.run(
        &mut state,
        Command::Write(Field::Chats, "nowhere at all".to_owned()),
    );
    assert!(state.finds_no_chat());
    let empty = Command::Write(Field::Chats, String::new());
    assert_eq!(state.left_by(&field), Some(Ok(empty.clone())));
    let clear = Focus::Chat(InView::ClearChats);
    assert_eq!(does(&state, &clear), Some(empty.clone()));
    world.run(&mut state, empty);
    let first = state.conversations().unwrap().entries().iter().flatten();
    let first = first.map(|it| it.session.id).next().unwrap();
    let open = does(&state, &Focus::Chat(InView::Session(first))).unwrap();
    world.run(&mut state, open);
    assert_eq!(places(&state), (view.to_string(), Some(chat(first))));
}
