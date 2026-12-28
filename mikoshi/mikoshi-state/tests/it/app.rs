//! The runner against a service on loopback: what it sends, how often, and what it cancels.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::support::Frame;
use crate::support::chat::{chat_path, here, posts, quiet, say};
use crate::support::service::{create, id, lines, name, opened, pdf, service, shared};
use crate::support::states::run;
use crate::support::{World, finished};
use mikoshi_domain::contexts::Move;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::{SHARE, TOUR, problem};
use mikoshi_fixture::chat::{SESSION, numbered};
use mikoshi_fixture::contexts::Context;
use mikoshi_fixture::server::{
    Received, SOON, Service, open_events, respond, runtime, wait_for_close,
};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::{App, hear};
use mikoshi_state::command::{Change, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::{Focus, InDialog, InPane, InView};
use mikoshi_state::kit::bell::Bell;
use mikoshi_state::kit::controls::{Key, Press};
use mikoshi_state::kit::streams::{Sink, Streams};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Request, Wait};
use mikoshi_state::service::Options;
use mikoshi_state::state::{Live, Start, State};
use mikoshi_state::view::View;
use native_core::events::Reconnect;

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

/// What a test holds back at the service until it lets go: writes, or reads.
#[derive(Default)]
struct Gate {
    shut: Mutex<[bool; 2]>,
    opens: Condvar,
}

const WRITES: usize = 0;
const READS: usize = 1;

impl Gate {
    fn shut(&self) {
        *self.shut.lock().unwrap() = [true; 2];
    }

    fn open(&self, which: usize) {
        self.shut.lock().unwrap()[which] = false;
        self.opens.notify_all();
    }

    fn pass(&self, request: &Received) {
        let which = if request.line.starts_with("GET") {
            READS
        } else {
            WRITES
        };
        let shut = self.shut.lock().unwrap();
        let is_shut = |shut: &mut [bool; 2]| shut[which];
        let waited = self.opens.wait_timeout_while(shut, SOON, is_shut);
        drop(waited.unwrap());
    }
}

/// An app whose work is counted. Each piece wakes it once when it ends, however that is, and no stream is open that could.
struct Counted {
    app: App,
    wakes: Receiver<()>,
    woken: usize,
    /// What the state asked for, and what of it still waits.
    asked: usize,
    waits: Vec<Wait>,
}

impl Counted {
    fn new(service: &Service) -> Self {
        let (woke, wakes) = channel();
        let start = Start {
            location: Location::read(&format!("/contexts/{SHARE}")),
            is_live: false,
            ..Start::in_zone(Zone::UTC)
        };
        let app = App::new(
            Disk::none(service.client()),
            Arc::new(runtime()),
            start,
            Options::default(),
            move || _ = woke.send(()),
        );
        let waits = app.state().waits_for();
        Self {
            app,
            wakes,
            woken: 0,
            asked: waits.len(),
            waits,
        }
    }

    /// Does something to the app, and counts what the state asks for since.
    fn act<T>(&mut self, act: impl FnOnce(&mut App) -> T) -> T {
        let done = act(&mut self.app);
        let waits = self.app.state().waits_for();
        self.asked += waits.iter().filter(|it| !self.waits.contains(it)).count();
        self.waits = waits;
        done
    }

    /// Waits until all has ended but what is held back.
    fn all_ended_but(&mut self, held: usize) {
        while self.woken < self.asked - held {
            self.wakes.recv_timeout(SOON).unwrap();
            self.woken += 1;
        }
    }

    fn at_rest(&mut self) {
        while !self.waits.is_empty() {
            self.all_ended_but(0);
            self.act(App::settle);
        }
    }

    /// How many pieces of work there were, and how many the state asked for. The last piece lets go of the wake.
    fn done(mut self) -> (usize, usize) {
        drop(self.app);
        loop {
            match self.wakes.recv_timeout(SOON) {
                Ok(()) => self.woken += 1,
                Err(RecvTimeoutError::Disconnected) => return (self.woken, self.asked),
                Err(RecvTimeoutError::Timeout) => panic!("some work never ends"),
            }
        }
    }
}

/// What can meet while a create and the reads are out.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    /// The service answers the create.
    Written,
    /// It answers the reads.
    Read,
    /// The person goes on, by one of [`next_acts`].
    Next,
}

