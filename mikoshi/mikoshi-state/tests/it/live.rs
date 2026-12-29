//! The whole client, by commands alone, against this experiment's own Mikoshi and no other:
//!
//! ```sh
//! mise run live
//! ```
//!
//! It changes only the contexts it makes, which it removes again. It needs the demo tree. None asks
//! the agent, which may cost money: what does is in `live_ask` and `live_agents`.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::support::files::send;
use crate::support::live::{
    Cleanup, HalfSent, ItemCleanup, app, app_as, app_in, app_on, breaking, client, finish,
    in_pieces, new_context, relayed, run,
};
use mikoshi_domain::chat::{SessionName, Sessions};
use mikoshi_domain::content::recording::{Now, Recordings, State as Playable};
use mikoshi_domain::content::{Part, Preview};
use mikoshi_domain::contexts::{Move, Name, NewContext};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_domain::stages::{Stage, Standing};
use mikoshi_domain::time::Timestamp;
use mikoshi_domain::uploads::Doing;
use mikoshi_fixture::server::{Received, SOON, runtime};
use mikoshi_fixture::speaker::Quiet;
use mikoshi_state::app::App;
use mikoshi_state::command::{Change, Command, Field, Playing, Refusal, RuleEdit, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InHeader};
use mikoshi_state::kit::controls::{Key, Press};
use mikoshi_state::location::Location;
use mikoshi_state::service::Options;
use mikoshi_state::signals::SignalsView;
use mikoshi_state::state::{Live, State};
use mikoshi_state::tree::{RowKey, TreeId};
use mikoshi_state::uploads::Stage as Uploaded;
use mikoshi_state::view::{ItemView, View};
use native_core::request::Access;
use native_fixture::server::once;
use native_markdown::Block;

