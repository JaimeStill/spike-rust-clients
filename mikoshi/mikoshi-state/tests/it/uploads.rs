//! Uploads go on beside everything else, and each says where it stands.

use crate::support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::Frame;
use crate::support::chat::{happened, hear, the_events};
use crate::support::files::{Place, named, placed, sending, share, upload, uploads};
use crate::support::finished;
use crate::support::states::{at, run};
use crate::support::{
    PSYOPS, ROOT, SHARE, TAPES, TOUR, VIEWS, World, context, item, refusal, silence,
};
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::time::Zone;
use mikoshi_domain::uploads::{Cancelled, Doing, Reached, Sent};
use mikoshi_fixture::answers::SHARE as SHARED;
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::store::Store;
use mikoshi_fixture::uploads::Fault;
use mikoshi_state::app::App;
use mikoshi_state::command::{Change, Command, NoticeKey, Pick, Refusal, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::disk::{Left, Noted};
use mikoshi_state::focus::{Focus, InDialog, InHeader, InNotices};
use mikoshi_state::handed::{Handed, NotTaken, shown};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Source, Wait};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::tree::{RowKey, TreeId};
use mikoshi_state::uploads::{Stage, UploadId};
use native_core::error::Error as ServiceError;
use native_http::upload::Ticket;

fn files(names: &[&str]) -> Vec<PathBuf> {
    let whole = |name: &&str| PathBuf::from("/").join(name);
    names.iter().map(whole).collect()
}

fn send(state: &mut State, names: &[&str]) {
    support::files::send(state, files(names));
}

fn run_all(app: &mut App, commands: impl IntoIterator<Item = Command>) {
    for command in commands {
        assert_eq!(app.run(command), Ok(()));
    }
}

fn stands(state: &State) -> Vec<String> {
    let each = state.uploads().iter();
    each.map(|it| format!("{}: {it}", it.name())).collect()
}

#[test]
fn three_go_at_once_and_the_next_begins_when_one_ends() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a", "b", "c", "d", "a"]);
    assert_eq!(
        state.uploads().len(),
        4,
        "a file on its way isn't sent twice"
    );
    assert_eq!(upload(&state, "d"), None);
    let of_b = upload(&state, "b").unwrap();
    hear(&mut state, &of_b, [sending(40, Reached::Nothing)]);
    assert_eq!(
        upload(&state, "b"),
        Some(of_b.clone()),
        "progress restarts nothing"
    );
    hear(&mut state, &of_b, [placed(item(9), false)]);
    let is_list = |request: &Request| matches!(request, Request::Covered(..));
    let waits = state.waits_for();
    assert!(
        waits.iter().any(|wait| is_list(&wait.request)),
        "the list shows it"
    );
    let expected = [
        "a: Starting…",
        "b: Uploaded",
        "c: Starting…",
        "d: Starting…",
    ];
    assert_eq!(stands(&state), expected);
    assert_eq!(state.told(), ["Uploaded b."]);
    // One that goes on later waits for room, and takes nobody's.
    let id_of = |state: &State, name| named(state, name).id();
    let pause = Command::Pause(id_of(&state, "a"));
    run(&mut state, [pause]);
    send(&mut state, &["e"]);
    let go_on = Command::GoOn(id_of(&state, "a"));
    let of_e = upload(&state, "e");
    run(&mut state, [go_on]);
    assert_eq!(upload(&state, "a"), None);
    assert_eq!(upload(&state, "e"), of_e);
}

#[test]
fn an_upload_holds_back_neither_a_change_nor_a_dialog_and_outlives_both() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    uploads(&mut state);
    let told = [
        "there is already in this context.",
        "failed wasn't uploaded. T: gone.",
    ];
    assert_eq!(state.told(), told);
    let sent = upload(&state, "sent").unwrap();
    run(&mut state, [Command::Begin(Task::Upload), Command::Close]);
    assert_eq!(state.dialog(), None);
    let rename = Change::RenameContext(context(SHARE), support::name("shared"));
    world.run(&mut state, Command::Change(rename));
    let told = state.told();
    assert_eq!(told, ["Renamed share to shared."]);
    world.run(&mut state, Command::Open(Location::HOME));
    assert_eq!(upload(&state, "sent"), Some(sent));
    let button = state.control(&Focus::Header(InHeader::Upload)).unwrap();
    assert_eq!(button.label, "Upload, 2 under way");
}

#[test]
fn the_dialog_opens_on_the_selected_context_or_on_the_root() {
    let world = World::new();
    for (number, target) in [(PSYOPS, context(PSYOPS)), (VIEWS, ROOT)] {
        let mut state = world.open(&at(number));
        world.run(&mut state, Command::Begin(Task::Upload));
        assert_eq!(state.marked(TreeId::Target), Some(target));
        let row = Focus::Dialog(InDialog::Row(RowKey::Context(target)));
        assert_eq!(state.first_control(), Some(row));
        let choose = state.control(&Focus::Dialog(InDialog::Choose)).unwrap();
        assert_eq!(choose.label, "Choose files");
        let pick = Command::Pick(Pick::Files(target));
        assert_eq!(choose.kind.click(), Some(&Ok(pick.clone())));
        run(&mut state, [pick]);
        assert_eq!(state.take().pick, Some(Pick::Files(target)));
        assert_eq!(state.take().pick, None);
    }
    let mut unread = State::new(Start {
        location: Location::read(&at(PSYOPS)),
        ..Start::in_zone(Zone::UTC)
    });
    let opens_on_root = |state: &State| {
        let mut state = state.clone();
        run(&mut state, [Command::Begin(Task::Upload)]);
        state.marked(TreeId::Target) == Some(ROOT)
    };
    assert!(opens_on_root(&unread), "it isn't read yet");
    unread.settle_with(|request| Some(request.failed(silence())));
    assert!(opens_on_root(&unread), "it can't be read");
}

/// A branch that was closed in the side pane doesn't hide what the dialog opens on, and stays closed there.
#[test]
fn the_dialog_opens_down_to_the_selected_context_and_leaves_the_side_pane_as_it_is() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let row = RowKey::Context(context(PSYOPS));
    let shows = |state: &State, tree| state.tree(tree).unwrap().shows(row);
    assert!(shows(&state, TreeId::Side));
    let close = Command::Collapse(TreeId::Side, context(SHARE));
    run(&mut state, [close, Command::Begin(Task::Upload)]);
    assert!(shows(&state, TreeId::Target));
    let first = Focus::Dialog(InDialog::Row(row));
    assert_eq!(state.first_control(), Some(first));
    assert!(!shows(&state, TreeId::Side));
}

/// The upload dialog on psyops, whose tree has read everything, or else nothing below the root.
fn uploading_into_psyops(world: &World, is_read: bool) -> State {
    if is_read {
        let mut state = world.open(&at(PSYOPS));
        world.run(&mut state, Command::Begin(Task::Upload));
        return state;
    }
    let mut state = State::new(Start {
        location: Location::read(&at(PSYOPS)),
        ..Start::in_zone(Zone::UTC)
    });
    state.settle_with(|request| match request {
        Request::Path(_) => world.answer(request),
        _ => None,
    });
    run(&mut state, [Command::Begin(Task::Upload)]);
    let tree = state.tree(TreeId::Target);
    let has_read = tree.is_some_and(|tree| tree.contents(context(PSYOPS)).is_some());
    assert!(!has_read);
    state
}

/// Another client deletes the context that files were to go into, or the one it is in. They go nowhere then until a person
/// chooses again, and which one is gone is told once and shows until they do. So it is before the tree has read as far.
#[test]
fn an_upload_into_a_context_that_is_gone_says_which_one_and_goes_nowhere_by_itself() {
    let world = World::new();
    for (gone, is_read) in [
        (PSYOPS, true),
        (SHARE, true),
        (PSYOPS, false),
        (SHARE, false),
    ] {
        let told = format!("{gone}, read: {is_read}");
        let mut state = uploading_into_psyops(&world, is_read);
        assert_eq!(state.told(), [""; 0]);
        let events = the_events(&state);
        let news = happened(Happening::ContextDeleted(context(gone)));
        state.hear(&events, news.clone());
        let name = if gone == SHARE {
            "share"
        } else {
            "share/psyops"
        };
        let said = &format!("{name} is gone: it was deleted.")[..];
        assert_eq!(state.trouble().as_deref(), Some(said), "{told}");
        assert_eq!(state.told(), [said]);
        assert_eq!(state.marked(TreeId::Target), None);
        let choose = state.control(&Focus::Dialog(InDialog::Choose)).unwrap();
        let missing = Refusal::Unfinished("Choose a context to upload into.".to_owned());
        assert_eq!(choose.kind.click(), Some(&Err(missing)));
        let pick = Command::Pick(Pick::Files(context(PSYOPS)));
        assert_eq!(state.check(&pick), Err(Refusal::Covered));
        state.hear(&events, news);
        assert_eq!(state.told(), [""; 0], "it was told");
        world.settle(&mut state);
        assert_eq!(state.trouble().as_deref(), Some(said), "{told}");
        run(&mut state, [Command::ChooseTarget(context(TOUR))]);
        assert_eq!(state.trouble(), None);
        run(&mut state, [Command::Pick(Pick::Files(context(TOUR)))]);
        assert_eq!(state.take().pick, Some(Pick::Files(context(TOUR))));
    }
}