const MEETINGS: [[Meets; 3]; 6] = {
    use Meets::{Next, Read, Written};
    [
        [Written, Read, Next],
        [Written, Next, Read],
        [Read, Written, Next],
        [Read, Next, Written],
        [Next, Written, Read],
        [Next, Read, Written],
    ]
};

fn next_acts() -> [Command; 3] {
    [
        Command::Reload,
        Command::Open(Location::Context(id(TOUR))),
        Command::Change(create("another")),
    ]
}

/// Several answers can come between two frames. Taking in the first once started the others again, whose work had ended but
/// whose answers weren't taken in yet: a create went out twice, and an upload's note was written again after it was removed.
///
/// Every order is gone through, with a frame and without one after each step, and each step is over before the next one.
#[test]
fn no_work_is_done_twice_in_any_order_of_its_answer_a_read_s_and_the_next_act() {
    let frames = [[false, false], [false, true], [true, false], [true, true]];
    for (order, next, frames) in MEETINGS.into_iter().flat_map(|order| {
        next_acts()
            .into_iter()
            .flat_map(move |next| frames.map(|it| (order, next.clone(), it)))
    }) {
        let gate = Arc::new(Gate::default());
        let at_service = Arc::clone(&gate);
        let service = Store::usual().serve(move |request, _| {
            at_service.pass(request);
            false
        });
        let mut app = Counted::new(&service);
        app.at_rest();
        gate.shut();
        service.arrived();
        let mut creates = 1;
        let mut held = [true; 2];
        let mut is_taken = false;
        app.act(|app| app.run(Command::Change(create("one"))))
            .unwrap();
        app.act(|app| app.run(Command::Reload)).unwrap();
        assert!(app.waits.len() > 2, "{:?}", app.waits);
        for (step, frame) in order.iter().zip(frames.into_iter().chain([true])) {
            match step {
                Meets::Written => held[WRITES] = false,
                Meets::Read => held[READS] = false,
                Meets::Next => {
                    let ran = app.act(|app| app.run(next.clone()));
                    if matches!(next, Command::Change(_)) {
                        // One change is sent at a time.
                        assert_eq!(ran.is_ok(), is_taken, "{order:?} with {frames:?}");
                        creates += usize::from(is_taken);
                    }
                }
            }
            for which in [WRITES, READS].into_iter().filter(|it| !held[*it]) {
                gate.open(which);
            }
            let is_held =
                |wait: &&Wait| held[usize::from(!matches!(wait.request, Request::Change(..)))];
            let still = app.waits.iter().filter(is_held).count();
            app.all_ended_but(still);
            if frame {
                app.act(App::settle);
                is_taken |= !held[WRITES];
            }
        }
        app.at_rest();
        let what = format!("{order:?} with {next:?} and {frames:?}");
        assert_eq!(
            lines(&service),
            vec!["POST /api/contexts"; creates],
            "{what}"
        );
        let (done, asked) = app.done();
        assert_eq!(done, asked, "{what}");
    }
}

#[test]
fn a_read_that_a_newer_one_replaces_or_that_is_left_is_cancelled() {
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
    // So is one that the person leaves for another place.
    assert_eq!(app.run(search("slow")), Ok(()));
    while !service.line().contains("q=slow") {}
    assert_eq!(app.run(Command::Back), Ok(()));
    assert_eq!(hangs_up.recv_timeout(SOON), Ok(()));
}