/// How many lines the text has whose ingest is watched.
const LINES: usize = 1_000;
/// The longest a small text's ingest may take, which waits for a model of another machine.
const INGEST: Duration = Duration::from_secs(120);

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn the_demo_tree_is_walked_listed_and_searched() {
    let mut app = app(Access::ReadOnly);
    let mut seen = 0;
    while let Some(next) = {
        let row = app.state().tree(TreeId::Side).unwrap().row(seen);
        row.map(|row| row.key)
    } {
        match next {
            RowKey::Context(id) => {
                run(&mut app, Command::Open(Location::Context(id)));
                assert!(app.state().path().shown().is_some());
                let View::Context(view) = app.state().view() else {
                    panic!("{:?}", app.state().view());
                };
                assert!(view.covered().shown().is_some());
                let expand = Command::Expand(TreeId::Side, id);
                if app.state().check(&expand).is_ok() {
                    run(&mut app, expand);
                }
                seen += 1;
            }
            RowKey::More(id, _) => _ = run(&mut app, Command::ReadMore(TreeId::Side, id)),
            RowKey::Unreadable(..) => panic!("{next:?}"),
        }
    }
    println!("{seen} contexts");
    assert!(seen > 1);
    run(&mut app, Command::Open(Location::HOME));
    run(&mut app, Command::Write(Field::Search, "ghost".into()));
    let search = Focus::Header(InHeader::Search);
    assert_eq!(app.press(&search, &Press::from(Key::Enter)), Some(Ok(())));
    finish(&mut app);
    let View::Search(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let found = view.asked().unwrap().found.shown().unwrap();
    println!("{} matches", found.matches.found.len());
    assert!(!found.matches.found.is_empty());
}

/// What is here of text, of other kinds, and of events the service no longer keeps is the demo tree's.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn the_first_items_show_what_is_in_them_and_how_their_ingest_went() {
    let mut app = app(Access::ReadOnly);
    let View::Context(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let items = view.covered().shown().unwrap().page.items.iter().flatten();
    let items: Vec<_> = items.map(|item| item.id).take(8).collect();
    assert!(!items.is_empty());
    for item in items {
        let place = Location::Item {
            context: ContextId::ROOT,
            item,
        };
        run(&mut app, Command::Open(place));
        fn shown(state: &State) -> Option<&ItemView> {
            match state.view() {
                View::Item(view) => Some(view),
                _ => None,
            }
        }
        app.wait_until(SOON, |state| {
            let stages = shown(state).and_then(|view| view.stages());
            stages.is_none_or(|stages| stages.stages().is_over())
        });
        let view = shown(app.state()).unwrap();
        let item = &view.detail().shown().unwrap().item;
        let content = view.content().unwrap().shown();
        let what = match content.shown() {
            Some(Preview::Text(text)) => format!("{:?}, {:?}", text.kind, text.part),
            Some(other) => format!("{other:?}").chars().take(9).collect(),
            None => format!("{:?}", content.error()),
        };
        println!("{}, {}: {what}", item.media_type, item.size);
        if item.media_type.starts_with("text/") {
            assert!(matches!(
                content.shown(),
                Some(Preview::Text(_) | Preview::Empty)
            ));
        }
        if let Some(stages) = view.stages() {
            assert_eq!(*stages.live(), Live::Connected);
            for stage in view.steps().into_iter().flatten() {
                println!("  {}: {:?}, {:?}", stage.name, stage.standing, stage.note);
            }
        }
    }
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_context_is_made_renamed_moved_taken_back_and_deleted() {
    let mut app = app(Access::ReadWrite);
    let made = format!("mikoshi-state-test-{}", std::process::id());
    run(&mut app, Command::Begin(Task::CreateContext));
    run(&mut app, Command::Write(Field::Name, made.clone()));
    let confirm = Focus::Dialog(InDialog::Confirm);
    assert_eq!(app.click(&confirm), Some(Ok(())));
    assert_eq!(finish(&mut app), [format!("Created {made}.")]);
    let top = app.state().selected();
    assert_ne!(top, ContextId::ROOT);
    let _cleanup = Cleanup(top);

    let child = |text: &str| {
        Command::Change(Change::CreateContext(NewContext {
            parent: top,
            name: Name::new(text).unwrap(),
            filter: None,
        }))
    };
    run(&mut app, child("a"));
    let a = app.state().selected();
    run(&mut app, child("b"));
    let b = app.state().selected();
    let rename = Change::RenameContext(b, Name::new("c").unwrap());
    assert_eq!(run(&mut app, Command::Change(rename)), ["Renamed b to c."]);
    let to = Move {
        parent: a,
        name: None,
    };
    run(&mut app, Command::Change(Change::MoveContext(b, to)));
    assert_eq!(app.state().search_prompt(), format!("Search {made}/a/c"));
    run(&mut app, Command::Undo);
    assert_eq!(app.state().search_prompt(), format!("Search {made}/c"));
    assert_eq!(
        app.state().check(&Command::Undo),
        Err(Refusal::NothingToUndo)
    );

    run(&mut app, Command::Open(Location::Context(top)));
    run(&mut app, Command::Begin(Task::DeleteContext));
    assert_eq!(app.click(&confirm), Some(Ok(())));
    finish(&mut app);
    let asked = app.state().removal().map(ToString::to_string);
    let asked = asked.unwrap();
    assert!(asked.contains("2 descendants"), "{asked}");
    assert_eq!(app.click(&confirm), Some(Ok(())));
    assert_eq!(
        finish(&mut app),
        [format!("Deleted {made} and its 2 descendants.")]
    );
    assert_eq!(app.state().location(), Location::HOME);
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn what_one_client_changes_shows_in_another() {
    let mut ours = app(Access::ReadWrite);
    let mut theirs = app(Access::ReadWrite);
    let is_live = |app: &mut App| {
        app.wait_until(SOON, |state| *state.live() == Live::Connected);
        assert_eq!(app.state().live(), &Live::Connected);
    };
    is_live(&mut ours);
    is_live(&mut theirs);
    let made = format!("mikoshi-state-test-{}-live", std::process::id());
    let create = Change::CreateContext(NewContext {
        parent: ContextId::ROOT,
        name: Name::new(made).unwrap(),
        filter: None,
    });
    run(&mut ours, Command::Change(create));
    let top = ours.state().selected();
    let _cleanup = Cleanup(top);
    let sessions = Sessions::new(client(Access::ReadWrite));
    let session = runtime()
        .block_on(sessions.create(top, &once()))
        .unwrap()
        .id;
    let there = Location::Session {
        context: top,
        session,
        agent: None,
    };
    run(&mut ours, Command::Open(there));
    let thread = ours.state().shown_chat().unwrap().thread();
    assert!(thread.shown().is_some(), "{thread:?}");
    let name = SessionName::new("Ghosts").unwrap();
    let rename = Change::RenameSession(top, session, name);
    let told = run(&mut ours, Command::Change(rename));
    assert!(told[0].ends_with(" to Ghosts."), "{told:?}");

    run(&mut theirs, Command::Open(Location::Context(top)));
    run(&mut theirs, Command::Begin(Task::EditRules));
    let own = |state: &State| {
        let Some(Dialog::Rules { read, .. }) = state.dialog() else {
            return Vec::new();
        };
        let own = read.shown().map(|ruled| ruled.rules.own.clone());
        own.unwrap_or_default()
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
    };
    assert_eq!(own(theirs.state()), []);
    let rule = NewRule {
        tool: "search".to_owned(),
        only: None,
        effect: Effect::Deny,
    };
    let added = run(&mut ours, Command::Change(Change::AddRule(top, rule)));
    assert_eq!(added, ["Added a rule for search."]);
    theirs.wait_until(SOON, |state| own(state).len() == 1);
    let rules = own(theirs.state());
    assert_eq!(rules.len(), 1);
    let remove = Change::RemoveRule(top, rules[0].id);
    assert_eq!(
        run(&mut ours, Command::Change(remove)),
        ["Removed the rule."]
    );
    theirs.wait_until(SOON, |state| own(state).is_empty());
    assert_eq!(own(theirs.state()), []);

    let name = Name::new("renamed-by-the-test").unwrap();
    run(&mut ours, Command::Change(Change::RenameContext(top, name)));
    let shows = |state: &State| state.search_prompt() == "Search renamed-by-the-test";
    theirs.wait_until(SOON, shows);
    assert!(shows(theirs.state()), "{}", theirs.state().search_prompt());
}

/// A write whose answer is lost after it reached the service is never sent again, and the person is told that it
/// may have been done: the service holds it once.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_context_made_over_a_connection_that_breaks_is_sent_once_and_held_once() {
    let way = breaking("POST /api/contexts");
    let mut app = app_on(way.client());
    let made = format!("mikoshi-state-broken-{}", std::process::id());
    let create = Change::CreateContext(NewContext {
        parent: ContextId::ROOT,
        name: Name::new(&made).unwrap(),
        filter: None,
    });
    let told = run(&mut app, Command::Change(create));
    let contexts = mikoshi_domain::contexts::Contexts::new(client(Access::ReadOnly));
    let children = runtime().block_on(contexts.children(ContextId::ROOT, &Default::default()));
    let children = children.unwrap().items.into_iter().flatten();
    let held: Vec<_> = children.filter(|it| it.name().as_str() == made).collect();
    let _cleanups: Vec<Cleanup> = held.iter().map(|it| Cleanup(it.id())).collect();
    let writes = way.arrived().into_iter();
    let writes: Vec<_> = writes.filter(|it| it.line.starts_with("POST")).collect();
    assert_eq!(writes.len(), 1, "sent once");
    assert!(writes[0].header("idempotency-key").is_some());
    assert!(
        told.iter().any(|it| it.contains("may have been done")),
        "{told:?}"
    );
    assert_eq!(held.len(), 1, "the service holds it once");
}

/// A real file, by the service itself: half of it is sent when the client ends, the next client sends what is missing
/// and no more, it is placed, and its ingest reads it. It goes in pieces of 1 KB, so that a small file has a middle.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_file_that_was_half_sent_goes_on_after_a_restart_is_placed_and_is_read() {
    const PIECE: usize = 1024;
    let made = format!("mikoshi-state-upload-{}", std::process::id());
    let into = new_context(&made);
    println!("context {into}");
    let _cleanup = Cleanup(into);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-upload");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("a note of the test.txt");
    let text: String = (0..64)
        .map(|line| format!("{made}, line {line}: the lighthouse keeper counted the boats.\n"))
        .collect();
    fs::write(&path, &text).unwrap();
    let pieces = text.len().div_ceil(PIECE);

    let room = Arc::new(AtomicUsize::new(pieces / 2));
    let way = in_pieces(PIECE, Arc::clone(&room));
    let _half = HalfSent(&folder, way.client());
    let mut first = app_in(&folder, way.client());
    run(&mut first, Command::Open(Location::Context(into)));
    send(&mut first, [path]);
    let is_stuck = |state: &State| {
        let now = state.uploads()[0].now();
        now.is_some_and(|now| matches!(now.doing, Doing::Waiting(_)))
    };
    first.wait_until(SOON, is_stuck);
    assert!(is_stuck(first.state()), "{}", first.state().uploads()[0]);
    drop(first);
    way.arrived();

    room.store(usize::MAX, Ordering::SeqCst);
    let mut second = app_in(&folder, way.client());
    let told = second.wait_until(SOON, |state| state.uploads()[0].is_over());
    let upload = &second.state().uploads()[0];
    println!("{told:?}\n{upload}, as {:?}", upload.item());
    let item = upload.item().unwrap();
    let _cleanup_item = ItemCleanup(item);
    let sent = way.arrived().into_iter();
    let sent: Vec<_> = sent.filter(|it| it.line.starts_with("PATCH")).collect();
    let bytes: usize = sent.iter().map(|it| it.bytes.len()).sum();
    assert_eq!(
        bytes,
        text.len() - pieces / 2 * PIECE,
        "what was missing, once"
    );

    let mut third = app(Access::ReadOnly);
    run(
        &mut third,
        Command::Open(Location::Item {
            context: into,
            item,
        }),
    );
    let shown = |state: &State| match state.view() {
        View::Item(view) => view.stages().is_some_and(|it| it.stages().is_over()),
        _ => false,
    };
    third.wait_until(INGEST, shown);
    assert!(shown(third.state()), "the ingest ended");
    let View::Item(view) = third.state().view() else {
        panic!("{:?}", third.state().view());
    };
    let steps: Vec<_> = view.steps().into_iter().flatten().collect();
    for stage in &steps {
        println!("  {}: {:?}, {:?}", stage.name, stage.standing, stage.note);
    }
    let is_done = |it: &Stage| it.standing == Standing::Complete;
    assert!(!steps.is_empty() && steps.iter().all(is_done), "{steps:?}");
    let Some(Preview::Text(kept)) = view.content().unwrap().shown().shown() else {
        panic!("{:?}", view.content().unwrap().shown());
    };
    let read = kept.document.blocks().iter().flat_map(Block::texts);
    let read: Vec<&str> = read.flat_map(|it| it.as_str().lines()).collect();
    let sent: Vec<&str> = text.lines().collect();
    assert_eq!((read, kept.part), (sent, Part::Whole));
    let items = mikoshi_domain::items::Items::new(client(Access::ReadOnly));
    let held = runtime().block_on(items.covered(into, &Default::default()));
    let held: Vec<_> = held
        .unwrap()
        .items
        .into_iter()
        .flatten()
        .map(|it| it.id)
        .collect();
    assert_eq!(held, [item], "it is there once");
}

/// A text's ingest is heard to its end, each stage with its time. The stages stay open for whoever watched it end, and are
/// closed for whoever comes after. The text is long enough that its ingest goes on still as the item is read.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_files_stages_are_heard_as_they_come() {
    let made = format!("mikoshi-state-stages-{}", std::process::id());
    let into = new_context(&made);
    println!("context {into}");
    let _cleanup = Cleanup(into);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-stages");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("a note of the test.txt");
    let lines = (0..LINES).map(|it| format!("{made}: the lighthouse keeper counted {it} boats.\n"));
    fs::write(&path, lines.collect::<String>()).unwrap();
    let mut app = app(Access::ReadOnly);
    run(&mut app, Command::Open(Location::Context(into)));
    // That one listens to nothing, so another app watches.
    let mut sends = app_in(&folder, client(Access::ReadWrite));
    run(&mut sends, Command::Open(Location::Context(into)));
    send(&mut sends, [path]);
    sends.wait_until(SOON, |state| state.uploads()[0].is_over());
    let item = sends.state().uploads()[0].item().unwrap();
    let _cleanup_item = ItemCleanup(item);

    fn shown(state: &State) -> &ItemView {
        match state.view() {
            View::Item(view) => view,
            other => panic!("{other:?}"),
        }
    }
    let place = Location::Item {
        context: into,
        item,
    };
    // To open it alone, for `run` waits until nothing goes on.
    assert_eq!(app.run(Command::Open(place.clone())), Ok(()));
    let has_watched = Cell::new(false);
    let begin = Instant::now();
    app.wait_until(INGEST, |state| {
        let view = shown(state);
        let goes_on = view.ingest().is_some_and(|it| !it.is_ended());
        has_watched.set(has_watched.get() || goes_on);
        let stages = view.steps().into_iter().flatten();
        let stages: Vec<_> = stages
            .map(|it| (it.name, it.standing, it.attempt, it.note))
            .collect();
        println!(
            "{:?}, open: {}, {stages:?}",
            begin.elapsed(),
            view.shows_stages()
        );
        // Its read says that it is over, a moment after its events do.
        let is_over = view.ingest().is_some_and(|it| it.is_ended());
        is_over && view.stages().is_some_and(|it| it.stages().is_over())
    });
    let view = shown(app.state());
    let steps = view.steps().unwrap();
    let is_done = |it: &Stage| it.standing == Standing::Complete && it.ended.is_some();
    assert!(steps.iter().all(is_done), "{steps:?}");
    assert!(has_watched.get(), "it was over before it was read");
    assert!(view.shows_stages(), "it was watched as it ended");
    let mut late = app_on(client(Access::ReadOnly));
    run(&mut late, Command::Open(place));
    let view = shown(late.state());
    assert!(view.ingest().is_some_and(|it| it.is_ended()));
    assert!(!view.shows_stages(), "it was over as they came");
}