/// What others do to a context beside the chosen one, or in it, takes nothing from what was chosen.
#[test]
fn an_upload_keeps_its_context_when_another_is_deleted_or_renamed() {
    let world = World::new();
    for is_read in [true, false] {
        let mut state = uploading_into_psyops(&world, is_read);
        let renamed = Happening::ContextPut {
            context: context(TAPES),
            parent: Some(context(PSYOPS)),
            how: Put::Renamed,
        };
        for what in [
            Happening::ContextDeleted(context(TOUR)),
            Happening::ContextDeleted(context(TAPES)),
            renamed,
        ] {
            let events = the_events(&state);
            state.hear(&events, happened(what));
            assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
            assert_eq!((state.trouble(), state.told()), (None, Vec::new()));
        }
        world.settle(&mut state);
        let choose = state.control(&Focus::Dialog(InDialog::Choose)).unwrap();
        let pick = Command::Pick(Pick::Files(context(PSYOPS)));
        assert_eq!(choose.kind.click(), Some(&Ok(pick)));
    }
    // It was moved out of the one that is deleted, which its tree knows before the path does.
    let mut state = uploading_into_psyops(&world, true);
    let [psyops, tour] = [PSYOPS, TOUR].map(|it| context(it).to_string());
    world.store.contexts.relocate(&psyops, &tour, None).unwrap();
    let moved = Happening::ContextPut {
        context: context(PSYOPS),
        parent: Some(context(TOUR)),
        how: Put::Moved,
    };
    run(&mut state, [Command::Expand(TreeId::Target, context(TOUR))]);
    let events = the_events(&state);
    state.hear(&events, happened(moved));
    state.settle_with(|request| match request {
        Request::Path(_) => None,
        _ => world.answer(request),
    });
    state.hear(&events, happened(Happening::ContextDeleted(context(SHARE))));
    assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
    assert_eq!(state.trouble(), None);
}

fn missed() -> Heard {
    Heard::Events(mikoshi_domain::events::Heard::Connected { missed: true })
}

/// A person who has chosen a context closes the branch it is in, to see less. That takes back no choice, whatever is read
/// again after.
#[test]
fn what_is_chosen_stays_so_where_the_branch_above_it_is_closed() {
    let world = World::new();
    for (above, opened_on_it) in [
        (context(SHARE), true),
        (ROOT, true),
        (context(SHARE), false),
    ] {
        let mut state = uploading_into_psyops(&world, true);
        if !opened_on_it {
            // It opened on another, and the person chose this one.
            run(&mut state, [Command::Close]);
            world.run(&mut state, Command::Open(Location::HOME));
            world.run(&mut state, Command::Begin(Task::Upload));
            run(&mut state, [Command::ChooseTarget(context(PSYOPS))]);
        }
        run(&mut state, [Command::Collapse(TreeId::Target, above)]);
        let events = the_events(&state);
        state.hear(&events, missed());
        world.settle(&mut state);
        let made = Happening::ContextPut {
            context: context(TAPES),
            parent: Some(context(SHARE)),
            how: Put::Made,
        };
        state.hear(&events, happened(made));
        world.settle(&mut state);
        assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
        assert_eq!((state.trouble(), state.told()), (None, Vec::new()));
        let pick = Command::Pick(Pick::Files(context(PSYOPS)));
        assert_eq!(click(&state, InDialog::Choose), Ok(pick));
        // It is as closed as they left it.
        let tree = state.tree(TreeId::Target).unwrap();
        assert_eq!(tree.is_open(above), Some(false));
    }
}

/// While the service couldn't be heard, another client deleted what was chosen, or renamed it. Its branch is closed. What
/// is gone is chosen no more, and a person is told why; what has another name is the same.
#[test]
fn what_was_chosen_and_is_not_there_any_more_is_said_to_be() {
    let said = "share/psyops isn't there any more: it was moved, renamed or deleted. Choose again.";
    for is_deleted in [true, false] {
        for task in [Task::Upload, Task::MoveContext] {
            let world = World::new();
            let choose = |id| match task {
                Task::Upload => Command::ChooseTarget(id),
                _ => Command::ChooseParent(id),
            };
            let mut state = world.open(&at(TOUR));
            world.run(&mut state, Command::Begin(task));
            world.run(&mut state, Command::Expand(TreeId::Target, context(SHARE)));
            run(&mut state, [choose(context(PSYOPS))]);
            let close = Command::Collapse(TreeId::Target, context(SHARE));
            run(&mut state, [close]);
            state.told();
            let psyops = context(PSYOPS).to_string();
            if is_deleted {
                world.store.contexts.remove(&psyops);
            } else {
                world.store.contexts.rename(&psyops, "zeppelins").unwrap();
            }
            let events = the_events(&state);
            state.hear(&events, missed());
            world.settle(&mut state);
            let told = format!("{task:?}, deleted: {is_deleted}");
            if !is_deleted {
                // It is read under its new name, and is the same.
                assert_eq!(state.trouble(), None, "{told}");
                assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
                continue;
            }
            assert_eq!(state.trouble().as_deref(), Some(said), "{told}");
            assert!(state.told().contains(&said.to_owned()), "{told}");
            assert_eq!(state.marked(TreeId::Target), None);
            run(&mut state, [choose(context(SHARE))]);
            assert_eq!(state.trouble(), None, "{told}");
        }
    }
}

/// The system's dialog stays open while another client deletes the context that the files are for.
#[test]
fn what_is_picked_for_a_context_that_is_gone_by_then_is_listed_and_not_sent() {
    let world = World::new();
    let mut state = uploading_into_psyops(&world, true);
    run(&mut state, [Command::Pick(Pick::Files(context(PSYOPS)))]);
    let events = the_events(&state);
    let gone = Happening::ContextDeleted(context(PSYOPS));
    state.hear(&events, happened(gone));
    run(&mut state, [picked(&["/a"])]);
    assert_eq!(
        (listed(&state), state.uploads().len()),
        (vec!["a".to_owned()], 0)
    );
    let missing = Refusal::Unfinished("Choose a context to upload into.".to_owned());
    assert_eq!(click(&state, InDialog::Confirm), Err(missing));
}

/// The system's dialog is open already as the context turns out to be gone, or not to be read. What is picked then waits for
/// another, since the dialog refuses this one by now.
#[test]
fn what_is_picked_for_a_context_that_is_refused_by_then_is_listed_and_not_sent() {
    let world = World::new();
    for error in [silence(), refusal(403, "not yours"), support::gone()] {
        // Chosen in the tree, and the one the client is at.
        for at_it in [false, true] {
            let mut state = world.open(&at(if at_it { PSYOPS } else { SHARE }));
            world.run(&mut state, Command::Begin(Task::Upload));
            if at_it {
                let events = the_events(&state);
                state.hear(&events, missed());
            } else {
                world.run(&mut state, Command::Expand(TreeId::Target, context(SHARE)));
                run(&mut state, [Command::ChooseTarget(context(PSYOPS))]);
            }
            let pick = click(&state, InDialog::Choose);
            run(&mut state, [pick.unwrap_or_else(|why| panic!("{why}"))]);
            state.settle_with(|request| match request {
                Request::Path(id) if *id == context(PSYOPS) => {
                    Some(Answer::Path(Err(error.clone())))
                }
                _ => world.answer(request),
            });
            run(&mut state, [picked(&["/a"])]);
            let found = (listed(&state), state.uploads().len());
            if at_it && error.is_transient() {
                // The client has read it, and only the service is away for now, which the upload then says itself.
                assert_eq!(found, (Vec::new(), 1), "{error}");
                continue;
            }
            assert_eq!(found, (vec!["a".to_owned()], 0), "{error}, {at_it}");
            assert!(
                click(&state, InDialog::Confirm).is_err(),
                "{error}, {at_it}"
            );
        }
    }
}

/// The context a client is at is refused, though the tree knows it. Choosing it again reads it again.
#[test]
fn the_selected_context_takes_no_files_where_it_is_refused() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::Upload));
    let events = the_events(&state);
    state.hear(&events, missed());
    state.settle_with(|request| match request {
        Request::Path(id) if *id == context(PSYOPS) => {
            Some(Answer::Path(Err(refusal(403, "not yours"))))
        }
        _ => world.answer(request),
    });
    assert_eq!(click(&state, InDialog::Choose), Err(Refusal::Unreadable));
    let mut other = state.clone();
    run(&mut other, [Command::Close, Command::Begin(Task::Upload)]);
    assert_eq!(other.marked(TreeId::Target), Some(ROOT));
    world.run(&mut state, Command::ChooseTarget(context(PSYOPS)));
    let pick = Command::Pick(Pick::Files(context(PSYOPS)));
    assert_eq!(click(&state, InDialog::Choose), Ok(pick));
}

/// All of a file was sent and no answer came. Nobody knows then whether it is there, so nobody is told that it isn't, and
/// trying again asks the service first. One that is there and wasn't placed is said to be there.
#[test]
fn a_lost_last_answer_is_told_as_a_doubt() {
    let world = World::new();
    let ticket = serde_json::json!({ "id": "u1", "length": 100, "digest": vec![0; 32] });
    let ticket: Ticket = serde_json::from_value(ticket).unwrap();
    let silent = silence().to_string();
    let doubted = format!("It may have arrived. {silent}");
    let told = format!("No answer came to all of a, so it may have arrived. {silent}");
    let unplaced = "arrived, but may not be in the context yet";
    let unsure = format!("It {unplaced}. {silent} Try again places it.");
    let unsure_told = format!("a {unplaced}. {silent} Trying again places it.");
    let missing = format!("Not uploaded. {silent}");
    let not_there = format!("a wasn't uploaded. {silent}");
    for (reached, stands, says) in [
        (Reached::Sent(ticket.clone()), &doubted, &told),
        (Reached::Arrived(item(7)), &unsure, &unsure_told),
        (Reached::Sending(ticket.clone()), &missing, &not_there),
        (Reached::Nothing, &missing, &not_there),
    ] {
        let mut state = world.open(&at(SHARE));
        send(&mut state, &["a"]);
        let listen = upload(&state, "a").unwrap();
        hear(
            &mut state,
            &listen,
            [sending(100, reached.clone()), Heard::Failed(silence())],
        );
        assert_eq!(named(&state, "a").to_string(), *stands);
        assert_eq!(state.told(), std::slice::from_ref(says));
        let id = named(&state, "a").id();
        assert_eq!(
            &state.notices().get(&NoticeKey::Upload(id)).unwrap().text,
            says
        );
        // It goes on from all that is known, and stays in doubt through another failure before the service was asked.
        run(&mut state, [Command::GoOn(id)]);
        let listen = upload(&state, "a").unwrap();
        let Source::Upload(_, order) = &listen.source else {
            panic!("{listen:?}");
        };
        assert_eq!(order.reached, reached);
        hear(&mut state, &listen, [Heard::Failed(silence())]);
        assert_eq!(named(&state, "a").to_string(), *stands);
    }
    // The service refused to place it, which is no doubt.
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a"]);
    let listen = upload(&state, "a").unwrap();
    let refused = [
        sending(100, Reached::Arrived(item(7))),
        Heard::Failed(support::gone()),
    ];
    hear(&mut state, &listen, refused);
    let gone = support::gone().to_string();
    let unplaced = "arrived, but isn't in the context yet";
    assert_eq!(
        named(&state, "a").to_string(),
        format!("It {unplaced}. {gone} Try again places it.")
    );
    let told = format!("a {unplaced}. {gone} Trying again places it.");
    assert_eq!(state.told(), [told]);
    let id = named(&state, "a").id();
    run(&mut state, [Command::GoOn(id)]);
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [placed(item(7), false)]);
    assert_eq!(named(&state, "a").to_string(), "Uploaded");
}

