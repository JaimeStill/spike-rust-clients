//! What an event makes old, and how it is read again.

use crate::support;

use crate::support::Frame;
use crate::support::chat::{
    chat_path, damaged, ended, happened, here, paused, posts, quiet, said, say, the_events, waiting,
};
use crate::support::states::{at, of_item, run};
use crate::support::{
    FAILED, PLAIN, PSYOPS, ROOT, SHARE, TAPES, TOUR, World, ZULU, context, drawn, item, name,
    silence,
};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::events::{Happening, Heard as Told, Put};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::DIGEST;
use mikoshi_fixture::chat::{answered, asked, turn};
use mikoshi_state::command::{Change, Command, Field, Refusal, RuleEdit, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Pace, Request, Wait};
use mikoshi_state::state::{Live, Start, State};
use mikoshi_state::tree::TreeId;
use mikoshi_state::view::View;

fn hear(state: &mut State, heard: Heard) {
    let events = the_events(state);
    state.hear(&events, heard);
}

fn requests(state: &State) -> Vec<Request> {
    let waits = state.waits_for().into_iter();
    waits.map(|wait| wait.request).collect()
}

fn renamed(number: u32, parent: ContextId) -> Happening {
    Happening::ContextPut {
        context: context(number),
        parent: Some(parent),
        how: Put::Renamed,
    }
}

fn turned() -> Happening {
    Happening::Turn {
        context: context(PSYOPS),
        session: quiet(),
    }
}

#[test]
fn a_read_sent_before_an_event_is_never_the_last_word() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    hear(&mut state, happened(turned()));
    let [early] = state.waits_for().try_into().unwrap();
    assert_eq!(early.pace, Pace::Calm);
    let old = world.answer(&early.request).unwrap();
    let kept = turn(3, &[asked("and now?"), answered("gone")]);
    world.keeps(quiet(), |held| held.turns.push(kept));
    hear(&mut state, happened(turned()));
    assert_eq!(
        state.waits_for(),
        std::slice::from_ref(&early),
        "it goes on"
    );
    state.answer(&early, old);
    let [late] = state.waits_for().try_into().unwrap();
    assert!(late.turn > early.turn);
    world.give(&mut state, &late);
    assert!(said(&state, quiet(), None).ends_with("and now?|gone"));
    assert_eq!(state.waits_for(), []);
}

/// The way down to the selected context may be read for something else than its place over the view, as here to say on what a
/// call that waits works. An answer to that from before an event isn't taken for a newer one either.
#[test]
fn a_path_that_is_read_for_something_else_as_an_event_comes_is_read_once_more() {
    let world = World::new();
    let mut state = world.open(&at(TOUR));
    run(
        &mut state,
        [Command::Open(Location::read(&chat_path(waiting())))],
    );
    let id = state.selected();
    let is_read = std::cell::Cell::new(false);
    state.settle_with(|request| match request {
        Request::Path(it) if *it == id && is_read.replace(true) => None,
        _ => world.answer(request),
    });
    assert!(state.path().shown().is_some());
    let look = |state: &State| {
        let waits = state.waits_for().into_iter();
        let own = waits.filter(|it| it.request == Request::Path(id));
        own.collect::<Vec<_>>()
    };
    let [early] = look(&state).try_into().unwrap();
    let old = world.answer(&early.request).unwrap();
    let renames = &world.store.contexts;
    renames.rename(&id.to_string(), "phantoms").unwrap();
    let put = Happening::ContextPut {
        context: id,
        parent: None,
        how: Put::Renamed,
    };
    hear(&mut state, happened(put));
    assert_eq!(look(&state), std::slice::from_ref(&early), "it goes on");
    state.answer(&early, old);
    let [late] = look(&state).try_into().unwrap();
    assert!(late.turn > early.turn);
    world.settle(&mut state);
    let shown = state.path().shown().unwrap();
    assert_eq!(shown.names().last().unwrap().as_str(), "phantoms");
}

