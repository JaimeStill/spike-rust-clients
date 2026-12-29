//! The list of every context's chats.

use crate::support::chat::{
    chat_path, damaged, ended, happened, here, plain, posts, quiet, renames, run_all, say,
    the_events, waiting,
};
use crate::support::states::run;
use crate::support::{
    Frame, PSYOPS, ROOT, SHARE, TOUR, World, ZULU, context, gone, item, name, refusal, silence,
};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::events::{Happening, Heard as Told, Put};
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::sessions::Kept;
use mikoshi_state::area::Areas;
use mikoshi_state::command::{Change, Command, Refusal, Task};
use mikoshi_state::focus::Focus;
use mikoshi_state::kit::list::Rest;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Pace, Request, Wait};
use mikoshi_state::state::State;

const SHOW: Command = Command::Open(Location::Chats);
const HIDE: Command = Command::Open(Location::HOME);

/// A world whose three sessions were last active in this order: the one that waits, the quiet one, and the plain one, which
/// is in tour.
fn world() -> World {
    let world = World::new();
    is_active(&world, waiting(), "2026-12-28T12:00:00Z");
    is_active(&world, quiet(), "2026-12-28T11:00:00Z");
    is_active(&world, plain(), "2026-12-28T10:00:00Z");
    with(&world, plain(), |it| it.context = context(TOUR).to_string());
    world
}

fn with(world: &World, session: SessionId, change: impl FnOnce(&mut Kept)) {
    let mut sessions = world.store.sessions.lock().unwrap();
    let id = session.to_string();
    change(sessions.all.iter_mut().find(|it| it.id == id).unwrap());
}

fn is_active(world: &World, session: SessionId, at: &str) {
    with(world, session, |it| it.active = at.to_owned());
}

fn hear(state: &mut State, heard: Heard) {
    let events = the_events(state);
    state.hear(&events, heard);
}

/// The chats that are listed, by their ids.
fn listed(state: &State) -> Vec<SessionId> {
    let list = state.conversations().unwrap().entries().iter();
    let ids = list.map(|it| match it {
        Ok(conversation) => Some(conversation.session.id),
        Err(unreadable) => unreadable.id,
    });
    ids.flatten().collect()
}

fn reads(state: &State) -> Vec<Wait> {
    let waits = state.waits_for().into_iter();
    let own = waits.filter(|it| matches!(it.request, Request::Conversations(..)));
    own.collect()
}

fn is_lacking(state: &State) -> bool {
    let rest = state.conversations().unwrap().rest();
    matches!(rest, Rest::Failed(_, Error::Lacks(Lack::Conversations)))
}

#[test]
fn the_chats_of_every_context_show_the_latest_first_a_page_at_a_time() {
    let world = world();
    let mut state = world.open("/");
    assert_eq!(state.conversations(), None, "nobody asked for them");
    assert_eq!(reads(&state), []);
    assert_eq!(
        state.check(&Command::ReadMoreConversations),
        Err(Refusal::NotThere)
    );
    world.run(&mut state, SHOW);
    assert_eq!(listed(&state), [waiting(), quiet()]);
    let list = state.conversations().unwrap();
    let first = list.entries()[0].as_ref().unwrap();
    let path = first.path.iter().map(|it| it.id);
    let way = [ROOT, context(SHARE), context(PSYOPS)];
    assert_eq!(path.collect::<Vec<_>>(), way);
    let waits = list.entries().iter().flatten().map(|it| it.needs_decision);
    assert_eq!(waits.collect::<Vec<_>>(), [true, false]);
    world.run(&mut state, Command::ReadMoreConversations);
    assert_eq!(listed(&state), [waiting(), quiet(), plain()]);
    assert_eq!(state.conversations().unwrap().rest(), &Rest::End);
    assert_eq!(
        state.check(&Command::ReadMoreConversations),
        Err(Refusal::NotThere)
    );
}