/// A person can choose the files at once, before the tree has read as far as the context that it opens on.
#[test]
fn what_the_dialog_opens_on_is_chosen_before_the_tree_has_read_it() {
    let world = World::new();
    let mut state = uploading_into_psyops(&world, false);
    let named = |state: &State| match state.dialog() {
        Some(Dialog::Upload { to, .. }) => to.chosen().map(|it| it.to_string()),
        other => panic!("{other:?}"),
    };
    assert_eq!(named(&state).as_deref(), Some("share/psyops"));
    assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
    world.settle(&mut state);
    let tree = state.tree(TreeId::Target).unwrap();
    assert!(tree.contents(context(PSYOPS)).is_some());
    assert_eq!(named(&state).as_deref(), Some("share/psyops"));
}

#[test]
fn a_query_context_takes_no_file_and_says_why() {
    let world = World::new();
    let mut state = world.open(&at(VIEWS));
    world.run(&mut state, dropped(&["/a"]));
    run(&mut state, [Command::ChooseTarget(context(VIEWS))]);
    let upload = Command::Upload(context(VIEWS), files(&["/a"]));
    assert_eq!(state.run(upload), Err(Refusal::HoldsNoFiles));
    let choose = state.control(&Focus::Dialog(InDialog::Choose)).unwrap();
    let Some(Err(refusal)) = choose.kind.click() else {
        panic!("{choose:?}");
    };
    assert!(refusal.to_string().starts_with("A query context's items"));
}

#[test]
fn a_failure_with_the_dialog_closed_is_a_notice_until_it_goes_on() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a", "b"]);
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    let id = named(&state, "a").id();
    let key = NoticeKey::Upload(id);
    let notice = state.notices().get(&key).unwrap().clone();
    assert_eq!(notice.to, Location::Context(context(SHARE)));
    assert_eq!(state.told(), [notice.text]);
    run(
        &mut state,
        [Command::Begin(Task::Upload), Command::GoOn(id)],
    );
    assert_eq!(state.notices().get(&key), None);
    assert_ne!(upload(&state, "a").unwrap(), listen);
    let listen = upload(&state, "b").unwrap();
    hear(&mut state, &listen, [Heard::Lost]);
    assert!(state.notices().is_empty(), "the dialog says it");
    assert!(matches!(named(&state, "b").stage(), Stage::Failed(_)));
}

/// A failure that a person had on the screen isn't one they have seen: its row can be below what shows. So as the dialog
/// goes, by whatever way, a notice says it, until it goes on or is given up.
#[test]
fn a_failure_with_the_dialog_open_is_a_notice_once_that_goes() {
    let world = World::new();
    let open = Command::Open(Location::Context(context(TOUR)));
    let there = |state: &State| Command::Open(link_of(state, "there"));
    let failed_in = |leave: &dyn Fn(&State) -> Command| {
        let mut state = world.open(&at(SHARE));
        send(&mut state, &["there", "a"]);
        run(&mut state, [Command::Begin(Task::Upload)]);
        let listen = upload(&state, "there").unwrap();
        hear(&mut state, &listen, [placed(item(1), false)]);
        let listen = upload(&state, "a").unwrap();
        hear(&mut state, &listen, [Heard::Failed(silence())]);
        assert!(state.notices().is_empty(), "the dialog says it");
        let leave = leave(&state);
        run(&mut state, [leave]);
        assert!(state.dialog().is_none());
        state
    };
    // One that the person put away stays so, whatever closes, until the file is tried again and fails anew.
    let mut state = failed_in(&|_| Command::Close);
    let key = NoticeKey::Upload(named(&state, "a").id());
    run(&mut state, [Command::Dismiss(key.clone())]);
    for _ in 0..2 {
        run(&mut state, [Command::Begin(Task::Upload), Command::Close]);
        assert!(state.notices().is_empty());
    }
    let go_on = Command::GoOn(named(&state, "a").id());
    run(&mut state, [Command::Begin(Task::Upload), go_on]);
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    run(&mut state, [Command::Close]);
    assert!(state.notices().get(&key).is_some());
    for leave in [
        &|_: &State| Command::Close,
        &there as &dyn Fn(&State) -> Command,
    ] {
        let mut state = failed_in(leave);
        let id = named(&state, "a").id();
        let key = NoticeKey::Upload(id);
        let notice = state.notices().get(&key).unwrap().clone();
        assert_eq!(notice.text, format!("a wasn't uploaded. {}", silence()));
        assert_eq!(notice.to, Location::Context(context(SHARE)));
        run(&mut state, [open.clone()]);
        assert_eq!(state.notices().len(), 1, "it stays wherever they go");
        run(&mut state, [Command::Begin(Task::Upload)]);
        for goes in [Command::GoOn(id), Command::Cancel(id)] {
            let mut state = state.clone();
            run(&mut state, [goes]);
            assert!(state.notices().is_empty());
            run(&mut state, [Command::Close]);
            assert!(state.notices().is_empty());
        }
    }
}

/// What is being noted of the first upload.
fn noted_of(state: &State) -> Noted {
    let mut waits = state.waits_for().into_iter();
    let noted = waits.find_map(|wait| match wait.request {
        Request::Note(_, noted) => noted.map(|it| *it),
        _ => None,
    });
    noted.unwrap_or_else(|| panic!("no note"))
}

/// A client that closes with a failure on its screen leaves no notice, since the next one goes on with the file by itself.
/// If that fails too, a notice says so there.
#[test]
fn what_failed_goes_on_after_a_restart_and_is_a_notice_if_it_fails_again() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    run(&mut state, [dropped(&["/a"])]);
    let goes = click(&state, InDialog::Confirm).unwrap();
    run(&mut state, [goes]);
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    let left = Left {
        uploads: vec![(0, noted_of(&state))],
        ..Left::default()
    };
    let (mut next, told) = world.open_telling(Start {
        left,
        ..Start::in_zone(Zone::UTC)
    });
    assert_eq!(told, ["Going on with a."]);
    let listen = upload(&next, "a").unwrap();
    hear(&mut next, &listen, [Heard::Failed(silence())]);
    let key = NoticeKey::Upload(named(&next, "a").id());
    assert!(next.notices().get(&key).is_some());
}

/// Where a link in the row of an upload that is there leads.
fn link_of(state: &State, name: &str) -> Location {
    let link = click(state, InDialog::Uploaded(named(state, name).id()));
    let Ok(Command::Open(to)) = link else {
        panic!("{link:?}");
    };
    to
}

/// Only what a lost connection stopped goes on by itself when the events are back.
#[test]
fn what_the_lost_connection_stopped_goes_on_when_it_is_back() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a", "b", "c"]);
    let pause = Command::Pause(named(&state, "c").id());
    run(&mut state, [pause]);
    for (name, error) in [("a", silence()), ("b", support::gone())] {
        let listen = upload(&state, name).unwrap();
        hear(&mut state, &listen, [Heard::Failed(error)]);
    }
    let events = the_events(&state);
    let back = Heard::Events(mikoshi_domain::events::Heard::Connected { missed: false });
    hear(&mut state, &events, [back]);
    let goes = ["a", "b", "c"].map(|name| upload(&state, name).is_some());
    assert_eq!(goes, [true, false, false]);
    assert_eq!(state.notices().len(), 1);
    let made = mikoshi_domain::events::Happening::ItemMade(item(1));
    hear(&mut state, &events, [happened(made)]);
}

#[test]
fn a_file_that_changed_is_sent_anew_and_another_failure_goes_on_from_where_it_was() {
    let world = World::new();
    let arrived = Reached::Arrived(item(7));
    for (error, reached) in [
        (Error::Service(ServiceError::FileChanged), Reached::Nothing),
        (silence(), arrived.clone()),
    ] {
        let mut state = world.open(&at(SHARE));
        send(&mut state, &["a"]);
        let listen = upload(&state, "a").unwrap();
        let heard = [sending(40, arrived.clone()), Heard::Failed(error)];
        hear(&mut state, &listen, heard);
        let go_on = Command::GoOn(named(&state, "a").id());
        run(&mut state, [go_on]);
        let Source::Upload(_, order) = upload(&state, "a").unwrap().source else {
            panic!("it isn't sent");
        };
        assert_eq!(order.reached, reached);
    }
}