/// The service does each late, after its answer was lost and as it is being looked for. The answer to that look was sent
/// before, so a person who heard of it that it wasn't done would be told something false.
#[test]
fn a_look_that_was_sent_before_an_event_says_nothing_of_a_change_in_doubt() {
    let tour = context(TOUR);
    let there = mikoshi_domain::contexts::Move {
        parent: context(SHARE),
        name: None,
    };
    let rule = NewRule {
        tool: "search".to_owned(),
        effect: Effect::Deny,
        only: None,
    };
    let put = |how| Happening::ContextPut {
        context: tour,
        parent: Some(ROOT),
        how,
    };
    for (path, change, event, did) in [
        (
            at(TOUR),
            Change::RenameContext(tour, name("tours")),
            Some(put(Put::Renamed)),
            "Renamed tour to tours.",
        ),
        (
            at(PSYOPS),
            Change::RenameContext(tour, name("tours")),
            Some(put(Put::Renamed)),
            "It is called tours now.",
        ),
        (
            at(TOUR),
            Change::MoveContext(tour, there),
            Some(put(Put::Moved)),
            "Moved tour.",
        ),
        (
            at(TOUR),
            Change::AddRule(tour, rule),
            Some(Happening::Rules(tour)),
            "The rule was added.",
        ),
        (
            chat_path(quiet()),
            Change::SaveSession(context(PSYOPS), quiet(), true),
            // No event tells of that, but one that can't be read may.
            None,
            "Saved the session.",
        ),
    ] {
        let world = World::new();
        let mut state = world.open(&path);
        assert_eq!(state.run(Command::Change(change.clone())), Ok(()));
        let is_change = |it: &Wait| matches!(it.request, Request::Change(..));
        let sent = state.waits_for().into_iter().find(is_change).unwrap();
        state.answer(&sent, sent.request.failed(silence()));
        state.told();
        let olds = state.waits_for().into_iter();
        let olds: Vec<_> = olds
            .map(|it| (world.answer(&it.request).unwrap(), it))
            .collect();
        world.answer(&sent.request).unwrap();
        hear(&mut state, event.map_or_else(damaged, happened));
        for (old, early) in olds {
            state.answer(&early, old);
        }
        assert_eq!(state.told(), [""; 0], "{change:?}");
        world.settle(&mut state);
        assert_eq!(state.told(), [did], "{change:?}");
        assert!(state.notices().is_empty(), "{change:?}");
    }
}

/// The one answer is then for more than it was when the event came: the walk of `focus` found it (seed 523).
#[test]
fn what_is_opened_while_an_old_read_of_it_is_under_way_for_something_else_is_read_once_more() {
    let world = World::new();
    // Its sub-agent works in the tour, and is said to.
    let mut state = world.open(&chat_path(quiet()));
    let tour = context(TOUR);
    hear(&mut state, damaged());
    let is_its = |it: &Wait| it.request == Request::Path(tour);
    let early = state.waits_for().into_iter().find(is_its).unwrap();
    let old = world.answer(&early.request).unwrap();
    let renames = &world.store.contexts;
    renames.rename(&tour.to_string(), "tours").unwrap();
    hear(&mut state, happened(renamed(TOUR, ROOT)));
    run(&mut state, [Command::Open(Location::read(&at(TOUR)))]);
    state.answer(&early, old);
    world.settle(&mut state);
    let shown = state.path().shown().unwrap();
    assert_eq!(shown.names().last().unwrap().as_str(), "tours");

    // And a session, which is read to know whether it was saved.
    let world = World::new();
    let mut state = saved_in_doubt(&world);
    let quiet_chat = Location::read(&chat_path(quiet()));
    world.settle(&mut state);
    world.run(&mut state, Command::Open(Location::read("/")));
    hear(&mut state, damaged());
    let early = its_read(&state);
    let old = world.answer(&early.request).unwrap();
    let kept = turn(3, &[asked("and now?"), answered("gone")]);
    world.keeps(quiet(), |held| held.turns.push(kept));
    hear(&mut state, happened(turned()));
    run(&mut state, [Command::Open(quiet_chat)]);
    state.answer(&early, old);
    world.settle(&mut state);
    assert!(said(&state, quiet(), None).ends_with("and now?|gone"));
}

/// Which contexts an answer names isn't known before it comes, so it may be any. Here of the rules of a context, and of what
/// loses an item that is to be deleted.
#[test]
fn names_that_are_first_read_as_a_context_is_renamed_are_read_once_more() {
    for (path, task) in [
        (at(PSYOPS), Task::EditRules),
        (of_item(PLAIN), Task::DeleteItem),
    ] {
        let world = World::new();
        let mut state = world.open(&path);
        run(&mut state, [Command::Begin(task)]);
        let names = |state: &State| {
            let is_its = |it: &Wait| matches!(it.request, Request::Rules(_) | Request::Names(..));
            state.waits_for().into_iter().find(is_its)
        };
        let early = names(&state).unwrap();
        let old = world.answer(&early.request).unwrap();
        hear(&mut state, happened(renamed(ZULU, ROOT)));
        state.answer(&early, old);
        let late = names(&state).unwrap_or_else(|| panic!("{task:?} isn't read again"));
        assert!(late.turn > early.turn);
        world.settle(&mut state);
    }
}