/// The UI tells what the layout has, whatever is open on top.
#[test]
fn the_list_shows_beside_a_chat_as_the_layout_changes_under_a_dialog() {
    let world = world();
    let mut state = world.open(&chat_path(quiet()));
    world.run(&mut state, Command::Begin(Task::CreateContext));
    assert_eq!(state.check(&Command::Reload), Err(Refusal::Covered));
    assert!(!state.shows_conversations());
    world.run(
        &mut state,
        Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
    );
    assert!(state.shows_conversations());
    assert_eq!(listed(&state).len(), 2);
}

#[test]
fn an_event_of_a_chat_reads_the_list_again_as_far_as_it_was_read_while_it_shows() {
    let at = context(PSYOPS);
    let turned = |context, session| Happening::Turn { context, session };
    let renamed = |context, how| Happening::ContextPut {
        context,
        parent: Some(ROOT),
        how,
    };
    let made = mikoshi_fixture::chat::numbered(77).parse().unwrap();
    let cases = [
        (turned(at, waiting()), true),
        (
            Happening::SessionPut {
                context: context(ZULU),
                session: made,
            },
            true,
        ),
        (
            Happening::SessionDeleted {
                context: at,
                session: quiet(),
            },
            true,
        ),
        (Happening::Asks(quiet()), true),
        (
            Happening::Decided {
                session: waiting(),
                rules: Vec::new(),
            },
            true,
        ),
        // It is on the way to two of them.
        (renamed(context(SHARE), Put::Renamed), true),
        (renamed(context(SHARE), Put::Moved), true),
        (Happening::ContextDeleted(context(TOUR)), true),
        (Happening::Reset, true),
        // None is in this one.
        (renamed(context(ZULU), Put::Renamed), false),
        (Happening::ContextDeleted(context(ZULU)), false),
        (renamed(context(TOUR), Put::Made), false),
        (Happening::ItemMade(item(1)), false),
        (Happening::Rules(at), false),
    ];
    for (what, is_read) in cases {
        let world = world();
        let mut state = world.open("/");
        run_all(&world, &mut state, [SHOW, Command::ReadMoreConversations]);
        hear(&mut state, happened(what.clone()));
        let paces: Vec<_> = reads(&state).iter().map(|it| it.pace).collect();
        let expected = if is_read { vec![Pace::Calm] } else { vec![] };
        assert_eq!(paces, expected, "{what:?}");
        assert_eq!(listed(&state).len(), 3, "what was there shows meanwhile");
        world.settle(&mut state);
        assert_eq!(listed(&state).len(), 3, "{what:?}");
        world.run(&mut state, HIDE);
        hear(&mut state, happened(what.clone()));
        assert_eq!(reads(&state), [], "{what:?}");
    }
}

/// So a chat that something happens in comes to the top, and one that is gone goes.
#[test]
fn what_an_event_tells_of_shows_in_the_list() {
    let world = world();
    let mut state = world.open("/");
    run_all(&world, &mut state, [SHOW, Command::ReadMoreConversations]);
    is_active(&world, plain(), "2026-12-28T13:00:00Z");
    let session = plain();
    let context = context(TOUR);
    hear(&mut state, happened(Happening::Turn { context, session }));
    world.settle(&mut state);
    assert_eq!(listed(&state), [plain(), waiting(), quiet()]);
    let gone = |it: &Kept| it.id != session.to_string();
    world.store.sessions.lock().unwrap().all.retain(gone);
    hear(
        &mut state,
        happened(Happening::SessionDeleted { context, session }),
    );
    world.settle(&mut state);
    assert_eq!(listed(&state), [waiting(), quiet()]);
}

/// An answer that was sent before the event may not hold what it tells of.
#[test]
fn a_page_sent_before_an_event_is_never_the_last_word() {
    let world = world();
    let mut state = world.open("/");
    run(&mut state, [SHOW]);
    let [early] = reads(&state).try_into().unwrap();
    let old = world.answer(&early.request).unwrap();
    is_active(&world, plain(), "2026-12-28T13:00:00Z");
    hear(
        &mut state,
        happened(Happening::Turn {
            context: context(TOUR),
            session: plain(),
        }),
    );
    assert_eq!(reads(&state), std::slice::from_ref(&early), "it goes on");
    state.answer(&early, old.clone());
    assert_eq!(listed(&state), [waiting(), quiet()]);
    let [late] = reads(&state).try_into().unwrap();
    assert!(late.turn > early.turn);
    state.answer(&early, old);
    world.settle(&mut state);
    assert_eq!(listed(&state), [plain(), waiting()]);
}