#[test]
fn a_change_that_got_no_answer_is_not_sent_again_and_is_not_known_to_be_done() {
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
    for change in [
        create("a"),
        Change::RetryIngest(pdf()),
        Change::RenameContext(tour, name("b")),
        Change::MoveContext(tour, to),
        delete,
        Change::DeleteItem(pdf()),
        Change::SaveSession(tour, session, true),
        save,
        Change::AddRule(tour, rule),
        Change::RemoveRule(tour, removed),
    ] {
        let service = service(|request| (!request.line.starts_with("GET")).then_some(None));
        let mut app = opened(&service, "/");
        assert_eq!(app.run(Command::Change(change.clone())), Ok(()));
        let reports = finished(&mut app, SOON).told;
        assert_eq!(lines(&service).len(), 1, "{change:?}");
        let which = matches!(change, Change::SaveAnswer { .. }).then_some("Saving answer 1: ");
        let said = reports[0].strip_prefix(which.unwrap_or_default());
        assert!(
            said.is_some_and(|it| it.starts_with("No answer came")),
            "{reports:?}"
        );
        // The rules and the session are read then, which the stand-in doesn't have: it says as much, so that nothing is in
        // doubt.
        let is_known = matches!(
            change,
            Change::AddRule(..) | Change::RemoveRule(..) | Change::SaveSession(..)
        );
        let notice = app.state().notices().get(&NoticeKey::Failed(change));
        assert_eq!(notice.is_none(), is_known, "{reports:?}: {notice:?}");
    }
}

/// Whether each request is answered, and a client that rests for longer than any test runs before it tries a read or its
/// listening again.
fn cut_off() -> (Arc<AtomicBool>, Service, App) {
    let is_up = Arc::new(AtomicBool::new(false));
    let answers = Arc::clone(&is_up);
    let service = Store::usual().serve(move |request, stream| {
        let is_up = answers.load(Ordering::SeqCst);
        if is_up && request.line.contains("/events") {
            open_events(stream);
            wait_for_close(stream);
            return true;
        }
        !is_up
    });
    let start = Start {
        location: Location::read(&format!("/contexts/{SHARE}")),
        ..Start::in_zone(Zone::UTC)
    };
    let long = Duration::from_secs(3600);
    let options = Options {
        pauses: vec![long],
        reconnect: Reconnect {
            delay: long,
            longest_delay: long,
            ..Reconnect::default()
        },
        ..Options::default()
    };
    let disk = Disk::none(service.client());
    let app = App::new(disk, Arc::new(runtime()), start, options, || {});
    (is_up, service, app)
}

/// The lines of the first requests, after which each read rests. It waits on a clock for those after the first, so on a slow
/// machine it can miss one, and the test then asks for less.
fn all_sent(service: &Service) -> Vec<String> {
    let first = service.line();
    std::thread::sleep(Duration::from_millis(200));
    let others = service.arrived().into_iter().map(|it| it.line);
    std::iter::once(first).chain(others).collect()
}

/// A person who asks isn't made to wait for a clock, and what they ask for is asked once more by each read.
#[test]
fn a_person_who_tries_again_has_the_listening_and_every_read_that_rests_go_on() {
    let (is_up, service, mut app) = cut_off();
    let first = all_sent(&service);
    is_up.store(true, Ordering::SeqCst);
    assert_eq!(app.run(Command::Reload), Ok(()));
    let told = finished(&mut app, SOON).told;
    assert_eq!(told, [""; 0]);
    assert_eq!(app.state().path().error(), None);
    let deadline = Instant::now() + SOON;
    while app.state().live() != &Live::Connected {
        assert!(Instant::now() < deadline, "{:?}", app.state().live());
        app.settle();
    }
    let again = service.arrived();
    for line in first {
        assert!(again.iter().any(|it| it.line == line), "{line}");
    }
}