/// The signal flow is read from the relay's end and never from its beginning, and a connection that broke is taken up where it
/// broke: a file that was sent and read meanwhile shows whole. A view that is opened again begins at the end again.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn the_signal_flow_is_read_from_the_end_and_on_from_where_it_broke() {
    fn shown(state: &State) -> &SignalsView {
        state.signals().unwrap()
    }
    fn is_over(state: &State, name: &str) -> bool {
        let flow = shown(state).flow();
        let mut jobs = flow.jobs().filter(|it| it.name() == name);
        jobs.any(|it| flow.waterfall(it.id, []).is_some_and(|it| !it.is_open()))
    }
    let made = format!("mikoshi-state-signals-{}", std::process::id());
    let into = new_context(&made);
    println!("context {into}");
    let _cleanup = Cleanup(into);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-signals");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let names = ["heard", "missed"].map(|it| format!("{it} {}.txt", std::process::id()));
    let mut sends = app_in(&folder, client(Access::ReadWrite));
    run(&mut sends, Command::Open(Location::Context(into)));
    let mut made_items = Vec::new();
    // One small file, and only once the one before it is over.
    let mut give = |index: usize| {
        let path = folder.join(&names[index]);
        let text = format!("{made}: the lighthouse keeper counted {index} boats.\n");
        fs::write(&path, text).unwrap();
        send(&mut sends, [path]);
        let is_sent = |state: &State| {
            let uploads = state.uploads();
            uploads.len() > index && uploads.iter().all(|it| it.is_over())
        };
        sends.wait_until(SOON, is_sent);
        let uploads = sends.state().uploads().iter();
        let new = uploads
            .filter_map(|it| it.item())
            .find(|it| !made_items.contains(it));
        let item = new.unwrap();
        made_items.push(item);
        println!("item {item}");
        ItemCleanup(item)
    };

    let is_open = Arc::new(AtomicBool::new(true));
    let way = relayed(Arc::clone(&is_open));
    let mut app = app_on(way.client());
    run(&mut app, Command::Open(Location::Signals));
    app.wait_until(SOON, |state| *shown(state).live() == Live::Connected);
    assert_eq!(shown(app.state()).flow().jobs().count(), 0, "from the end");
    let _first = give(0);
    app.wait_until(INGEST, |state| is_over(state, &names[0]));
    let view = shown(app.state());
    assert!(is_over(app.state(), &names[0]), "{}", view.standing());
    println!("{}: {}", view.standing(), view.counted());
    let of_first = view.flow().log().len();

    is_open.store(false, Ordering::SeqCst);
    let _second = give(1);
    is_open.store(true, Ordering::SeqCst);
    app.wait_until(INGEST, |state| is_over(state, &names[1]));
    let view = shown(app.state());
    assert!(is_over(app.state(), &names[1]), "{}", view.standing());
    assert_eq!((view.live(), view.gaps()), (&Live::Connected, 0));
    let asked = way.arrived().into_iter();
    let asked: Vec<_> = asked.filter(|it| it.line.contains("start=end")).collect();
    let from = |it: &Received| it.header("last-event-id").map(str::to_owned);
    assert_eq!(from(&asked[0]), None);
    let on = asked.last().and_then(from);
    assert!(on.is_some(), "it reads on from the last that it had");
    assert!(view.flow().log().len() > of_first, "what was read stays");
    let queue = view.flow().pressure(Timestamp::now()).queue_text();
    println!("{}: {}, {queue}", view.standing(), view.counted());
    let jobs = view.flow().jobs().map(|it| it.name().into_owned());
    let jobs: Vec<_> = jobs.filter(|it| names.contains(it)).collect();
    assert_eq!(
        jobs,
        [&*names[1], &*names[0]],
        "each once, the latest first"
    );

    run(&mut app, Command::Open(Location::HOME));
    run(&mut app, Command::Open(Location::Signals));
    app.wait_until(SOON, |state| *shown(state).live() == Live::Connected);
    let mut jobs = shown(app.state()).flow().jobs();
    assert!(jobs.all(|it| !names.contains(&it.name().into_owned())));
}