#[test]
fn what_is_cancelled_goes_away_or_says_that_it_was_too_late() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a", "b", "c"]);
    for name in ["a", "b", "c"] {
        let before = upload(&state, name).unwrap();
        let cancel = Command::Cancel(named(&state, name).id());
        run(&mut state, [cancel]);
        assert_ne!(upload(&state, name).unwrap(), before, "nobody sends it");
        let still = state.clone();
        state.hear(&before, placed(item(1), false));
        assert_eq!(state, still, "what was on its way counts for nothing");
    }
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [Heard::Cancelled(Cancelled::Stopped)]);
    let listen = upload(&state, "b").unwrap();
    let late = Cancelled::Arrived(item(9));
    hear(&mut state, &listen, [Heard::Cancelled(late)]);
    let listen = upload(&state, "c").unwrap();
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    let [b, c] = state.uploads() else {
        panic!("{:?}", stands(&state));
    };
    assert_eq!(b.stage(), &Stage::Left(item(9)));
    assert!(matches!(c.stage(), Stage::Failed(_)));
    run(&mut state, [Command::Begin(Task::Upload)]);
    let link = Focus::Dialog(InDialog::Uploaded(named(&state, "b").id()));
    let place = Location::Item {
        context: context(SHARE),
        item: item(9),
    };
    let open = Command::Open(place);
    let control = state.control(&link).unwrap();
    assert_eq!(control.kind.click(), Some(&Ok(open.clone())));
    let clear = Command::Clear(named(&state, "b").id());
    let button = Focus::Dialog(InDialog::Cancel(named(&state, "b").id()));
    let button = state.control(&button).unwrap();
    assert_eq!(button.kind.click(), Some(&Ok(clear.clone())));
    run(&mut state, [clear]);
    assert_eq!(state.check(&open), Err(Refusal::Covered));
    assert_eq!(state.uploads().len(), 1);
}

fn noted(state: &State) -> Vec<(bool, mikoshi_state::request::Wait)> {
    let waits = state.waits_for().into_iter();
    let notes = waits.filter_map(|wait| match &wait.request {
        Request::Note(_, noted) => Some((noted.is_some(), wait.clone())),
        _ => None,
    });
    notes.collect()
}

/// Two writes of one note could end in either order, so the second waits for the first.
#[test]
fn how_far_it_is_is_noted_once_for_each_change_and_one_write_at_a_time() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a"]);
    let [(true, first)] = &noted(&state)[..] else {
        panic!("{:?}", state.waits_for());
    };
    let listen = upload(&state, "a").unwrap();
    let arrived = || Reached::Arrived(item(7));
    hear(&mut state, &listen, [sending(1, arrived())]);
    assert_eq!(noted(&state), [(true, first.clone())]);
    state.answer(first, Answer::Note(Ok(())));
    let [(true, second)] = &noted(&state)[..] else {
        panic!("{:?}", state.waits_for());
    };
    assert_ne!(first.request, second.request);
    state.answer(second, Answer::Note(Err(silence())));
    assert_eq!(noted(&state), [], "a disk that fails isn't tried for ever");
    assert_eq!(state.told().len(), 1);
    hear(&mut state, &listen, [sending(2, arrived())]);
    assert_eq!(noted(&state), [], "progress isn't noted");
    hear(&mut state, &listen, [placed(item(7), false)]);
    let [(false, last)] = &noted(&state)[..] else {
        panic!("{:?}", state.waits_for());
    };
    state.answer(last, Answer::Note(Ok(())));
    assert_eq!(noted(&state), []);
}

/// Thousands of files make as many notes. They aren't all written at once, and an upload that waits for its own goes
/// first.
#[test]
fn a_few_notes_are_written_at_once_and_those_of_what_is_sent_come_first() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let names: Vec<String> = (0..20).map(|it| format!("{it}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    send(&mut state, &names);
    let first = noted(&state);
    assert_eq!(first.len(), 8);
    let listen = upload(&state, "0").unwrap();
    let reached = Reached::Arrived(item(7));
    hear(&mut state, &listen, [sending(1, reached.clone())]);
    assert_eq!(noted(&state), first, "its first note is still written");
    state.answer(&first[0].1, Answer::Note(Ok(())));
    let next = noted(&state);
    assert_eq!(next.len(), 8);
    let Request::Note(id, Some(told)) = &next[7].1.request else {
        panic!("{next:?}");
    };
    assert_eq!(
        (*id, &told.order.reached),
        (named(&state, "0").id(), &reached)
    );
    state.answer(&next[7].1, Answer::Note(Ok(())));
    hear(&mut state, &listen, [sending(1, Reached::Arrived(item(8)))]);
    state.answer(&next[0].1, Answer::Note(Ok(())));
    let Request::Note(id, _) = noted(&state)[7].1.request else {
        panic!("{:?}", noted(&state));
    };
    assert_eq!(id, named(&state, "0").id(), "before the others' first");
    let mut written = 3;
    while let Some((_, wait)) = noted(&state).first() {
        state.answer(wait, Answer::Note(Ok(())));
        written += 1;
        assert!(noted(&state).len() <= 8);
    }
    assert_eq!(written, 22);
}

#[test]
fn a_disk_that_takes_no_note_is_told_of_once() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a", "b"]);
    assert_eq!(state.told(), [""; 0]);
    let told = [1, 0].map(|_| {
        let (_, wait) = noted(&state).remove(0);
        state.answer(&wait, Answer::Note(Err(silence())));
        state.told().len()
    });
    assert_eq!(told, [1, 0]);
}

#[test]
fn files_go_up_into_the_context_and_nothing_is_left_noted() {
    let place = Place::new("up", Store::new(4, |it| it));
    let (a, b) = (
        place.file("a.txt", b"one tape"),
        place.file("b.md", b"# two"),
    );
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    support::files::send(&mut app, [a, b]);
    finished(&mut app, SOON);
    assert_eq!(stands(app.state()), ["a.txt: Uploaded", "b.md: Uploaded"]);
    let mut held = place.store.items();
    held.sort_by(|a, b| a.name.cmp(&b.name));
    let held: Vec<(&[u8], &[String])> = held.iter().map(|it| (&*it.bytes, &*it.contexts)).collect();
    let contexts = [SHARED.to_owned()];
    assert_eq!(
        held,
        [(&b"one tape"[..], &contexts[..]), (b"# two", &contexts)]
    );
    assert_eq!(place.notes(), [""; 0]);
}

/// The service stops answering in the middle of the file, and the client ends there. The next one sends the
/// rest and no more.
#[test]
fn an_upload_goes_on_in_the_next_client_from_where_it_was() {
    let (store, hold) = {
        let mut hold = None;
        let store = Store::new(4, |it| {
            let (uploads, held) = it.holds("PATCH", 3);
            hold = Some(held);
            uploads
        });
        (store, hold.unwrap())
    };
    let place = Place::new("restart", store);
    let path = place.file("a.txt", b"0123456789abcdef");
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    support::files::send(&mut app, [path]);
    let has_sent = |state: &State| {
        let now = state.uploads()[0].now();
        now.is_some_and(|now| now.doing == Doing::Sending(12))
    };
    app.wait_until(SOON, |state| {
        has_sent(state) && state.waits_for().is_empty()
    });
    assert!(has_sent(app.state()), "{:?}", app.state().uploads());
    assert_eq!(app.state().waits_for(), []);
    assert_eq!(place.notes().len(), 1);
    // The service may still be at that piece, which counts for the first client.
    let since = Instant::now();
    while place.store.uploads.sent() < 12 && since.elapsed() < SOON {
        std::thread::yield_now();
    }
    assert_eq!(place.store.uploads.sent(), 12);
    drop(app);
    drop(hold);
    place.service.arrived();
    let mut app = place.reopen();
    assert_eq!(app.told(), ["Going on with a.txt."]);
    finished(&mut app, SOON);
    assert_eq!(stands(app.state()), ["a.txt: Uploaded"]);
    let lines = place.service.arrived().into_iter().map(|it| it.line);
    let lines: Vec<String> = lines.collect();
    assert!(!lines.iter().any(|it| it.starts_with("POST")), "{lines:?}");
    let pieces = lines.iter().filter(|it| it.starts_with("PATCH"));
    assert_eq!(pieces.count(), 1, "{lines:?}");
    assert_eq!(place.store.items()[0].bytes, b"0123456789abcdef");
    assert_eq!(place.store.items().len(), 1);
    assert_eq!(place.store.items()[0].contexts, [SHARED]);
    assert_eq!(place.notes(), [""; 0]);
    assert_eq!(*place.early.lock().unwrap(), [""; 0]);
}

/// Were a piece sent before that, a client that ends there would leave it where nobody finds it, and the next would
/// send it again.
#[test]
fn nothing_of_a_file_is_sent_before_what_finds_it_again_is_on_disk() {
    let place = Place::new("ticket", Store::new(4, |it| it));
    let path = place.file("a.txt", b"0123456789ab");
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    support::files::send(&mut app, [path]);
    // The state hears nothing meanwhile, so nothing can be noted, however fast the disk is.
    while !place.service.line().starts_with("POST") {}
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(*place.early.lock().unwrap(), [""; 0]);
    finished(&mut app, SOON);
    assert_eq!(stands(app.state()), ["a.txt: Uploaded"]);
    assert_eq!(*place.early.lock().unwrap(), [""; 0]);
}