/// What a context is called where only its name shows: a call's always-allow line, and the way an upload goes.
#[test]
fn a_name_that_was_read_before_an_event_is_read_once_more() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    hear(&mut state, damaged());
    let is_its = |it: &Wait| it.request == Request::Path(context(PSYOPS));
    let its = |state: &State| {
        state
            .waits_for()
            .into_iter()
            .filter(is_its)
            .collect::<Vec<_>>()
    };
    let [early] = its(&state).try_into().unwrap();
    let old = world.answer(&early.request).unwrap();
    let renames = &world.store.contexts;
    renames
        .rename(&context(PSYOPS).to_string(), "phantoms")
        .unwrap();
    hear(&mut state, happened(renamed(PSYOPS, context(SHARE))));
    assert_eq!(its(&state), std::slice::from_ref(&early), "it goes on");
    state.answer(&early, old);
    assert!(state.called(context(PSYOPS)).to_string().contains("psyops"));
    world.settle(&mut state);
    let called = state.called(context(PSYOPS)).to_string();
    assert!(called.contains("phantoms"), "{called}");
}

/// A session that shows, whose save was lost on its way: it is in doubt, and nothing is read any more.
fn saved_in_doubt(world: &World) -> State {
    let mut state = world.open(&chat_path(quiet()));
    let save = Change::SaveSession(context(PSYOPS), quiet(), true);
    run(&mut state, [Command::Change(save)]);
    state.settle_with(|request| match request {
        Request::Change(..) => Some(request.failed(silence())),
        _ => None,
    });
    state
}

/// The one read of the session that is under way.
fn its_read(state: &State) -> Wait {
    let waits = state.waits_for().into_iter();
    let mut own = waits.filter(|it| matches!(it.request, Request::Session(..)));
    match (own.next(), own.next()) {
        (Some(one), None) => one,
        other => panic!("not one read: {other:?}"),
    }
}

/// The session is read here to say whether it was saved, and not for what shows of it.
#[test]
fn a_session_that_is_read_for_a_change_in_doubt_as_an_event_comes_is_read_once_more() {
    let world = World::new();
    let mut state = saved_in_doubt(&world);
    let early = its_read(&state);
    let old = world.answer(&early.request).unwrap();
    let kept = turn(3, &[asked("and now?"), answered("gone")]);
    world.keeps(quiet(), |held| held.turns.push(kept));
    hear(&mut state, happened(turned()));
    // Also where nobody asks any more for what it was read for.
    let mut other = state.clone();
    other.answer(&early, old);
    world.settle(&mut other);
    assert!(said(&other, quiet(), None).ends_with("and now?|gone"));
    let notices = state.notices();
    let [(key, _)] = notices.iter().collect::<Vec<_>>().try_into().unwrap();
    let dismiss = Command::Dismiss(key.clone());
    state.run(dismiss).unwrap();
    world.settle(&mut state);
    assert!(said(&state, quiet(), None).ends_with("and now?|gone"));
}

/// And here for what shows of it, as something comes that may tell what became of the change. The person writes meanwhile, so
/// that it isn't read for that any more.
#[test]
fn a_change_in_doubt_is_looked_for_anew_where_the_session_was_being_read_as_an_event_came() {
    let world = World::new();
    let mut state = saved_in_doubt(&world);
    world.settle(&mut state);
    let told = state.told();
    assert!(told.last().unwrap().contains("isn't saved"), "{told:?}");
    hear(&mut state, happened(turned()));
    let early = its_read(&state);
    let old = world.answer(&early.request).unwrap();
    world.chats.borrow_mut().save(quiet(), true);
    hear(&mut state, damaged());
    run(&mut state, [say(here(quiet()), "and?")]);
    state.answer(&early, old);
    world.settle(&mut state);
    let told = state.told();
    assert_eq!(told.last().unwrap(), "Saved the session.", "{told:?}");
}