/// Nothing reads it while it doesn't show. What happened meanwhile is read as it shows again, and what was asked for before it
/// was hidden doesn't answer that.
#[test]
fn a_list_that_shows_again_is_read_again_beneath_what_it_had() {
    let world = world();
    let mut state = world.open("/");
    run_all(&world, &mut state, [SHOW, Command::ReadMoreConversations]);
    run(&mut state, [Command::Reload]);
    let [early] = reads(&state).try_into().unwrap();
    let old = world.answer(&early.request).unwrap();
    run(&mut state, [HIDE]);
    assert_eq!(reads(&state), []);
    assert_eq!(
        state.check(&Command::ReadMoreConversations),
        Err(Refusal::NotThere)
    );
    is_active(&world, plain(), "2026-12-28T13:00:00Z");
    run(&mut state, [SHOW]);
    assert_eq!(listed(&state).len(), 3, "what it had shows at once");
    let [late] = reads(&state).try_into().unwrap();
    assert_eq!((late.pace, late.turn > early.turn), (Pace::Now, true));
    state.answer(&early, old);
    assert_eq!(reads(&state), [late]);
    world.settle(&mut state);
    assert_eq!(listed(&state), [plain(), waiting(), quiet()]);
    // To go there once more asks for it anew, as at any place.
    run(&mut state, [SHOW]);
    assert_eq!(reads(&state).len(), 1);
}

/// One control is named by its chat's id, so two rows of one chat would be one control in two places.
#[test]
fn a_chat_that_the_service_lists_twice_shows_once() {
    let world = world();
    let mut state = world.open("/");
    run(&mut state, [SHOW]);
    let [wait] = reads(&state).try_into().unwrap();
    let Some(Answer::Conversations(Ok(mut page))) = world.answer(&wait.request) else {
        panic!("no page");
    };
    let first = page.items[0].clone();
    page.items.push(first.clone());
    state.answer(&wait, Answer::Conversations(Ok(page)));
    assert_eq!(listed(&state), [waiting(), quiet()]);
    run(&mut state, [Command::ReadMoreConversations]);
    let [wait] = reads(&state).try_into().unwrap();
    let Some(Answer::Conversations(Ok(mut page))) = world.answer(&wait.request) else {
        panic!("no page");
    };
    page.items.insert(0, first);
    state.answer(&wait, Answer::Conversations(Ok(page)));
    assert_eq!(listed(&state), [waiting(), quiet(), plain()]);
}