/// A person picked a service for the file, and the next client may be of another.
#[test]
fn an_upload_waits_for_the_service_it_was_meant_for() {
    let (store, _hold) = {
        let mut hold = None;
        let store = Store::new(4, |it| {
            let (uploads, held) = it.holds("PATCH", 2);
            hold = Some(held);
            uploads
        });
        (store, hold)
    };
    let place = Place::new("meant-for", store);
    let other = Place::new("meant-for-no-one", Store::new(4, |it| it));
    let path = place.file("a.txt", b"0123456789ab");
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    support::files::send(&mut app, [path]);
    let is_so = |state: &State| {
        let now = state.uploads()[0].now();
        let doing = now.map(|now| now.doing.clone());
        doing == Some(Doing::Sending(8)) && state.waits_for().is_empty()
    };
    app.wait_until(SOON, is_so);
    assert!(is_so(app.state()));
    drop(app);

    for _ in 0..3 {
        let mut app = place.open_at("/", &other.service.client());
        assert_eq!(app.state().uploads(), []);
        assert_eq!(app.told(), [""; 0]);
        finished(&mut app, SOON);
    }
    let arrived = other.service.arrived().into_iter().map(|it| it.line);
    let arrived: Vec<String> = arrived.filter(|it| it.contains("uploads")).collect();
    assert_eq!(arrived, [""; 0]);
    let folder = place.folders().state.join("uploads");
    let names = std::fs::read_dir(folder).unwrap().flatten();
    for name in names.map(|it| it.file_name().into_string().unwrap()) {
        assert!(!name.contains("127.0.0.1"), "{name} shows the address");
    }

    let mut app = place.reopen();
    finished(&mut app, SOON);
    assert_eq!(stands(app.state()), ["a.txt: Uploaded"]);
    assert_eq!(place.store.items()[0].bytes, b"0123456789ab");
    assert_eq!(other.store.items().len(), 0);
}

/// Another client hangs while it opens. This one opens all the same, and says what it has to do without.
#[test]
fn a_client_opens_beside_one_that_is_stuck() {
    let place = Place::new("stuck", Store::new(4, |it| it));
    drop(place.open("/"));
    let mut folders = vec![place.folders().state];
    let mut gates = Vec::new();
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .map(|it| it.path())
        {
            if path.is_dir() {
                folders.push(path);
            } else if path.ends_with("gate") {
                let gate = std::fs::File::create(path).unwrap();
                gate.lock().unwrap();
                gates.push(gate);
            }
        }
    }
    assert!(!gates.is_empty());
    let mut app = place.open("/");
    drop(gates);
    let news = app.told();
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(news[0].starts_with("Uploads won't go on after a restart"));
    let path = place.file("a.txt", b"0123456789ab");
    support::files::send(&mut app, [path]);
    finished(&mut app, SOON);
    assert_eq!(stands(app.state()), ["a.txt: Uploaded"]);
}

/// Whether a piece of the first upload is on its way.
fn is_sending(state: &State) -> bool {
    let now = state.uploads()[0].now();
    now.is_some_and(|now| matches!(now.reached, Reached::Sending(_)))
}

#[test]
fn what_was_paused_stays_so_and_two_clients_never_send_the_same() {
    // The piece after the refused one is held, so that the file can't be whole before the pause.
    let mut hold = None;
    let store = Store::new(4, |it| {
        let (uploads, held) = it.fails("PATCH", 2, Fault::Refused(403)).holds("PATCH", 3);
        hold = Some(held);
        uploads
    });
    let place = Place::new("paused", store);
    let path = place.file("a.txt", b"0123456789ab");
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    support::files::send(&mut app, [path]);
    finished(&mut app, SOON);
    let id = named(app.state(), "a.txt").id();
    assert_eq!(app.run(Command::GoOn(id)), Ok(()));
    app.wait_until(SOON, is_sending);
    assert_eq!(app.run(Command::Pause(id)), Ok(()));
    drop(hold);
    finished(&mut app, SOON);
    assert_eq!(
        place.open("/").state().uploads(),
        [],
        "the first still runs"
    );
    drop(app);
    let mut app = place.reopen();
    finished(&mut app, SOON);
    assert_eq!(stands(app.state()), ["a.txt: Paused"]);
    let id = named(app.state(), "a.txt").id();
    let other = place.file("b.txt", b"b");
    support::files::send(&mut app, [other]);
    assert_ne!(named(app.state(), "b.txt").id(), id);
    finished(&mut app, SOON);
    let clear = Command::Clear(named(app.state(), "b.txt").id());
    run_all(
        &mut app,
        [Command::Begin(Task::Upload), clear, Command::Close],
    );
    assert_eq!(app.run(Command::Cancel(id)), Ok(()));
    finished(&mut app, SOON);
    assert_eq!(app.state().uploads(), []);
    assert_eq!((place.store.uploads.open(), place.notes().len()), (0, 0));
}

/// The person cancels while the service takes the last piece.
#[test]
fn a_cancel_while_the_last_piece_is_on_its_way_says_what_became_of_it() {
    let mut hold = None;
    let store = Store::new(100, |it| {
        let (uploads, held) = it.holds("PATCH", 1);
        hold = Some(held);
        uploads
    });
    let place = Place::new("late", store);
    let path = place.file("a.txt", b"0123456789ab");
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    place.service.arrived();
    support::files::send(&mut app, [path]);
    app.wait_until(SOON, is_sending);
    let id = named(app.state(), "a.txt").id();
    assert_eq!(app.run(Command::Cancel(id)), Ok(()));
    drop(hold);
    finished(&mut app, SOON);
    let items = place.store.items();
    match app.state().uploads() {
        [] => assert!(items.is_empty() || items[0].contexts.is_empty()),
        [left] => {
            assert_eq!(left.item().unwrap().to_string(), items[0].id);
            assert!(items[0].contexts.is_empty(), "it was never placed");
        }
        more => panic!("{more:?}"),
    }
    assert_eq!(place.store.uploads.open(), 0);
}

fn dropped(names: &[&str]) -> Command {
    Command::Take(Handed::dropped(files(names), Vec::new()))
}

fn picked(names: &[&str]) -> Command {
    Command::Take(Handed::picked(files(names), Vec::new()))
}

fn listed(state: &State) -> Vec<String> {
    let files = state.files_listed().map_or(&[][..], |it| it.files());
    files.iter().map(|it| it.name().to_owned()).collect()
}

fn click(state: &State, control: InDialog) -> Result<Command, Refusal> {
    let offered = state.control(&Focus::Dialog(control.clone()));
    let offered = offered.and_then(|it| it.kind.click().cloned());
    offered.unwrap_or_else(|| panic!("no {control:?}"))
}

/// A drop can be an accident, so it sends nothing: the files are listed where they would go, and a person takes some away and
/// says when the rest goes.
#[test]
fn dropped_files_are_listed_and_go_nowhere_until_a_person_says_so() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(
        &mut state,
        dropped(&["/a/one", "/a/two", "/b/one", "/a/one"]),
    );
    assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
    assert_eq!(listed(&state), ["one", "two", "one"]);
    assert_eq!(state.told(), ["1 file listed already."]);
    let said = "3 files listed for share/psyops, and not uploaded yet.";
    assert_eq!(state.listing_said().as_deref(), Some(said));
    assert_eq!(
        (state.uploads().len(), state.listens().iter().any(is_sent)),
        (0, false)
    );
    let label = |state: &State| {
        let confirm = state.control(&Focus::Dialog(InDialog::Confirm));
        confirm.map(|it| it.label)
    };
    assert_eq!(label(&state).as_deref(), Some("Upload 3 files"));

    let first = state.files_listed().map(|it| it.files()[0].id()).unwrap();
    let leave_out = click(&state, InDialog::LeaveOut(first)).unwrap();
    run(&mut state, [leave_out.clone()]);
    assert_eq!(state.run(leave_out), Err(Refusal::NotThere));
    let goes = Command::Upload(context(PSYOPS), files(&["/a/two", "/b/one"]));
    assert_eq!(click(&state, InDialog::Confirm), Ok(goes));
    // Another drop joins what is listed already.
    run(&mut state, [dropped(&["/a/two", "/c/three"])]);
    assert_eq!(state.told(), ["1 file listed already."]);
    assert_eq!(state.listing_said().as_deref(), Some(said));
    assert_eq!(listed(&state), ["two", "one", "three"]);
    assert_eq!(state.uploads().len(), 0);

    let goes = click(&state, InDialog::Confirm).unwrap();
    run(&mut state, [goes]);
    assert_eq!(listed(&state), [""; 0]);
    assert_eq!(state.listing_said(), None);
    // The button stays where it was: a second press on it would else land on what takes its place.
    assert_eq!(label(&state).as_deref(), Some("Upload files"));
    let none = Refusal::Unfinished("No file is listed.".to_owned());
    assert_eq!(click(&state, InDialog::Confirm), Err(none));
    run(&mut state, [Command::Close, Command::Begin(Task::Upload)]);
    assert_eq!(label(&state), None, "none was listed in this one");
    let sent = state.uploads().iter();
    let sent: Vec<_> = sent.map(|it| (it.name(), it.context())).collect();
    let into = context(PSYOPS);
    assert_eq!(sent, [("two", into), ("one", into), ("three", into)]);
}

fn is_sent(listen: &mikoshi_state::request::Listen) -> bool {
    matches!(listen.source, Source::Upload(..))
}

/// What a person picked for the context that is still chosen has their word. Where that has changed since, even if it has
/// come back, or the dialog has closed, the files wait like any others.
#[test]
fn picked_files_go_at_once_only_into_the_context_they_were_picked_for() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let ask = |of: u32| Command::Pick(Pick::Files(context(of)));
    let stand = |state: &State| (listed(state), state.uploads().len());
    world.run(&mut state, Command::Begin(Task::Upload));
    run(&mut state, [ask(PSYOPS), picked(&["/a"])]);
    assert_eq!(listed(&state), [""; 0]);
    assert_eq!(named(&state, "a").context(), context(PSYOPS));
    assert!(state.listens().iter().any(is_sent));

    run(&mut state, [picked(&["/b"])]);
    assert_eq!(stand(&state), (vec!["b".to_owned()], 1), "asked for once");
    // A person who picks nothing has answered too.
    state.take();
    run(&mut state, [ask(PSYOPS), picked(&[])]);
    assert_eq!((stand(&state).1, state.take().told), (1, Vec::new()));
    assert_eq!(state.check(&picked(&[])), Err(Refusal::NotThere));
    let away = Command::ChooseTarget(context(TOUR));
    let back = Command::ChooseTarget(context(PSYOPS));
    run(&mut state, [ask(PSYOPS), away, back, picked(&["/c"])]);
    assert_eq!(stand(&state), (vec!["b".to_owned(), "c".to_owned()], 1));
    let goes = Command::Upload(context(PSYOPS), files(&["/b", "/c"]));
    assert_eq!(click(&state, InDialog::Confirm), Ok(goes));

    // The first dialog's ask is over with it, though another opened on the same context at once.
    state.take();
    let anew = [ask(PSYOPS), Command::Close, Command::Begin(Task::Upload)];
    run(&mut state, anew);
    let events = state.events();
    let at = |wanted: &Event| events.iter().position(|it| it == wanted);
    let (asked, over) = (
        at(&Event::PickWanted(Pick::Files(context(PSYOPS)))),
        at(&Event::PickOver),
    );
    assert!(asked.is_some() && asked < over, "{events:?}");
    run(&mut state, [picked(&["/d"])]);
    assert_eq!(stand(&state), (vec!["d".to_owned()], 1));
    run(&mut state, [ask(PSYOPS), Command::Close, picked(&["/e"])]);
    assert_eq!(stand(&state), (vec!["e".to_owned()], 1));
}