#[test]
fn a_burst_of_events_is_one_read_under_way_and_one_after_it() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let burst = |state: &mut State| {
        for _ in 0..500 {
            hear(state, happened(Happening::Ingest(DIGEST.parse().unwrap())));
            hear(state, happened(renamed(TAPES, context(PSYOPS))));
            hear(state, damaged());
        }
    };
    burst(&mut state);
    let first = state.waits_for();
    burst(&mut state);
    assert_eq!(state.waits_for(), first, "nothing under way starts anew");
    let mut reads = 0;
    while let Some(wait) = state.waits_for().first().cloned() {
        world.give(&mut state, &wait);
        reads += 1;
    }
    assert_eq!(reads, 2 * first.len());
}

#[test]
fn a_branch_read_again_shows_as_far_as_before() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::ReadMore(TreeId::Side, ROOT));
    let before = drawn(&state);
    assert_eq!(before.last().unwrap(), "  +zulu", "two pages");
    for _ in 0..2 {
        hear(&mut state, happened(renamed(TOUR, ROOT)));
        while let Some(wait) = state.waits_for().first().cloned() {
            assert_eq!(drawn(&state).len() - before.len(), 1, "and that it reads");
            world.give(&mut state, &wait);
            assert!(drawn(&state).len() >= before.len(), "{:?}", wait.request);
        }
        assert_eq!(drawn(&state), before);
    }
    hear(&mut state, happened(renamed(TOUR, ROOT)));
    let mut waits = state.waits_for().into_iter();
    let wait = waits.find(|it| matches!(it.request, Request::Children(_, ROOT, _)));
    world.give(&mut state, &wait.unwrap());
    world.run(&mut state, Command::Reload);
    assert_eq!(drawn(&state), before, "one that was begun is begun again");
}

type IsIt = Box<dyn Fn(&Request) -> bool>;

#[test]
fn an_event_reads_again_what_it_concerns_and_nothing_else() {
    let session = Request::Session(context(PSYOPS), quiet());
    let list = at(PSYOPS);
    let chat = chat_path(quiet());
    let tour = renamed(TOUR, ROOT);
    let other = Happening::Turn {
        context: context(PSYOPS),
        session: waiting(),
    };
    let put = |session| Happening::SessionPut {
        context: context(PSYOPS),
        session,
    };
    let gone = Happening::SessionDeleted {
        context: context(PSYOPS),
        session: quiet(),
    };
    let chats = format!("{list}/chat");
    let own = session.clone();
    let is_quiet = move |it: &Request| *it == own;
    let is_chats = |it: &Request| matches!(it, Request::Sessions(..));
    let is_children = |of: ContextId| move |request: &Request| matches!(request, Request::Children(TreeId::Side, id, _) if *id == of);
    let cases: Vec<(&str, Happening, Vec<IsIt>)> = vec![
        (&chat, turned(), vec![Box::new(move |it| *it == session)]),
        (&chat, other, vec![]),
        (&chat, put(quiet()), vec![Box::new(is_quiet.clone())]),
        (&chat, put(waiting()), vec![]),
        (&chat, gone, vec![Box::new(is_quiet.clone())]),
        (
            &chat,
            Happening::Asks(quiet()),
            vec![Box::new(is_quiet.clone())],
        ),
        (&chat, Happening::Asks(waiting()), vec![]),
        (&chats, put(waiting()), vec![Box::new(is_chats)]),
        (&chat, Happening::Rules(ROOT), vec![]),
        (&chat, Happening::ItemMade(item(1)), vec![]),
        (
            &chat,
            Happening::Decided {
                session: waiting(),
                rules: Vec::new(),
            },
            vec![],
        ),
        (
            &chat,
            tour.clone(),
            vec![
                Box::new(is_children(ROOT)),
                // Its sub-agent works there, and is said to.
                Box::new(|it| *it == Request::Path(context(TOUR))),
            ],
        ),
        (
            &list,
            tour,
            vec![
                Box::new(|it| matches!(it, Request::Covered(..))),
                Box::new(is_children(ROOT)),
            ],
        ),
        (
            &list,
            Happening::Placed {
                item: item(9),
                context: context(TOUR),
            },
            vec![Box::new(|it| matches!(it, Request::Covered(..)))],
        ),
    ];
    for (path, what, expected) in cases {
        let world = World::new();
        let mut state = world.open(path);
        hear(&mut state, happened(what.clone()));
        let asked = requests(&state);
        assert_eq!(asked.len(), expected.len(), "{path} {what:?}: {asked:?}");
        for is_it in expected {
            assert!(asked.iter().any(is_it), "{path} {what:?}: {asked:?}");
        }
    }
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    hear(&mut state, happened(Happening::ItemDeleted(item(FAILED))));
    assert_eq!(requests(&state), []);
    hear(&mut state, happened(Happening::ItemDeleted(item(PLAIN))));
    assert_eq!(requests(&state), [Request::Item(item(PLAIN))]);
}