/// What the button says then is that it tries. Who presses it all the same may know that the network is back.
#[test]
fn a_press_while_it_tries_ends_the_pause_and_leaves_a_request_that_is_out_alone() {
    const UP: usize = 0;
    const BUSY: usize = 1;
    const CUT: usize = 2;
    const HELD: usize = 3;
    let mode = Arc::new(AtomicUsize::new(UP));
    let now = Arc::clone(&mode);
    let service = Store::usual().serve(move |request, stream| {
        if !request.line.contains("/items") {
            return false;
        }
        let since = Instant::now();
        while now.load(Ordering::SeqCst) == HELD && since.elapsed() < SOON {
            std::thread::sleep(Duration::from_millis(5));
        }
        match now.load(Ordering::SeqCst) {
            BUSY => {
                let (status, body) = problem(503, "busy", "");
                respond(stream, status, &body);
                true
            }
            it => it == CUT,
        }
    });
    let start = Start {
        location: Location::read(&format!("/contexts/{SHARE}")),
        is_live: false,
        ..Start::in_zone(Zone::UTC)
    };
    let options = Options {
        pauses: vec![Duration::from_secs(3600)],
        ..Options::default()
    };
    let disk = Disk::none(service.client());
    let mut app = App::new(disk, Arc::new(runtime()), start, options, || {});
    let again = Focus::View(InView::Reload);
    let label = |app: &App| app.state().control(&again).map(|it| it.label);
    let tries = Some("Trying again\u{2026}".to_owned());
    finished(&mut app, SOON);
    let is_list = |line: &String| line.contains("/items");
    for (meets, presses) in [(CUT, 1), (HELD, 3)] {
        mode.store(BUSY, Ordering::SeqCst);
        assert_eq!(app.run(Command::Reload), Ok(()));
        finished(&mut app, SOON);
        assert_eq!(label(&app).as_deref(), Some("Try again"), "{meets}");
        service.arrived();

        mode.store(meets, Ordering::SeqCst);
        assert_eq!(app.click(&again), Some(Ok(())));
        while !is_list(&service.line()) {}
        // It is cut off, and rests for an hour, or it is held.
        std::thread::sleep(Duration::from_millis(200));
        app.settle();
        assert_eq!(label(&app), tries, "{meets}");
        if meets == CUT {
            mode.store(UP, Ordering::SeqCst);
        }
        for _ in 0..presses {
            assert_eq!(app.click(&again), Some(Ok(())), "{meets}");
        }
        if meets == HELD {
            std::thread::sleep(Duration::from_millis(200));
            app.settle();
            assert_eq!(label(&app), tries);
            mode.store(UP, Ordering::SeqCst);
        }
        finished(&mut app, SOON);
        assert_eq!(label(&app), None, "{meets}: it came through");
        let more = service
            .arrived()
            .into_iter()
            .filter(|it| is_list(&it.line))
            .count();
        assert_eq!(
            more,
            usize::from(meets == CUT),
            "{meets}: how often it was sent again"
        );
    }
}

/// What wakes the reads is nothing to a change: whether to send that again is a person's to say.
#[test]
fn neither_the_return_nor_a_person_who_tries_again_sends_a_change_again() {
    let (is_up, service, mut app) = cut_off();
    all_sent(&service);
    assert_eq!(app.run(Command::Change(create("once"))), Ok(()));
    let is_change = |line: &String| !line.starts_with("GET");
    assert!(is_change(&service.line()));
    let deadline = Instant::now() + SOON;
    while app.state().sending().is_some() {
        assert!(Instant::now() < deadline, "its failure isn't told");
        app.settle();
    }
    is_up.store(true, Ordering::SeqCst);
    // It is answered, so the service is back, and what a person asks for comes on top.
    assert_eq!(app.run(Command::Reload), Ok(()));
    finished(&mut app, SOON);
    assert_eq!(app.run(Command::Reload), Ok(()));
    finished(&mut app, SOON);
    assert_eq!(lines(&service), [""; 0]);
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
    assert_eq!(finished(&mut app, SOON).told[0], "T: busy.");
    assert_eq!(lines(&service).len(), 1);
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
    let service = service(|_| None);
    let mut app = opened(&service, &format!("/contexts/{TOUR}"));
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
    let start = Start::in_zone(Zone::UTC);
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
    let start = Start::in_zone(Zone::UTC);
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

const LEFT: &str = "Someone else has changed mine since.";

#[test]
fn an_undo_leaves_what_someone_else_has_changed_since() {
    let service = shared();
    let mut app = opened(&service, &format!("/contexts/{TOUR}"));
    let rename = Change::RenameContext(id(TOUR), name("mine"));
    assert_eq!(app.run(Command::Change(rename)), Ok(()));
    // It is taken back before the client has read what they did, so that the read before the write finds it.
    let until = std::time::Instant::now() + SOON;
    while app.state().sending().is_some() {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(std::time::Duration::from_millis(1));
        app.settle();
    }
    assert_eq!(lines(&service).len(), 1);
    assert_eq!(app.run(Command::Undo), Ok(()));
    let told = finished(&mut app, SOON).told;
    assert_eq!(told, ["Renamed tour to mine.", LEFT]);
    assert_eq!(lines(&service), [""; 0]);
    assert_eq!(app.run(Command::Undo), Err(Refusal::NothingToUndo));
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