/// Nothing but the dialog, which lists them, sends files.
#[test]
fn files_go_up_by_the_dialog_that_lists_them_and_by_nothing_else() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let upload = Command::Upload(context(SHARE), files(&["/a"]));
    let ask = Command::Pick(Pick::Files(context(SHARE)));
    assert_eq!(state.check(&upload), Err(Refusal::NotThere));
    assert_eq!(state.check(&ask), Err(Refusal::NotThere));
    run(&mut state, [Command::Begin(Task::CreateContext)]);
    assert_eq!(state.check(&upload), Err(Refusal::Covered));
    run(&mut state, [Command::Close, dropped(&["/a", "/b"])]);
    assert_eq!(
        state.check(&upload),
        Err(Refusal::Covered),
        "not all it lists"
    );
    let elsewhere = Command::Upload(context(TOUR), files(&["/a", "/b"]));
    assert_eq!(state.check(&elsewhere), Err(Refusal::Covered));
    let goes = Command::Upload(context(SHARE), files(&["/a", "/b"]));
    assert_eq!(state.check(&goes), Ok(()));
}

/// A path that isn't whole is another file's wherever the client runs next.
#[test]
fn a_file_whose_path_is_not_whole_is_not_taken() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let paths = ["/a", "b", "../c"].map(PathBuf::from).to_vec();
    run(
        &mut state,
        [Command::Take(Handed::dropped(paths, Vec::new()))],
    );
    assert_eq!(listed(&state), ["a"]);
    let refused = state.files_listed().unwrap().refused().0.iter();
    let refused: Vec<_> = refused.map(|it| (it.name(), it.why())).collect();
    let why = "Its path isn't whole";
    assert_eq!(refused, [("b", why), ("../c", why)]);
}

/// Files of one name are told apart by their folders, and only while there are several.
#[test]
fn files_of_one_name_say_which_folder_each_is_in() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    run(
        &mut state,
        [dropped(&["/tapes/one", "/plans/one", "/tapes/two"])],
    );
    let said = |state: &State| -> Vec<String> {
        let files = state.files_listed().unwrap().files().iter();
        files.map(|it| it.said()).collect()
    };
    assert_eq!(said(&state), ["one in /tapes", "one in /plans", "two"]);
    let ids: Vec<_> = state
        .files_listed()
        .unwrap()
        .files()
        .iter()
        .map(|it| it.id())
        .collect();
    let button = state.control(&Focus::Dialog(InDialog::LeaveOut(ids[1])));
    assert_eq!(button.unwrap().label, "Leave out one in /plans");
    run(&mut state, [Command::LeaveOut(ids[0])]);
    assert_eq!(said(&state), ["one", "two"]);
}

/// A person who takes files off goes on down the list, by the keyboard too.
#[test]
fn after_one_is_left_out_the_focus_goes_to_the_next() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    run(&mut state, [dropped(&["/a", "/b", "/c"])]);
    let ids: Vec<_> = state
        .files_listed()
        .unwrap()
        .files()
        .iter()
        .map(|it| it.id())
        .collect();
    let row = |at: usize| Some(Focus::Dialog(InDialog::LeaveOut(ids[at])));
    state.take();
    for (gone, next) in [(1, row(2)), (2, row(0)), (0, None)] {
        run(&mut state, [Command::LeaveOut(ids[gone])]);
        assert_eq!(state.take().focus, next);
    }
}

/// Of several, one button takes all away, and what is said of them follows: how many, and for which context.
#[test]
fn what_is_said_of_the_listed_files_follows_them() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let all = |state: &State| state.control(&Focus::Dialog(InDialog::LeaveAllOut));
    run(&mut state, [dropped(&["/a"])]);
    let said = |state: &State| state.listing_said();
    let one = "1 file listed for share, and not uploaded yet.";
    assert_eq!((said(&state).as_deref(), all(&state)), (Some(one), None));
    run(&mut state, [dropped(&["/b", "/c"])]);
    world.run(&mut state, Command::ChooseTarget(ROOT));
    let three = "3 files listed for root, and not uploaded yet.";
    assert_eq!(said(&state).as_deref(), Some(three));
    let first = state.files_listed().unwrap().files()[0].id();
    run(&mut state, [Command::LeaveOut(first)]);
    let two = "2 files listed for root, and not uploaded yet.";
    assert_eq!(said(&state).as_deref(), Some(two));
    state.take();
    let leaves = click(&state, InDialog::LeaveAllOut).unwrap();
    run(&mut state, [leaves.clone()]);
    assert_eq!((listed(&state).len(), said(&state)), (0, None));
    assert_eq!(all(&state), None);
    assert_eq!(state.take().focus, Some(Focus::Dialog(InDialog::Choose)));
    assert_eq!(state.run(leaves), Err(Refusal::NotThere));
}

/// Why the system's dialog brought nothing is said where files are asked for, until the person asks again.
#[test]
fn why_no_files_came_is_said_in_the_dialog_until_the_next_ask() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let why = "This system has no dialog for files";
    let nothing = |was_picked| Command::Take(Handed::nothing(why.to_owned(), was_picked));
    assert_eq!(state.run(nothing(false)), Err(Refusal::NotThere));
    run(&mut state, [Command::Begin(Task::Upload)]);
    let said = |state: &State| match state.dialog() {
        Some(Dialog::Upload { adding, .. }) => adding.no_files().map(str::to_owned),
        _ => None,
    };
    let ask = Command::Pick(Pick::Files(context(SHARE)));
    for was_picked in [true, false] {
        run(&mut state, [ask.clone()]);
        assert_eq!(said(&state), None);
        run(&mut state, [nothing(was_picked)]);
        assert_eq!(said(&state).as_deref(), Some(why));
        run(&mut state, [ask.clone()]);
        assert_eq!(said(&state), None);
        run(&mut state, [nothing(was_picked)]);
        // What is dropped then is listed, since that ask is over.
        run(&mut state, [dropped(&["/a"])]);
        assert_eq!((said(&state), listed(&state).len()), (None, 1));
    }
}

/// A link in the row of an upload leads away from the dialog, and from the files that it lists. That is no word to drop
/// them, so a notice says that they went nowhere. Closing the dialog is one.
#[test]
fn a_link_out_of_the_dialog_says_which_files_it_left() {
    let world = World::new();
    for (count, said) in [
        (0, None),
        (
            1,
            Some("1 listed file wasn't uploaded, since its dialog closed."),
        ),
        (
            2,
            Some("2 listed files weren't uploaded, since their dialog closed."),
        ),
    ] {
        let mut state = world.open(&at(SHARE));
        send(&mut state, &["there"]);
        let listen = upload(&state, "there").unwrap();
        hear(&mut state, &listen, [placed(item(1), false)]);
        world.run(&mut state, Command::Begin(Task::Upload));
        run(&mut state, [Command::ChooseTarget(context(TOUR))]);
        if count > 0 {
            run(&mut state, [dropped(&["/a", "/b"][..count])]);
        }
        state.take();
        let mut closed = state.clone();
        run(&mut closed, [Command::Close]);
        assert!(closed.notices().is_empty() && closed.told().is_empty());
        let link = Command::Open(link_of(&state, "there"));
        run(&mut state, [link]);
        let notice = state.notices().get(&NoticeKey::Listed).cloned();
        assert_eq!(notice.as_ref().map(|it| it.text.as_str()), said);
        assert_eq!(state.told(), Vec::from_iter(said));
        let to = notice.map(|it| it.to);
        assert_eq!(to, said.map(|_| Location::Context(context(TOUR))));
    }
}

/// Closing the dialog is no word to send what it lists, and neither is opening it again.
#[test]
fn what_is_listed_goes_with_the_dialog() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    run(&mut state, [dropped(&["/a"]), Command::Close]);
    run(&mut state, [Command::Begin(Task::Upload)]);
    assert_eq!((listed(&state), state.uploads().len()), (Vec::new(), 0));
    assert_eq!(state.control(&Focus::Dialog(InDialog::Confirm)), None);
}

/// Another dialog may hold what a person wrote, so files don't take its place.
#[test]
fn files_are_not_taken_over_another_dialog_nor_by_a_client_that_only_reads() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    run(&mut state, [Command::Begin(Task::CreateContext)]);
    assert_eq!(state.run(dropped(&["/a"])), Err(Refusal::Covered));
    assert_eq!(state.files_listed(), None);
    let mut reading = State::new(Start {
        is_read_only: true,
        ..Start::in_zone(Zone::UTC)
    });
    assert_eq!(reading.run(dropped(&["/a"])), Err(Refusal::ReadOnly));
    assert_eq!(reading.dialog(), None);
}