/// All that the service holds is another by then, and no other event tells of each thing.
#[test]
fn a_reset_of_the_service_reads_everything_that_shows() {
    let world = World::new();
    let [mut reset, mut missed] = [0; 2].map(|_| world.open(&chat_path(quiet())));
    hear(&mut reset, happened(Happening::Reset));
    hear(&mut missed, damaged());
    let (reset, missed) = (requests(&reset), requests(&missed));
    assert!(!reset.is_empty());
    // In whatever order the tree has its branches.
    assert_eq!(reset.len(), missed.len(), "{reset:?}");
    assert!(missed.iter().all(|it| reset.contains(it)), "{reset:?}");
}

#[test]
fn the_events_of_an_answer_that_streams_here_wait_for_its_end() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    state.hear(&post, Heard::Started);
    hear(&mut state, happened(turned()));
    hear(&mut state, damaged());
    let is_chat = |request: &Request| matches!(request, Request::Session(..));
    assert!(!requests(&state).iter().any(is_chat));
    state.hear(&post, ended(Ending::Done));
    let mut reads = 0;
    while let Some(wait) = state.waits_for().first().cloned() {
        reads += usize::from(is_chat(&wait.request));
        world.give(&mut state, &wait);
    }
    assert_eq!(reads, 1);
}

#[test]
fn a_context_that_moved_leaves_the_branch_it_was_in() {
    let world = World::new();
    let mut state = world.open("/");
    let moved = Change::MoveContext(
        context(TOUR),
        mikoshi_domain::contexts::Move {
            parent: context(SHARE),
            name: None,
        },
    );
    world.answer(&Request::Change(moved, None)).unwrap();
    hear(
        &mut state,
        happened(Happening::ContextPut {
            context: context(TOUR),
            parent: Some(context(SHARE)),
            how: Put::Moved,
        }),
    );
    world.settle(&mut state);
    assert_eq!(drawn(&state), ["-root", "  +share", "  views", "  more"]);
}

#[test]
fn an_event_neither_waits_for_a_dialog_nor_closes_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(
        &mut state,
        [
            Command::Begin(Task::RenameContext),
            Command::Write(Field::Name, "half".into()),
        ],
    );
    let dialog = state.dialog().cloned();
    state.take();
    let kept = turn(3, &[asked("and now?")]);
    world.keeps(quiet(), |held| held.turns.push(kept));
    for heard in [happened(turned()), damaged()] {
        hear(&mut state, heard);
        world.settle(&mut state);
    }
    assert!(said(&state, quiet(), None).ends_with("and now?"));
    // The dialog stays as it was, and nothing asks to move the focus out of it.
    assert_eq!(state.dialog().cloned(), dialog);
    assert_eq!(state.take().focus, None);
}

#[test]
fn only_a_connection_that_missed_something_reads_everything_again() {
    let world = World::new();
    let mut state = State::new(Start {
        location: Location::read(&format!("{}/chat", at(PSYOPS))),
        ..Start::in_zone(Zone::UTC)
    });
    world.settle(&mut state);
    assert_eq!(state.live(), &Live::Waiting);
    let connected = |missed| Heard::Events(Told::Connected { missed });
    hear(&mut state, connected(false));
    assert_eq!((state.live(), requests(&state)), (&Live::Connected, vec![]));
    hear(&mut state, Heard::Events(Told::Lost(support::gone())));
    assert_eq!(state.live(), &Live::Lost(support::gone()));
    hear(&mut state, connected(true));
    let asked = requests(&state);
    assert!(asked.contains(&Request::Path(context(PSYOPS))));
    assert!(asked.iter().any(|it| matches!(it, Request::Sessions(..))));
    let open = [ROOT, context(SHARE)];
    let branches = open.map(|id| {
        let mut asked = asked.iter();
        asked.any(|it| matches!(it, Request::Children(_, of, _) if *of == id))
    });
    assert_eq!(branches, [true; 2]);
}

#[test]
fn the_work_that_listens_is_started_again_by_hand_alone() {
    let world = World::new();
    let mut state = world.open("/");
    hear(&mut state, Heard::Lost);
    assert_eq!((state.live(), state.listens()), (&Live::Ended, vec![]));
    world.run(&mut state, Command::Reload);
    assert_eq!(state.listens().len(), 1);
}