/// The service takes a file whose context is deleted half-way, and makes an item of it in no context. The client says so, and
/// the same file chosen for another context is put there, as that one item.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_file_whose_context_goes_half_way_is_said_to_be_in_none_and_can_be_put_elsewhere() {
    const PIECE: usize = 1024;
    let made = format!("mikoshi-state-homeless-{}", std::process::id());
    let gone = new_context(&made);
    println!("context {gone}");
    let _cleanup = Cleanup(gone);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-homeless");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("a note of the test.txt");
    let line = format!("{made}: nobody counted the boats.\n");
    fs::write(&path, line.repeat(80)).unwrap();

    let room = Arc::new(AtomicUsize::new(1));
    let way = in_pieces(PIECE, Arc::clone(&room));
    let _half = HalfSent(&folder, way.client());
    let mut own = app_in(&folder, way.client());
    run(&mut own, Command::Open(Location::Context(gone)));
    send(&mut own, [path.clone()]);
    let is_stuck = |state: &State| {
        let now = state.uploads()[0].now();
        now.is_some_and(|now| matches!(now.doing, Doing::Waiting(_)))
    };
    own.wait_until(SOON, is_stuck);
    assert!(is_stuck(own.state()), "{}", own.state().uploads()[0]);
    let contexts = mikoshi_domain::contexts::Contexts::new(client(Access::ReadWrite));
    let deleted = runtime().block_on(contexts.delete(gone, 0, &once()));
    assert!(deleted.is_ok(), "{deleted:?}");
    room.store(usize::MAX, Ordering::SeqCst);
    own.wait_until(SOON, |state| state.uploads()[0].is_over());
    let upload = &own.state().uploads()[0];
    let Uploaded::Homeless(item) = *upload.stage() else {
        panic!("{upload}");
    };
    println!("item {item}: {upload}");
    let _cleanup_item = ItemCleanup(item);

    let into = new_context(&format!("{made}-other"));
    println!("context {into}");
    let _cleanup_other = Cleanup(into);
    run(&mut own, Command::Open(Location::Context(into)));
    send(&mut own, [path]);
    own.wait_until(SOON, |state| state.uploads()[1].is_over());
    assert_eq!(own.state().uploads()[1].item(), Some(item));
}