/// A target that takes no files keeps what is listed, for another one.
#[test]
fn what_is_listed_waits_for_a_context_that_takes_files() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    world.run(&mut state, dropped(&["/a"]));
    world.run(&mut state, Command::ReadMore(TreeId::Target, ROOT));
    run(&mut state, [Command::ChooseTarget(context(VIEWS))]);
    assert_eq!(click(&state, InDialog::Confirm), Err(Refusal::HoldsNoFiles));
    run(&mut state, [Command::ChooseTarget(context(TOUR))]);
    let goes = Command::Upload(context(TOUR), files(&["/a"]));
    assert_eq!(click(&state, InDialog::Confirm), Ok(goes));
}

/// What isn't taken of a drop is said beside the rest of it, by its name alone. The next drop may come before a person has
/// seen that, so it stays until they put it away.
#[test]
fn what_is_not_taken_is_named_until_a_person_clears_it() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let folder = || NotTaken::new("/home/someone/tapes", "It is a folder");
    let web = || NotTaken::new("https://example.test/a", "It isn't on this machine");
    let take = |names: &[&str], refused| Command::Take(Handed::dropped(files(names), refused));
    assert_eq!(state.check(&Command::ClearRefused), Err(Refusal::NotThere));
    run(&mut state, [take(&["/a"], vec![folder()])]);
    assert_eq!(state.told(), ["1 file not taken."]);
    let refused = |state: &State| -> Vec<(String, String)> {
        let refused = state.files_listed().unwrap().refused().0.iter();
        refused
            .map(|it| (it.name().to_owned(), it.why().to_owned()))
            .collect()
    };
    let one = |name: &str, why: &str| (name.to_owned(), why.to_owned());
    let (tapes, page) = (
        one("tapes", "It is a folder"),
        one("https://example.test/a", "It isn't on this machine"),
    );
    run(&mut state, [dropped(&["/b"])]);
    assert_eq!(
        refused(&state),
        std::slice::from_ref(&tapes),
        "the next drop leaves it"
    );
    run(&mut state, [take(&[], vec![web(), folder()])]);
    assert_eq!(refused(&state), [page, tapes], "each once, the last first");
    let clear = click(&state, InDialog::ClearRefused).unwrap();
    run(&mut state, [clear.clone()]);
    assert_eq!((refused(&state).len(), listed(&state).len()), (0, 2));
    assert_eq!(state.control(&Focus::Dialog(InDialog::ClearRefused)), None);
    assert_eq!(state.run(clear), Err(Refusal::NotThere));
    assert_eq!(state.run(take(&[], Vec::new())), Err(Refusal::NotThere));

    let many = (0..130).map(|it| NotTaken::new(&format!("/{it}"), "It is a folder"));
    run(&mut state, [take(&[], many.collect())]);
    let (kept, more) = state.files_listed().unwrap().refused();
    assert_eq!((kept.len(), more), (100, 30));
}

/// What a program writes as a name may be as long as the whole list. A person sees its start, and its end with the kind of
/// file it says it is.
#[test]
fn a_name_that_is_not_taken_is_cut_to_what_a_file_can_be_called() {
    let whole = format!("{}.pdf", "a".repeat(251));
    let name = |name: &str| NotTaken::new(name, "").name().to_owned();
    assert_eq!(name(&whole), whole);
    for long in [
        "\u{E9}".repeat(1 << 19),
        format!("/tapes/{}", "\u{E9}".repeat(1 << 19)),
    ] {
        let cut = name(&format!("start{long}end.pdf"));
        assert_eq!(cut.chars().count(), 255);
        assert!(
            cut.contains('\u{2026}') && cut.ends_with("end.pdf"),
            "{cut}"
        );
    }
}

/// A name can hold what turns the rest of it around, so that a program shows as a document.
#[test]
fn a_name_shows_no_character_that_changes_how_the_rest_of_it_shows() {
    let expected = [
        ("plain name.txt", "plain name.txt"),
        // As macOS names it.
        (
            "Screenshot 2026-12-24 at 3.15.02\u{202F}PM.png",
            "Screenshot 2026-12-24 at 3.15.02 PM.png",
        ),
        ("invoice\u{202E}fdp.exe", "invoice\u{FFFD}fdp.exe"),
        ("a\u{2066}b\u{2069}c\u{200F}", "a\u{FFFD}b\u{FFFD}c\u{FFFD}"),
        (
            "two\nlines\tand\u{1B}[31m",
            "two\u{FFFD}lines\u{FFFD}and\u{FFFD}[31m",
        ),
        ("zero\u{200B}width\u{FEFF}", "zero\u{FFFD}width\u{FFFD}"),
        // Letters of any script stay, those that are read from the right, and what joins several into one.
        (
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD}.pdf",
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD}.pdf",
        ),
        (
            "\u{645}\u{6CC}\u{200C}\u{62E}",
            "\u{645}\u{6CC}\u{200C}\u{62E}",
        ),
        (
            "\u{1F469}\u{200D}\u{1F4BB}.png",
            "\u{1F469}\u{200D}\u{1F4BB}.png",
        ),
    ];
    for (name, safe) in expected {
        assert_eq!(shown(name), safe, "{name:?}");
    }
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let name = "/a/invoice\u{202E}fdp.exe";
    run(&mut state, [dropped(&[name])]);
    assert_eq!(listed(&state), ["invoice\u{FFFD}fdp.exe"]);
    // The file itself is still found by its own name.
    let goes = click(&state, InDialog::Confirm).unwrap();
    assert_eq!(goes, Command::Upload(context(SHARE), files(&[name])));
    run(&mut state, [goes]);
    assert_eq!(state.uploads()[0].name(), "invoice\u{FFFD}fdp.exe");
}

/// A frame costs by the rows that show, so a list of many shows its first hundred, and more as a person asks. The last always
/// shows, since it is the one that a list which was cut short may name wrongly.
#[test]
fn a_long_list_shows_a_hundred_rows_its_last_and_more_when_asked() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let names: Vec<String> = (0..250).map(|it| format!("/{it}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    run(&mut state, [dropped(&names)]);
    let ids: Vec<_> = state
        .files_listed()
        .unwrap()
        .files()
        .iter()
        .map(|it| it.id())
        .collect();
    let rows = |state: &State| -> Vec<usize> {
        let order = state.order().into_iter();
        let rows = order.filter_map(|it| match it {
            Focus::Dialog(InDialog::LeaveOut(id)) => ids.iter().position(|it| *it == id),
            _ => None,
        });
        rows.collect()
    };
    let more = |state: &State| {
        let control = state.control(&Focus::Dialog(InDialog::MoreFiles));
        control.map(|it| it.label)
    };
    let first = |count: usize| -> Vec<usize> { (0..count).chain([249]).collect() };
    assert_eq!(rows(&state), first(100));
    assert_eq!(more(&state).as_deref(), Some("Show 100 more of 149 files"));
    run(&mut state, [Command::ShowMoreFiles]);
    assert_eq!(rows(&state), first(200));
    // Whoever asked goes on from the first that is new.
    let new = Focus::Dialog(InDialog::LeaveOut(ids[100]));
    assert_eq!(state.take().focus, Some(new));
    assert_eq!(more(&state).as_deref(), Some("Show 49 more files"));
    run(&mut state, [Command::ShowMoreFiles]);
    assert_eq!((rows(&state), more(&state)), (first(249), None));
    assert_eq!(state.run(Command::ShowMoreFiles), Err(Refusal::NotThere));
    // With one more than show, that is the last, which shows.
    run(&mut state, [Command::Close, dropped(&names[..101])]);
    assert_eq!((rows(&state).len(), more(&state)), (101, None));
    // All of them go, whether they showed or not.
    run(&mut state, [Command::Close, dropped(&names)]);
    assert_eq!(rows(&state).len(), 101);
    let goes = click(&state, InDialog::Confirm).unwrap();
    run(&mut state, [goes]);
    assert_eq!(state.uploads().len(), 250);
}

/// One that failed waits for the person, so it stands before the others, and one that is over behind them. Of each kind the
/// newest stands first. Where so many have failed that one doesn't show even so, a notice says it, though the dialog is
/// open, and once that is closed, of them all.
#[test]
fn an_upload_that_failed_stands_first_and_a_notice_says_it_of_all_in_the_end() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    let names: Vec<String> = (0..205).map(|it| format!("/{it}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    run(&mut state, [dropped(&names)]);
    let goes = click(&state, InDialog::Confirm).unwrap();
    run(&mut state, [goes]);
    let ids: Vec<UploadId> = state.uploads().iter().map(|it| it.id()).collect();
    let rows = |state: &State| -> Vec<usize> {
        let order = state.order().into_iter();
        let rows = order.filter_map(|it| match it {
            Focus::Dialog(InDialog::Cancel(id)) => ids.iter().position(|it| *it == id),
            _ => None,
        });
        rows.collect()
    };
    let down = |from: usize, to: usize| -> Vec<usize> { (to..=from).rev().collect() };
    assert_eq!(rows(&state), down(204, 105));
    let ends = |state: &mut State, at: usize, how: Heard| {
        let listen = upload(state, &at.to_string()).unwrap();
        hear(state, &listen, [how]);
    };
    let fail = |state: &mut State, at: usize| ends(state, at, Heard::Failed(silence()));
    // The three that go end, and so does each that takes their place.
    ends(&mut state, 0, placed(item(1), false));
    for at in 2..=102 {
        fail(&mut state, at);
        assert_eq!(rows(&state)[0], at);
    }
    assert_eq!(rows(&state), down(102, 3));
    assert!(state.notices().is_empty(), "each showed as it failed");
    fail(&mut state, 1);
    let said = |state: &State| -> Vec<_> {
        let notices = state.notices().iter();
        let said = notices.map(|(key, it)| (key.clone(), it.text.clone()));
        said.collect()
    };
    assert!(matches!(said(&state)[..], [(NoticeKey::Upload(id), _)] if id == ids[1]));
    let more = state
        .control(&Focus::Dialog(InDialog::MoreUploads))
        .unwrap();
    assert_eq!(more.label, "Show 100 more of 105 uploads");
    state.take();
    run(&mut state, [Command::ShowMoreUploads]);
    // Whoever asked goes on from the first that is new.
    let new = Focus::Dialog(InDialog::Pause(ids[2]));
    assert_eq!(state.take().focus, Some(new));
    assert_eq!(rows(&state), [down(102, 1), down(204, 107)].concat());
    run(&mut state, [Command::ShowMoreUploads]);
    let all = [down(102, 1), down(204, 103), vec![0]].concat();
    assert_eq!(rows(&state), all, "what is over is last");
    // One that goes on is behind those that wait for the person.
    run(&mut state, [Command::GoOn(ids[2])]);
    let all = [down(102, 3), vec![1], down(204, 103), vec![2, 0]].concat();
    assert_eq!(rows(&state), all);
    // Nobody knows how far down the person looked, so with the dialog closed one line says it of all that failed. It leads
    // back to them.
    run(&mut state, [Command::Close]);
    let stopped = |count: usize| {
        let text = "uploads stopped before they were done. Upload says why.";
        vec![(NoticeKey::Uploads, format!("{count} {text}"))]
    };
    assert_eq!(said(&state), stopped(101));
    run(&mut state, [Command::ToggleNotices]);
    let follow = state
        .control(&Focus::Notices(InNotices::Follow(NoticeKey::Uploads)))
        .unwrap();
    assert_eq!(follow.kind.click(), Some(&Ok(Command::Begin(Task::Upload))));
    run(&mut state, [Command::GoOn(ids[1])]);
    assert_eq!(said(&state), stopped(100));
    fail(&mut state, 103);
    assert_eq!(
        said(&state),
        stopped(101),
        "one that fails since is one more"
    );
    run(&mut state, [Command::Dismiss(NoticeKey::Uploads)]);
    assert!(state.notices().is_empty());
    fail(&mut state, 104);
    assert!(matches!(said(&state)[..], [(NoticeKey::Upload(id), _)] if id == ids[104]));
}

/// The context went while the file was on its way. The file is with the service and in no context, and trying again would
/// come to the same, so the person is told that, and is left with nothing that leads nowhere.
#[test]
fn a_file_whose_context_is_gone_as_it_arrives_is_said_to_be_in_none() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a"]);
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [Heard::Sent(Sent::Homeless(item(7)))]);
    let arrived = "arrived, but its context is gone, so it was put in none";
    let told = format!("a {arrived}. Choosing the file again for another context puts it there.");
    assert_eq!(state.told(), [&told[..]]);
    // The notice leads to the dialog, since the context is no place.
    assert_eq!(state.notices().get(&NoticeKey::Uploads).unwrap().text, told);
    run(&mut state, [Command::Begin(Task::Upload)]);
    let stands = format!("It {arrived}. Choose the file again for another context to put it there");
    let it = named(&state, "a");
    assert_eq!(it.to_string(), stands);
    assert_eq!((it.is_over(), it.item()), (true, None));
    assert_eq!(state.goes_into(it), None);
    let id = it.id();
    let label = |control| state.control(&Focus::Dialog(control)).map(|it| it.label);
    assert_eq!(label(InDialog::Uploaded(id)), None);
    assert_eq!(label(InDialog::Pause(id)), None);
    assert_eq!(label(InDialog::Cancel(id)).as_deref(), Some("Clear a"));
    // The next client finds it out anew, for a person who hasn't seen it, until they clear it.
    let note = |state: &State| {
        let mut waits = state.waits_for().into_iter();
        waits.find_map(|it| match it.request {
            Request::Note(_, noted) => Some(noted.is_some()),
            _ => None,
        })
    };
    assert_eq!(note(&state), Some(true));
    world.settle(&mut state);
    run(&mut state, [Command::Clear(id)]);
    assert!(state.uploads().is_empty() && state.notices().is_empty());
    assert_eq!(note(&state), Some(false));
}