/// The same of the sessions of one context.
#[test]
fn a_session_that_the_service_lists_twice_in_its_context_shows_once() {
    let world = World::new();
    let mut state = world.open("/");
    let place = format!("/contexts/{}/chat", context(PSYOPS));
    run(
        &mut state,
        [Command::Open(mikoshi_state::location::Location::read(
            &place,
        ))],
    );
    state.settle_with(|request| {
        let mut answer = world.answer(request);
        if let Some(Answer::Sessions(Ok(page))) = &mut answer {
            page.items.push(page.items[0].clone());
        }
        answer
    });
    let mikoshi_state::view::View::Sessions(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    assert_eq!(view.sessions().entries().len(), 2);
}

/// It says that it can't, and everything else goes on. No event asks it again, and what asks for all does.
#[test]
fn an_older_service_can_t_list_them_and_the_client_goes_on() {
    let world = world();
    world.store.sessions.lock().unwrap().is_older = true;
    let mut state = world.open(&chat_path(quiet()));
    world.run(&mut state, SHOW);
    assert!(is_lacking(&state));
    let Rest::Failed(_, why) = state.conversations().unwrap().rest() else {
        panic!("it was read");
    };
    let said = "This server can't list the chats of all contexts. It is older than this client.";
    assert_eq!(why.to_string(), said);
    assert_eq!(state.unreachable(), None);
    let turned = || {
        happened(Happening::Turn {
            context: context(PSYOPS),
            session: quiet(),
        })
    };
    hear(&mut state, turned());
    assert_eq!(reads(&state), []);
    world.settle(&mut state);
    run(&mut state, [say(here(quiet()), "hello")]);
    let post = posts(&state).remove(0);
    state.hear(&post, Heard::Started);
    state.hear(&post, ended(Ending::Done));
    assert_eq!(reads(&state), [], "nor does what is done here");
    world.settle(&mut state);
    // Another service may answer after an outage.
    world.store.sessions.lock().unwrap().is_older = false;
    hear(&mut state, Heard::Events(Told::Lost(gone())));
    hear(&mut state, Heard::Events(Told::Connected { missed: true }));
    world.settle(&mut state);
    assert_eq!(listed(&state).len(), 2);
    hear(&mut state, turned());
    assert_eq!(reads(&state).len(), 1);
}

#[test]
fn a_page_that_failed_is_read_again_by_hand_and_after_a_break() {
    let world = world();
    let failed = |state: &mut State| {
        world.run(state, SHOW);
        run(state, [Command::ReadMoreConversations]);
        let [wait] = reads(state).try_into().unwrap();
        state.answer(&wait, wait.request.failed(silence()));
        assert_eq!(listed(state), [waiting(), quiet()], "what was read stays");
        assert_eq!(reads(state), []);
    };
    type Again = fn(&mut State);
    let agains: [Again; 4] = [
        |state| run(state, [Command::ReadMoreConversations]),
        |state| run(state, [Command::Reload]),
        // A break too short to be told of.
        |state| hear(state, Heard::Events(Told::Connected { missed: false })),
        |state| hear(state, damaged()),
    ];
    for (index, again) in agains.into_iter().enumerate() {
        let mut state = world.open("/");
        failed(&mut state);
        again(&mut state);
        assert_eq!(reads(&state).len(), 1, "{index}");
        world.settle(&mut state);
        assert!(listed(&state).len() >= 2);
        assert!(!matches!(
            state.conversations().unwrap().rest(),
            Rest::Failed(..)
        ));
    }
    // What the service refuses isn't asked again by itself.
    let mut state = world.open("/");
    run(&mut state, [SHOW]);
    let [wait] = reads(&state).try_into().unwrap();
    state.answer(&wait, wait.request.failed(refusal(400, "no")));
    hear(&mut state, Heard::Events(Told::Connected { missed: false }));
    assert_eq!(reads(&state), []);
}

/// The answer to a new name has it in the list before the event that tells of it comes. Of the name that a session's first message gives
/// it none tells.
#[test]
fn what_is_done_here_shows_in_the_list_before_any_event() {
    let world = world();
    let mut state = world.open(&chat_path(quiet()));
    world.run(&mut state, SHOW);
    world.run(&mut state, Command::Change(renames(quiet(), "Ghosts")));
    let list = state.conversations().unwrap().entries();
    let name = list[1].as_ref().unwrap().session.name.as_deref();
    assert_eq!(name, Some("Ghosts"));
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    assert_eq!(reads(&state), []);
    state.hear(&post, Heard::Started);
    assert_eq!(reads(&state).len(), 1);
    world.settle(&mut state);
    state.hear(&post, ended(Ending::Done));
    assert_eq!(reads(&state).len(), 1);
}

/// A rename that is done here asks for everything anew, the list among it once its event has come.
#[test]
fn a_context_that_is_renamed_is_called_so_in_the_list() {
    let world = world();
    let mut state = world.open("/");
    world.run(&mut state, SHOW);
    let rename = Change::RenameContext(context(SHARE), name("ours"));
    world.run(&mut state, Command::Change(rename));
    hear(
        &mut state,
        happened(Happening::ContextPut {
            context: context(SHARE),
            parent: Some(ROOT),
            how: Put::Renamed,
        }),
    );
    world.settle(&mut state);
    let list = state.conversations().unwrap().entries();
    assert_eq!(list[0].as_ref().unwrap().path[1].name, "ours");
    assert!(!state.told().is_empty());
}
