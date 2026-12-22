//! The runner against a service on loopback: what it sends, how often, and what it cancels.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::support::Frame;
use crate::support::chat::{chat_path, here, posts, quiet, say};
use crate::support::service::{create, id, lines, name, opened, pdf, service, shared};
use crate::support::states::run;
use crate::support::{World, finished};
use mikoshi_domain::contexts::Move;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_fixture::answers::{SHARE, TOUR, problem};
use mikoshi_fixture::chat::{SESSION, numbered};
use mikoshi_fixture::contexts::Context;
use mikoshi_fixture::server::{SOON, Service, respond, runtime, wait_for_close};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::{App, hear};
use mikoshi_state::command::{Change, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::{Focus, InDialog, InPane};
use mikoshi_state::kit::bell::Bell;
use mikoshi_state::kit::controls::{Key, Press};
use mikoshi_state::kit::streams::{Sink, Streams};
use mikoshi_state::location::Location;
use mikoshi_state::request::Heard;
use mikoshi_state::service::Options;
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::View;

#[test]
fn an_app_reads_what_its_place_needs() {
    let service = service(|_| None);
    let mut app = opened(&service, &format!("/contexts/{SHARE}"));
    let View::Context(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let covered = view.covered().shown().unwrap();
    assert_eq!(
        covered.below,
        vec![Some(vec![name("share"), name("tour")]); 2]
    );
    assert_eq!(app.state().search_prompt(), "Search share");
    assert_eq!(app.run(Command::Reload), Ok(()));
    finished(&mut app, SOON);
    let sent = service.arrived();
    let placed = sent
        .iter()
        .filter(|it| it.line.contains(&format!("{TOUR}/path")));
    assert_eq!(placed.count(), 1, "one path for two items in one place");

    let search = format!("/contexts/{SHARE}/search?q=ghost");
    assert_eq!(app.run(Command::Open(Location::read(&search))), Ok(()));
    finished(&mut app, SOON);
    let View::Search(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let found = &view.asked().unwrap().found.shown().unwrap().matches.found[0];
    assert_eq!((found.item, found.name.as_deref()), (pdf(), Some("a.pdf")));
}

/// Under load, answers pile up between two frames. Taking in the first used to start the others again, whose work
/// had ended but whose answers weren't taken in yet. Work on disk isn't stopped by cancelling, so an upload's note
/// was written again after it was removed, and left for the next client to go on with.
///
/// Each piece of work wakes the app once when it ends, cancelled or not, and here nothing else does, so the wakes
/// count the work that was started. Work started again is cancelled at once, and its wake comes when the runtime
/// drops it, so the count is taken a whole round of reads after the first pile-up.
#[test]
fn answers_that_end_together_start_no_work_again() {
    let service = service(|_| None);
    let (ended, rung) = (Arc::new(AtomicUsize::new(0)), Bell::default());
    let (counts, rings) = (Arc::clone(&ended), rung.clone());
    let start = Start {
        location: Location::read(&format!("/contexts/{SHARE}")),
        is_live: false,
        ..Start::default()
    };
    let mut app = App::new(
        Disk::none(service.client()),
        Arc::new(runtime()),
        start,
        Options::default(),
        move || {
            counts.fetch_add(1, Ordering::SeqCst);
            rings.ring();
        },
    );
    let deadline = Instant::now() + SOON;
    let has_ended = |count: usize| ended.load(Ordering::SeqCst) >= count;
    let mut started = Vec::new();
    // Lets all that runs end before any of it is taken in, and then takes in everything that follows.
    let mut pile_up = |app: &mut App| {
        let waits = app.state().waits_for();
        assert!(waits.len() >= 2, "{waits:?}");
        started.extend(waits);
        while !has_ended(started.len()) && rung.wait(deadline) {}
        assert!(has_ended(started.len()), "{started:?}");
        loop {
            app.settle();
            let waits = app.state().waits_for();
            if waits.is_empty() {
                return started.len();
            }
            for wait in waits {
                if !started.contains(&wait) {
                    started.push(wait);
                }
            }
            assert!(rung.wait(deadline), "{:?}", app.state().waits_for());
        }
    };
    pile_up(&mut app);
    assert_eq!(app.run(Command::Reload), Ok(()));
    let started = pile_up(&mut app);
    while !has_ended(started) && rung.wait(deadline) {}
    assert_eq!(ended.load(Ordering::SeqCst), started);
}

#[test]
fn a_read_that_a_newer_one_replaces_is_cancelled() {
    let (hung_up, hangs_up) = channel();
    let hung_up: Mutex<Sender<()>> = Mutex::new(hung_up);
    let service = Store::usual().serve(move |request, stream| {
        let is_slow = request.line.contains("q=slow");
        if is_slow {
            wait_for_close(stream);
            _ = hung_up.lock().unwrap().send(());
        }
        is_slow
    });
    let mut app = opened(&service, &format!("/contexts/{SHARE}"));
    let search = |query: &str| {
        let path = format!("/contexts/{SHARE}/search?q={query}");
        Command::Open(Location::read(&path))
    };
    assert_eq!(app.run(search("slow")), Ok(()));
    assert!(service.line().contains("q=slow"));
    assert!(hangs_up.try_recv().is_err());
    assert_eq!(app.run(search("fast")), Ok(()));
    assert_eq!(hangs_up.recv_timeout(SOON), Ok(()));
    finished(&mut app, SOON);
    let View::Search(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let asked = view.asked().unwrap();
    assert_eq!(asked.query.as_str(), "fast");
    assert!(asked.found.shown().is_some());
}

#[test]
fn a_change_is_sent_again_only_where_its_operation_says_that_is_safe() {
    let to = Move {
        parent: ContextId::ROOT,
        name: None,
    };
    let tour = id(TOUR);
    let delete = Change::DeleteContext {
        context: tour,
        descendants: 0,
    };
    let session = SESSION.parse().unwrap();
    let save = Change::SaveAnswer {
        context: tour,
        session,
        seq: 1,
        name: None,
    };
    let rule = NewRule {
        tool: "search".to_owned(),
        only: None,
        effect: Effect::Deny,
    };
    let removed = numbered(1).parse().unwrap();
    for (change, sends) in [
        (create("a"), 1),
        (Change::RetryIngest(pdf()), 1),
        (Change::RenameContext(tour, name("b")), 3),
        (Change::MoveContext(tour, to), 3),
        (delete, 3),
        (Change::DeleteItem(pdf()), 3),
        (Change::SaveSession(tour, session, true), 3),
        (save, 1),
        (Change::AddRule(tour, rule), 1),
        (Change::RemoveRule(tour, removed), 3),
    ] {
        let service = service(|request| (!request.line.starts_with("GET")).then_some(None));
        let mut app = opened(&service, "/");
        assert_eq!(app.run(Command::Change(change.clone())), Ok(()));
        let reports = finished(&mut app, SOON).told;
        assert_eq!(lines(&service).len(), sends, "{change:?}");
        assert!(
            reports[0].to_string().starts_with("No answer came"),
            "{}",
            reports[0]
        );
        let notice = app.state().notices().get(&NoticeKey::Failed(change));
        assert!(notice.is_some());
    }
}

#[test]
fn a_refused_change_is_sent_once() {
    let service = service(|request| {
        let is_write = !request.line.starts_with("GET");
        is_write.then(|| Some(problem(503, "busy", "")))
    });
    let mut app = opened(&service, "/");
    let rename = Change::RenameContext(id(TOUR), name("b"));
    assert_eq!(app.run(Command::Change(rename)), Ok(()));
    assert_eq!(finished(&mut app, SOON).told[0], "busy");
    assert_eq!(lines(&service).len(), 1);
}

#[test]
fn a_delete_that_is_gone_was_done_only_when_an_earlier_send_got_no_answer() {
    for (lost, expected) in [
        (0, "gone"),
        (1, "Deleted the context."),
        (2, "Deleted the context."),
    ] {
        let sent = AtomicUsize::new(0);
        let service = service(move |request| {
            if !request.line.starts_with("DELETE") {
                return None;
            }
            let is_lost = sent.fetch_add(1, Ordering::SeqCst) < lost;
            Some((!is_lost).then(|| problem(404, "gone", "")))
        });
        let mut app = opened(&service, "/");
        let delete = Change::DeleteContext {
            context: id(TOUR),
            descendants: 0,
        };
        assert_eq!(app.run(Command::Change(delete)), Ok(()));
        assert_eq!(finished(&mut app, SOON).told[0], expected);
        assert_eq!(lines(&service).len(), lost + 1);
    }
}

#[test]
fn a_read_that_got_no_answer_is_read_again() {
    let lost = AtomicUsize::new(0);
    let service = service(move |request| {
        let is_lost = request.line.ends_with("/items") && lost.fetch_add(1, Ordering::SeqCst) < 2;
        is_lost.then_some(None)
    });
    let app = opened(&service, "/");
    let View::Context(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    assert!(view.covered().shown().is_some());
}

/// Deletes share from its dialog, with `act` for the two times it has to be confirmed.
fn delete_share(mut act: impl FnMut(&mut App, Focus)) -> Vec<String> {
    let service = service(|request| {
        let is_first = request.line.starts_with("DELETE") && request.line.ends_with("confirm=0");
        is_first.then(|| Some(problem(409, "no match", r#","descendants":1"#)))
    });
    let mut app = opened(&service, &format!("/contexts/{SHARE}"));
    act(&mut app, Focus::Pane(InPane::Begin(Task::DeleteContext)));
    assert!(app.state().dialog().is_some());
    act(&mut app, Focus::Dialog(InDialog::Confirm));
    finished(&mut app, SOON);
    let confirm = app.state().control(&Focus::Dialog(InDialog::Confirm));
    let label = confirm.map(|control| control.label);
    assert_eq!(label.as_deref(), Some("Delete it and its 1 descendant"));
    act(&mut app, Focus::Dialog(InDialog::Confirm));
    finished(&mut app, SOON);
    assert_eq!(app.state().location(), Location::HOME);
    lines(&service)
}

#[test]
fn a_key_and_a_click_send_the_same_requests() {
    let clicked = delete_share(|app, focus| {
        assert_eq!(app.click(&focus), Some(Ok(())));
    });
    let pressed = delete_share(|app, focus| {
        assert_eq!(app.press(&focus, &Press::from(Key::Enter)), Some(Ok(())));
    });
    let delete = |count| format!("DELETE /api/contexts/{SHARE}?confirm={count}");
    assert_eq!(clicked, [delete(0), delete(1)]);
    assert_eq!(pressed, clicked);
}

#[test]
fn a_held_or_second_enter_creates_once() {
    let store = Store::usual();
    // The one that is made has the id of the one that was there.
    store.contexts.remove(TOUR);
    let contexts = store.contexts.clone();
    let service = store.serve(move |request, stream| {
        let is_create = request.line == "POST /api/contexts";
        if is_create {
            let made = Context::new(TOUR, SHARE, "tour");
            contexts.put(made.clone());
            respond(stream, 201, &made.json());
        }
        is_create
    });
    let mut app = opened(&service, &format!("/contexts/{SHARE}"));
    assert_eq!(app.run(Command::Begin(Task::CreateContext)), Ok(()));
    assert_eq!(
        app.state().first_control(),
        Some(Focus::Dialog(InDialog::Name))
    );
    assert_eq!(app.run(Command::Write(Field::Name, "tour".into())), Ok(()));
    let enter = Press::from(Key::Enter);
    let held = Press {
        repeated: true,
        ..enter
    };
    let name = Focus::Dialog(InDialog::Name);
    assert_eq!(app.press(&name, &enter), Some(Ok(())));
    assert_eq!(app.press(&name, &held), None);
    assert_eq!(app.press(&name, &enter), Some(Err(Refusal::Busy)));
    assert_eq!(finished(&mut app, SOON).told[0], "Created tour.");
    assert_eq!(lines(&service), ["POST /api/contexts"]);
    assert_eq!(app.state().location(), Location::Context(id(TOUR)));
}

#[test]
fn an_undo_sends_what_the_context_was_just_before() {
    let service = shared(false, false);
    let mut app = opened(&service, "/");
    let rename = Change::RenameContext(id(TOUR), name("b"));
    assert_eq!(app.run(Command::Change(rename)), Ok(()));
    assert_eq!(finished(&mut app, SOON).told[0], "Renamed tour to b.");
    assert_eq!(app.run(Command::Undo), Ok(()));
    finished(&mut app, SOON);
    let sent = service.arrived().into_iter();
    let sent = sent.filter(|request| request.line.starts_with("PUT"));
    let bodies: Vec<String> = sent.map(|request| request.body).collect();
    assert_eq!(bodies, [r#"{"name":"b"}"#, r#"{"name":"tour"}"#]);
    assert_eq!(app.run(Command::Undo), Err(Refusal::NothingToUndo));
}

#[test]
fn an_answer_wakes_the_ui_from_another_thread() {
    let service = service(|_| None);
    let (woken, wakes) = channel();
    let wake = move || _ = woken.send(std::thread::current().id());
    let runtime = Arc::new(runtime());
    let start = Start::default();
    let mut app = App::new(
        Disk::none(service.client()),
        runtime,
        start,
        Options::default(),
        wake,
    );
    while !app.state().waits_for().is_empty() {
        let thread = wakes.recv_timeout(SOON).unwrap();
        assert_ne!(thread, std::thread::current().id());
        app.settle();
        assert_eq!(app.told(), [""; 0]);
    }
    assert!(app.state().path().shown().is_some());
}

#[test]
fn a_dropped_app_hangs_up() {
    let (hung_up, hangs_up) = channel();
    let hung_up: Mutex<Sender<()>> = Mutex::new(hung_up);
    let service = Service::handled(move |_, stream| {
        wait_for_close(stream);
        _ = hung_up.lock().unwrap().send(());
    });
    let runtime = Arc::new(runtime());
    let start = Start::default();
    let app = App::new(
        Disk::none(service.client()),
        runtime,
        start,
        Options::default(),
        || {},
    );
    service.line();
    drop(app);
    assert_eq!(hangs_up.recv_timeout(SOON), Ok(()));
}

const LEFT: &str = "Someone else has changed theirs since, so it was left as it is.";

#[test]
fn an_undo_leaves_what_someone_else_has_changed_since() {
    let service = shared(true, false);
    let mut app = opened(&service, "/");
    let rename = Change::RenameContext(id(TOUR), name("mine"));
    assert_eq!(app.run(Command::Change(rename)), Ok(()));
    finished(&mut app, SOON);
    assert_eq!(lines(&service).len(), 1);
    assert_eq!(app.run(Command::Undo), Ok(()));
    assert_eq!(finished(&mut app, SOON).told[0], LEFT);
    assert_eq!(lines(&service), [""; 0]);
    assert_eq!(app.run(Command::Undo), Err(Refusal::NothingToUndo));
}

#[test]
fn a_rename_is_not_sent_again_over_what_someone_else_has_changed_since() {
    let service = shared(true, true);
    let mut app = opened(&service, "/");
    let rename = Change::RenameContext(id(TOUR), name("mine"));
    assert_eq!(app.run(Command::Change(rename)), Ok(()));
    assert_eq!(finished(&mut app, SOON).told[0], LEFT);
    assert_eq!(lines(&service).len(), 1);
}

async fn dies(mut sink: Sink<Heard>, first: Option<Heard>) -> Sink<Heard> {
    if let Some(first) = first {
        sink.send(first).await;
    }
    panic!("the work breaks");
}

#[test]
fn a_message_whose_stream_ends_leaves_nothing_held_once_it_is_heard() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let write = Command::Write(Field::Message, "go".into());
    run(&mut state, [write, say(here(quiet()), "go")]);
    let bell = Bell::default();
    let rung = bell.clone();
    let some = NonZeroUsize::MIN.saturating_add(9);
    let mut streams = Streams::new(Arc::new(runtime()), some, move || rung.ring());
    streams.keep(posts(&state), |_, sink| async move { sink });
    assert_ne!(format!("{streams:?}"), "[]", "the message is sent");
    while !posts(&state).is_empty() {
        assert!(bell.wait(Instant::now() + SOON), "the end never comes");
        assert!(hear(&mut state, &mut streams, some));
    }
    streams.keep(posts(&state), |_, sink| async move { sink });
    assert_eq!(format!("{streams:?}"), "[]", "an end heard is acknowledged");
}

#[test]
fn a_message_whose_work_panics_is_never_sent_again() {
    for first in [None, Some(Heard::Started)] {
        let world = World::new();
        let mut state = world.open(&chat_path(quiet()));
        let write = Command::Write(Field::Message, "go".into());
        run(&mut state, [write, say(here(quiet()), "go")]);
        let bell = Bell::default();
        let rung = bell.clone();
        let some = NonZeroUsize::MIN.saturating_add(9);
        let mut streams = Streams::new(Arc::new(runtime()), some, move || rung.ring());
        let starts = AtomicUsize::new(0);
        let mut settle = |state: &mut State| {
            let is_all = hear(state, &mut streams, some);
            streams.keep(posts(state), |_, sink| {
                starts.fetch_add(1, Ordering::SeqCst);
                dies(sink, first.clone())
            });
            assert!(is_all);
        };
        settle(&mut state);
        while !posts(&state).is_empty() && starts.load(Ordering::SeqCst) < 5 {
            assert!(bell.wait(Instant::now() + SOON));
            settle(&mut state);
        }
        assert_eq!(starts.load(Ordering::SeqCst), 1, "{first:?}");
        assert_eq!(posts(&state), []);
        let draft = if first.is_some() { "" } else { "go" };
        assert_eq!(state.draft(), draft);
    }
}