/// What the dialog of tool rules does, on the real service: a rule is added and removed by the controls a person has. And what
/// the service answers to a rule that is there already, a tool it doesn't know, a target that is gone, and a rule removed
/// twice, on which the dialog's own rules rest.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_rule_is_added_and_removed_by_the_dialog_and_the_service_takes_what_it_is_sent() {
    let made = format!("mikoshi-state-rules-{}", std::process::id());
    let on = new_context(&made);
    let _cleanup = Cleanup(on);
    let target = new_context(&format!("{made}-target"));
    let _cleanup_target = Cleanup(target);
    let mut app = app(Access::ReadWrite);
    run(&mut app, Command::Open(Location::Context(on)));
    run(&mut app, Command::Begin(Task::EditRules));
    for edit in [
        RuleEdit::Tool("search".to_owned()),
        RuleEdit::Effect(Effect::Deny),
    ] {
        run(&mut app, Command::EditRule(edit));
    }
    let confirm = Focus::Dialog(InDialog::Confirm);
    assert_eq!(app.click(&confirm), Some(Ok(())));
    assert_eq!(finish(&mut app), ["Added the rule deny search."]);

    let rules = mikoshi_domain::rules::Rules::new(client(Access::ReadWrite));
    let wait = |rule: &NewRule| runtime().block_on(rules.add(on, rule, &once()));
    let deny = |tool: &str, only: Option<ContextId>| NewRule {
        tool: tool.to_owned(),
        only: only.map(|it| ("target".to_owned(), vec![it.to_string()])),
        effect: Effect::Deny,
    };
    assert_eq!(wait(&deny("search", None)).unwrap().tool, "search");
    let unknown = wait(&deny("shell", None)).unwrap_err().to_string();
    assert!(unknown.contains("unknown tool"), "{unknown}");
    let contexts = mikoshi_domain::contexts::Contexts::new(client(Access::ReadWrite));
    let deleted = runtime().block_on(contexts.delete(target, 0, &once()));
    assert!(deleted.is_ok(), "{deleted:?}");
    let gone = wait(&deny("start_subagent", Some(target))).unwrap();
    assert_eq!(gone.values, [target.to_string()]);
    run(&mut app, Command::Reload);
    let Some(Dialog::Rules { read, .. }) = app.state().dialog() else {
        panic!("{:?}", app.state().dialog());
    };
    let ruled = read.shown().unwrap().clone();
    let own: Vec<_> = ruled.rules.own.iter().flatten().collect();
    assert_eq!(own.len(), 3);
    for rule in &own {
        let remove = Focus::Dialog(InDialog::RemoveRule(rule.id));
        assert_eq!(app.click(&remove), Some(Ok(())));
        let told = format!("Removed the rule {}.", ruled.words(rule));
        assert_eq!(finish(&mut app), [told]);
        let again = runtime().block_on(rules.remove(on, rule.id, &once()));
        assert!(again.is_err_and(|it| it.is_gone()));
    }
    let left = runtime().block_on(rules.of(on)).unwrap();
    assert_eq!(left.own, []);
}