/// The same with a service: what the person is told to do puts the file where they choose, and makes no second item.
#[test]
fn a_file_chosen_again_for_another_context_is_put_there() {
    let place = Place::new("homeless", Store::new(4, |it| it));
    let file = place.file("a.txt", b"one tape");
    let mut app = place.open(&share());
    finished(&mut app, SOON);
    place.store.contexts.remove(SHARED);
    support::files::send(&mut app, [file.clone()]);
    finished(&mut app, SOON);
    let [it] = app.state().uploads() else {
        panic!("{:?}", app.state().uploads());
    };
    assert!(it.is_homeless(), "{it}");
    assert_eq!(place.store.items()[0].contexts, [""; 0]);
    let taken = Command::Take(Handed::dropped(vec![file], Vec::new()));
    run_all(&mut app, [taken, Command::ChooseTarget(ROOT)]);
    let goes = click(app.state(), InDialog::Confirm).unwrap();
    run_all(&mut app, [goes]);
    finished(&mut app, SOON);
    let items = place.store.items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].contexts, [ROOT.to_string()]);
    assert_eq!(app.state().uploads()[1].to_string(), "Uploaded");
}

/// What was on its way as a person paused may be lost, so what the service has said it keeps is all that is said.
#[test]
fn a_paused_upload_says_what_the_service_keeps() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["a"]);
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [sending(60, Reached::Nothing)]);
    assert_eq!(named(&state, "a").sent(), Some((60, 100)));
    let id = named(&state, "a").id();
    run(
        &mut state,
        [Command::Begin(Task::Upload), Command::Pause(id)],
    );
    assert_eq!(named(&state, "a").sent(), Some((30, 100)));
}

/// Files that are called the same say which folder each is in after they are sent, too, for as long as there are several.
#[test]
fn sent_files_of_one_name_say_which_folder_each_is_in() {
    let world = World::new();
    let mut state = world.open(&at(SHARE));
    send(&mut state, &["x/a", "y/a", "x/b"]);
    let said =
        |state: &State| -> Vec<String> { state.uploads().iter().map(|it| it.said()).collect() };
    assert_eq!(said(&state), ["a in /x", "a in /y", "b"]);
    run(&mut state, [Command::Begin(Task::Upload)]);
    let first = state.uploads()[0].id();
    let pause = state.control(&Focus::Dialog(InDialog::Pause(first)));
    assert_eq!(pause.unwrap().label, "Pause a in /x");
    let listen = upload(&state, "a").unwrap();
    hear(&mut state, &listen, [placed(item(1), false)]);
    run(&mut state, [Command::Clear(first)]);
    assert_eq!(said(&state), ["a", "b"]);
}

/// A context that a row or the button names is read where the tree hasn't it, or hasn't read it itself. One that can't be
/// read takes no files, as in the web client, and is tried again when it is chosen again or the service is back.
#[test]
fn a_context_is_read_for_its_name_and_before_files_go_into_it() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    send(&mut state, &["a"]);
    let mut state = State::new(Start {
        left: Left {
            uploads: vec![(0, noted_of(&state))],
            ..Left::default()
        },
        ..Start::in_zone(Zone::UTC)
    });
    let but = |state: &mut State, answer: &dyn Fn() -> Option<Answer>| {
        state.settle_with(|request| match request {
            Request::Path(id) if *id == context(PSYOPS) => answer(),
            _ => world.answer(request),
        });
    };
    run(&mut state, [Command::Begin(Task::Upload)]);
    but(&mut state, &|| None);
    let into = |state: &State| state.goes_into(named(state, "a")).unwrap();
    assert_eq!(into(&state), "into a context whose name isn't read yet");
    for (error, said) in [
        (silence(), "into a context whose name can't be read"),
        (support::gone(), "into a context that is gone"),
    ] {
        let mut state = state.clone();
        but(&mut state, &|| Some(Answer::Path(Err(error.clone()))));
        assert_eq!(into(&state), said);
    }
    // Its name is being read as it changes.
    let mut named_anew = state.clone();
    let is_its = |it: &Wait| it.request == Request::Path(context(PSYOPS));
    let early = named_anew.waits_for().into_iter().find(is_its).unwrap();
    let old = world.answer(&early.request).unwrap();
    let events = the_events(&named_anew);
    let put = Happening::ContextPut {
        context: context(PSYOPS),
        parent: Some(context(SHARE)),
        how: Put::Renamed,
    };
    named_anew.hear(&events, happened(put));
    named_anew.answer(&early, old);
    assert!(named_anew.waits_for().iter().any(is_its), "read once more");

    world.settle(&mut state);
    assert_eq!(into(&state), "into share/psyops");

    world.run(&mut state, Command::Expand(TreeId::Target, context(SHARE)));
    run(&mut state, [Command::ChooseTarget(context(PSYOPS))]);
    let pick = Command::Pick(Pick::Files(context(PSYOPS)));
    assert_eq!(
        click(&state, InDialog::Choose),
        Ok(pick.clone()),
        "the tree has read it"
    );
    let events = the_events(&state);
    state.hear(&events, missed());
    let fails = || Some(Answer::Path(Err(silence())));
    but(&mut state, &fails);
    assert_eq!(state.marked(TreeId::Target), Some(context(PSYOPS)));
    assert_eq!(click(&state, InDialog::Choose), Err(Refusal::Unreadable));
    run(&mut state, [dropped(&["/b"])]);
    assert_eq!(click(&state, InDialog::Confirm), Err(Refusal::Unreadable));
    let connected = |missed| mikoshi_domain::events::Heard::Connected { missed };
    let lost = mikoshi_domain::events::Heard::Lost(silence());
    for back in [vec![], vec![connected(true)], vec![lost, connected(false)]] {
        let mut state = state.clone();
        if back.is_empty() {
            run(&mut state, [Command::ChooseTarget(context(PSYOPS))]);
        }
        let events = the_events(&state);
        for heard in back {
            state.hear(&events, Heard::Events(heard));
        }
        world.settle(&mut state);
        assert_eq!(click(&state, InDialog::Choose), Ok(pick.clone()));
    }
}