#[test]
fn a_list_that_was_read_on_is_as_long_after_an_event() {
    let world = World::new();
    let mut state = world.open(&format!("{}/chat", at(PSYOPS)));
    let count = |state: &State| {
        let View::Sessions(view) = state.view() else {
            panic!("{:?}", state.view());
        };
        view.sessions().entries().len()
    };
    assert_eq!(count(&state), 2);
    world.run(&mut state, Command::ReadOlder);
    assert_eq!(count(&state), 3);
    for _ in 0..30 {
        world.chats.borrow_mut().make();
    }
    hear(&mut state, happened(turned()));
    assert_eq!(count(&state), 3, "what was there shows meanwhile");
    world.settle(&mut state);
    world.run(&mut state, Command::ReadOlder);
    for _ in 0..12 {
        world.run(&mut state, Command::ReadOlder);
    }
    let before = count(&state);
    assert!(before > 20, "{before}");
    hear(&mut state, happened(turned()));
    world.settle(&mut state);
    assert_eq!(count(&state), before);
}

#[test]
fn a_command_after_an_event_asks_for_everything_anew() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    hear(&mut state, damaged());
    let before = state.waits_for();
    let rename = Change::RenameContext(context(TAPES), name("reels"));
    run(&mut state, [Command::Change(rename)]);
    let sends = state.waits_for().remove(0);
    world.give(&mut state, &sends);
    let after = state.waits_for();
    assert!(after.iter().all(|wait| !before.contains(wait)));
    assert!(after.iter().all(|wait| wait.pace == Pace::Now));
    world.settle(&mut state);
    let side = Location::read(&format!("{}?agent={}", chat_path(waiting()), paused()));
    world.run(&mut state, Command::Open(side));
}

/// What another client deletes is chosen no more for a rule either, so that no rule is written for what isn't there. Until
/// then the tree marks it.
#[test]
fn what_a_rule_is_to_be_about_is_marked_until_it_is_gone() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let edit = Command::EditRule;
    let tool = RuleEdit::Tool("start_subagent".to_owned());
    world.run(&mut state, edit(tool));
    world.run(&mut state, edit(RuleEdit::Effect(Effect::Allow)));
    assert_eq!(state.marked(TreeId::Target), None);
    world.run(&mut state, edit(RuleEdit::Target(context(TOUR))));
    assert_eq!(state.marked(TreeId::Target), Some(context(TOUR)));
    let command = |state: &State| state.dialog().unwrap().command(state.zone());
    assert!(command(&state).is_ok());
    world
        .store
        .contexts
        .delete(&context(TOUR).to_string(), 0)
        .unwrap();
    let gone = Happening::ContextDeleted(context(TOUR));
    hear(&mut state, happened(gone));
    world.settle(&mut state);
    assert_eq!(state.marked(TreeId::Target), None);
    let missing = Refusal::Unfinished("Choose a context.".to_owned());
    assert_eq!(command(&state), Err(missing));
}

/// What is chosen to move a context into is named as the tree has it by now, and is chosen no more once it is gone, so that
/// a move goes nowhere that the person can't see.
#[test]
fn what_is_chosen_to_move_into_is_called_as_it_is_now_until_it_is_gone() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS).to_string());
    world.run(&mut state, Command::Begin(Task::MoveContext));
    world.run(&mut state, Command::ChooseParent(context(TOUR)));
    let chosen = |state: &State| match state.dialog() {
        Some(Dialog::MoveContext { to, .. }) => to.chosen().map(|it| it.to_string()),
        other => panic!("{other:?}"),
    };
    let ready = |state: &State| state.dialog().unwrap().command(state.zone()).is_ok();
    assert_eq!(chosen(&state).as_deref(), Some("tour"));
    let id = context(TOUR).to_string();
    world.store.contexts.rename(&id, "toured").unwrap();
    hear(&mut state, happened(renamed(TOUR, ROOT)));
    world.settle(&mut state);
    assert_eq!(chosen(&state).as_deref(), Some("toured"));
    assert!(ready(&state));
    world.store.contexts.delete(&id, 0).unwrap();
    let gone = Happening::ContextDeleted(context(TOUR));
    hear(&mut state, happened(gone));
    world.settle(&mut state);
    assert_eq!(chosen(&state), None);
    assert!(!ready(&state));
}