/// The demo's recording, fetched whole and played by a speaker that takes no device: to a place, on from there, and gone as a
/// person goes elsewhere.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_recording_is_fetched_as_a_person_plays_it_and_stops_as_they_leave() {
    let quiet = Quiet::default();
    let speaker = quiet.clone();
    let options = Options {
        recordings: Some(Recordings::new(move || speaker.clone())),
        ..Options::default()
    };
    let mut app = app_as(client(Access::ReadOnly), options);
    let contexts = Location::HOME;
    run(&mut app, Command::Write(Field::Search, "ghost tape".into()));
    let search = Focus::Header(InHeader::Search);
    assert_eq!(app.press(&search, &Press::from(Key::Enter)), Some(Ok(())));
    finish(&mut app);
    let View::Search(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let found = &view.asked().unwrap().found.shown().unwrap().matches.found;
    let tape = found
        .iter()
        .find(|it| it.name.as_ref().is_some_and(|name| name.ends_with(".ogg")));
    let item = tape.unwrap().item;
    let context = ContextId::ROOT;
    run(&mut app, Command::Open(Location::Item { context, item }));
    assert!(
        app.state().recording().is_none(),
        "nothing is fetched unasked"
    );

    run(&mut app, Command::Recording(Playing::Play));
    let sound = app.state().recording().unwrap().clone();
    println!("{:?}", sound.now());
    let length = sound.now().length.unwrap();
    let until = |is_so: &dyn Fn(Now) -> bool| {
        let begin = Instant::now();
        while !is_so(sound.now()) {
            assert!(begin.elapsed() < SOON, "{:?}", sound.now());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    until(&|now| now.place > Duration::from_millis(200));
    assert_eq!(quiet.running(), 1);
    app.run(Command::Recording(Playing::Seek(length - SOON / 20)))
        .unwrap();
    until(&|now| now.place > length - SOON / 25);
    app.run(Command::Recording(Playing::Pause)).unwrap();
    until(&|_| quiet.running() == 0);
    app.run(Command::Recording(Playing::Play)).unwrap();
    until(&|now| now.state == Playable::Ended);
    let told = finish(&mut app);
    println!("{told:?}");
    app.run(Command::Recording(Playing::Play)).unwrap();
    until(&|_| quiet.running() == 1);
    drop(sound);
    run(&mut app, Command::Open(contexts));
    let begin = Instant::now();
    while quiet.running() > 0 {
        assert!(begin.elapsed() < SOON, "it goes on");
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("silent {:?} after it was left", begin.elapsed());
}

/// A video of this repository's, sent up, fetched whole and played by the helper as a person watches it, over a speaker that
/// takes no device: its pictures come, a place is gone to, and the helper's program ends as a person goes elsewhere.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_video_is_watched_and_its_program_ends_as_they_leave() {
    use mikoshi_domain::content::recording::video;
    let top = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let helper = Path::new(env!("CARGO_TARGET_TMPDIR")).join("../debug/native-video-helper");
    assert!(helper.is_file(), "it is built by: mise run build --video");
    let made = format!("mikoshi-state-video-{}", std::process::id());
    let into = new_context(&made);
    println!("context {into}");
    let _cleanup = Cleanup(into);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-video");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("a film of the test.mp4");
    let film = format!("{top}/native/native-video-helper/tests/files/steps.mp4");
    fs::copy(film, &path).unwrap();
    let mut sends = app_in(&folder, client(Access::ReadWrite));
    run(&mut sends, Command::Open(Location::Context(into)));
    send(&mut sends, [path]);
    sends.wait_until(SOON, |state| state.uploads()[0].is_over());
    let item = sends.state().uploads()[0].item().unwrap();
    println!("item {item}");
    let _cleanup_item = ItemCleanup(item);

    let recordings = Recordings::new(Quiet::still).watched_by(video::Helper::at(helper));
    let options = Options {
        recordings: Some(recordings),
        ..Options::default()
    };
    let mut app = app_as(client(Access::ReadOnly), options);
    let context = into;
    run(&mut app, Command::Open(Location::Item { context, item }));
    assert!(
        app.state().recording().is_none(),
        "nothing is fetched unasked"
    );
    // Each program that this one has started and that still runs.
    let programs = || {
        let tasks = fs::read_dir("/proc/self/task").unwrap();
        let of = |it: fs::DirEntry| fs::read_to_string(it.path().join("children"));
        let all = tasks.flatten().filter_map(|it| of(it).ok());
        all.map(|it| it.split_whitespace().count()).sum::<usize>()
    };
    let before = programs();
    run(&mut app, Command::Recording(Playing::Play));
    let film = app.state().recording().unwrap().clone();
    assert_eq!(programs(), before + 1, "{:?}", film.now());
    let until = |what: &str, is_so: &dyn Fn(Now) -> bool| {
        let begin = Instant::now();
        while !is_so(film.now()) {
            assert!(begin.elapsed() < SOON, "{what}: {:?}", film.now());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let picture = |now: &Now| now.film.as_ref().and_then(|it| it.frame.clone());
    until("a picture", &|now| picture(&now).is_some());
    let length = film.now().length.unwrap();
    app.run(Command::Recording(Playing::Pause)).unwrap();
    app.run(Command::Recording(Playing::Seek(length / 2)))
        .unwrap();
    let near = Duration::from_millis(500);
    until("the picture of that place", &|now| {
        picture(&now).is_some_and(|it| it.at.abs_diff(length / 2) < near)
    });
    drop(film);
    run(&mut app, Command::Open(Location::HOME));
    let begin = Instant::now();
    while programs() > before {
        assert!(begin.elapsed() < SOON, "it goes on");
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("ended {:?} after it was left", begin.elapsed());
}

/// Finding a chat, by commands alone, against this experiment's own Mikoshi. It makes its own contexts and chats, and removes
/// them by their ids. It asks no agent.
#[allow(clippy::unwrap_used, reason = "a test fails where one does")]
mod finding {
    use crate::support::live::{Cleanup, app, client, new_context, run};
    use mikoshi_domain::chat::{SessionName, Sessions};
    use mikoshi_domain::contexts::{Contexts, Name, NewContext};
    use mikoshi_domain::id::{ContextId, SessionId};
    use mikoshi_fixture::server::{SOON, runtime};
    use mikoshi_state::app::App;
    use mikoshi_state::command::{Command, Field, Task};
    use mikoshi_state::location::Location;
    use mikoshi_state::tree::TreeId;
    use native_core::request::Access;
    use native_fixture::server::once;

    fn listed(app: &App) -> Vec<SessionId> {
        let entries = app.state().conversations().unwrap().entries().iter();
        entries.flatten().map(|it| it.session.id).collect()
    }

    fn find(app: &mut App, text: &str) -> (Vec<SessionId>, Vec<String>) {
        let told = run(app, Command::Write(Field::Chats, text.to_owned()));
        assert_eq!(app.state().chats_trouble(), None);
        (listed(app), told)
    }

    #[test]
    #[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
    fn a_chat_is_found_by_its_name_and_its_contexts() {
        let mut first = app(Access::ReadOnly);
        run(&mut first, Command::Open(Location::Chats));
        run(&mut first, Command::Write(Field::Chats, "a".to_owned()));
        if let Some(why) = first.state().chats_trouble() {
            println!("LEFT OUT, as long as the service that runs is older: {why}");
            return;
        }
        let sessions = Sessions::new(client(Access::ReadWrite));
        let outer = new_context("Finding a chat");
        let _outer = Cleanup(outer);
        let new = NewContext {
            parent: outer,
            name: Name::new("Ärzte im Nordhafen").unwrap(),
            filter: None,
        };
        let contexts = Contexts::new(client(Access::ReadWrite));
        let inner = runtime().block_on(contexts.create(&new, &once())).unwrap();
        let inner = inner.id();
        let chat = |on: ContextId, name: &str| {
            runtime().block_on(async {
                let made = sessions.create(on, &once()).await.unwrap().id;
                let name = SessionName::new(name).unwrap();
                sessions.rename(on, made, &name, &once()).await.unwrap();
                made
            })
        };
        let ghosts = chat(outer, "Quarterly GHOSTS, 100% of them_all");
        let radio = chat(inner, "Radio");
        let many: Vec<_> = (0..25)
            .map(|it| chat(inner, &format!("Paged {it}")))
            .collect();

        let mut app = app(Access::ReadWrite);
        run(&mut app, Command::Open(Location::Chats));
        let (found, told) = find(&mut app, "ghosts  QUARTER");
        assert_eq!(found, [ghosts]);
        assert_eq!(told, ["One chat was found."]);
        // What a pattern of the database would take for anything is only itself.
        assert_eq!(find(&mut app, "100% them_all").0, [ghosts]);
        assert_eq!(find(&mut app, "10_%").0, []);
        // By the name of the context that it is in.
        assert_eq!(find(&mut app, "Ärzte radio").0, [radio]);
        // This one isn't the program's own: it depends on the database.
        println!(
            "other case beyond ASCII: {:?}",
            find(&mut app, "ÄRZTE radio")
        );

        let (first, told) = find(&mut app, "paged");
        println!("{} of the first page, {told:?}", first.len());
        assert!(first.len() < many.len());
        run(&mut app, Command::ReadMoreConversations);
        let mut all = listed(&app);
        all.sort_unstable();
        let mut many = many;
        many.sort_unstable();
        assert_eq!(all, many);

        find(&mut app, "");
        run(&mut app, Command::Begin(Task::LookWithin));
        run(&mut app, Command::LookWithin(Some(outer)));
        assert_eq!(find(&mut app, "radio").0, [radio], "beneath it too");
        run(&mut app, Command::Begin(Task::LookWithin));
        run(&mut app, Command::Expand(TreeId::Target, outer));
        run(&mut app, Command::LookWithin(Some(inner)));
        let (found, told) = find(&mut app, "ghosts");
        assert_eq!(
            (found.len(), told),
            (0, vec!["No chat was found.".to_owned()])
        );
        assert!(app.state().finds_no_chat());

        // Another deletes the context that was chosen.
        drop(Cleanup(inner));
        app.wait_until(SOON, |state| state.chats_within().is_none());
        println!("{:?}", app.state().chats_trouble());
        assert!(
            app.state()
                .chats_trouble()
                .is_some_and(|it| it.contains("Ärzte im Nordhafen is gone"))
        );
        app.wait_until(SOON, |state| {
            let shown = state.conversations().unwrap().entries();
            shown.iter().flatten().any(|it| it.session.id == ghosts)
        });
        assert_eq!(listed(&app), [ghosts]);
    }
}
