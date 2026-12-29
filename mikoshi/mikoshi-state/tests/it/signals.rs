//! The signal-flow view: its read of the relay while it shows, the names it asks for, and the job a person chooses.

use crate::support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::signals::{Bar, LaneKind, Signal, Waterfall};
use mikoshi_domain::time::{Timestamp, Zone};
use mikoshi_domain::uploads::Reached;
use mikoshi_fixture::relay::{Passed, Run, at, busy, refuse, retried, send};
use mikoshi_fixture::server::{SOON, Service, open_events, runtime, wait_for_close};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source};
use mikoshi_state::service::Options;
use mikoshi_state::state::{Live, Start, State};
use native_core::events::Reconnect;

use crate::support::chat::hear;
use crate::support::files::{self, named, placed, sending, upload};
use crate::support::states::{at as at_context, of_item, run};
use crate::support::stream::{Desk, Line, Say, go};
use crate::support::{PLAIN, SHARE, World, gone, silence};

const SIGNALS: &str = "/signals";

fn the_read(state: &State) -> Option<Listen> {
    let mut listens = state.listens().into_iter();
    listens.find(|it| it.source == Source::Signals)
}

fn moment(ms: i64) -> Timestamp {
    at(ms).parse().unwrap()
}

fn told(told: Told<Signal>) -> Heard {
    Heard::Signal(told, moment(0))
}

fn connected(missed: bool) -> Heard {
    told(Told::Connected { missed })
}

/// Hears what the view's own read gives.
fn hears(state: &mut State, heard: impl IntoIterator<Item = Heard>) {
    let read = the_read(state).unwrap();
    hear(state, &read, heard);
}

fn passes(state: &mut State, events: &[Passed]) {
    let each = events.iter().map(|it| {
        let event = Told::Event(Signal::read(&it.json));
        Heard::Signal(event, it.at.parse().unwrap())
    });
    hears(state, each.collect::<Vec<_>>());
}

fn standing(state: &State) -> String {
    state.signals().unwrap().standing()
}

fn counted(state: &State) -> String {
    state.signals().unwrap().counted()
}

/// What the choice of a job has, each with whether it can be chosen, and which is chosen.
fn options(state: &State) -> (Vec<(String, bool)>, Option<usize>) {
    let control = state.control(&Focus::View(InView::Job)).unwrap();
    let Kind::Select { chosen, options } = control.kind else {
        panic!("{:?}", control.kind);
    };
    let options = options.into_iter();
    (
        options.map(|it| (it.name, it.sends.is_ok())).collect(),
        chosen,
    )
}

fn shown(state: &State) -> String {
    let flow = state.signals().unwrap().flow();
    flow.shown().unwrap().name().into_owned()
}

fn lanes(state: &State) -> Waterfall<'_> {
    let shown = state.signals_at(moment(0)).unwrap();
    shown.chart.unwrap().waterfall
}

/// How many contents are asked for by name now.
fn names_asked(state: &State) -> Vec<Request> {
    let waits = state.waits_for().into_iter().map(|wait| wait.request);
    waits
        .filter(|it| matches!(it, Request::ContentName(_)))
        .collect()
}

#[test]
fn the_relay_is_read_while_the_view_shows_and_anew_when_it_shows_again() {
    let world = World::new();
    let mut state = world.open(&at_context(SHARE));
    assert_eq!((the_read(&state), state.signals()), (None, None));
    run(&mut state, [Command::Open(Location::Signals)]);
    let first = the_read(&state).unwrap();
    assert_eq!(standing(&state), "Connecting\u{2026}");
    hears(&mut state, [connected(true)]);
    assert_eq!(counted(&state), "0 events read");
    passes(&mut state, &retried());
    let count = retried().len();
    assert_eq!(counted(&state), format!("{count} events read"));

    run(&mut state, [Command::Open(Location::Signals)]);
    assert_eq!(the_read(&state).as_ref(), Some(&first), "it goes on");
    assert_eq!(counted(&state), format!("{count} events read"));

    world.run(&mut state, Command::Open(Location::read(&of_item(PLAIN))));
    assert_eq!(the_read(&state), None);
    state.hear(&first, connected(false));
    run(&mut state, [Command::Back]);
    let again = the_read(&state).unwrap();
    assert_ne!(again, first);
    assert_eq!(standing(&state), "Connecting\u{2026}");
    assert_eq!(state.signals().unwrap().flow().log().read(), 0);
    state.hear(&first, connected(false));
    assert_eq!(
        standing(&state),
        "Connecting\u{2026}",
        "a read that is over"
    );
    run(&mut state, [Command::Back, Command::Forward]);
    assert_ne!(the_read(&state), Some(again));
}

#[test]
fn a_failed_read_says_why_and_keeps_what_it_had() {
    let world = World::new();
    let mut state = world.open(SIGNALS);
    hears(&mut state, [told(Told::Lost(silence()))]);
    let error = silence();
    assert_eq!(
        standing(&state),
        format!("The events can't be read now, which is tried again. {error}")
    );
    hears(&mut state, [connected(true)]);
    assert_eq!(standing(&state), "Reading live");
    assert_eq!(state.signals().unwrap().gaps(), 0, "it had begun nowhere");
    passes(&mut state, &[Run::new(1, "a", 0).queued(0)]);
    hears(&mut state, [told(Told::Lost(silence())), connected(false)]);
    assert_eq!(counted(&state), "1 event read");
    hears(&mut state, [told(Told::Lost(silence())), connected(true)]);
    assert_eq!(counted(&state), "1 event read; some between may be missing");
    assert_eq!(shown(&state), "a");

    hears(&mut state, [told(Told::Reconnecting)]);
    assert_eq!(state.signals().unwrap().live(), &Live::Reconnecting);
    assert_eq!(standing(&state), "Reconnecting\u{2026}");
    assert_eq!(counted(&state), "1 event read; some between may be missing");
    // A loss stands as it was told first, however the tries after it fail.
    hears(&mut state, [told(Told::Lost(silence()))]);
    let lost = standing(&state);
    hears(
        &mut state,
        [told(Told::Reconnecting), told(Told::Lost(gone()))],
    );
    assert_eq!(standing(&state), lost);
    hears(&mut state, [connected(false)]);

    let before = the_read(&state).unwrap();
    hears(&mut state, [Heard::Lost]);
    assert_eq!(the_read(&state), None);
    assert_eq!(state.signals().unwrap().live(), &Live::Ended);
    assert_eq!(standing(&state), "The reading of the events broke down.");
    assert_eq!(counted(&state), "1 event read; some between may be missing");
    world.run(&mut state, Command::Reload);
    assert_ne!(the_read(&state).unwrap(), before);
    assert_eq!(standing(&state), "Connecting\u{2026}");
    hears(&mut state, [connected(true)]);
    assert_eq!(
        (shown(&state).as_str(), state.signals().unwrap().gaps()),
        ("a", 2)
    );
    let going = the_read(&state);
    world.run(&mut state, Command::Reload);
    assert_eq!(the_read(&state), going, "one that goes on isn't begun anew");
}

#[test]
fn a_content_that_no_event_names_is_asked_for_once() {
    let world = World::new();
    let mut state = world.open(SIGNALS);
    hears(&mut state, [connected(true)]);
    let jobs: Vec<Run> = (1..=6).map(|it| Run::new(it, "x", 0)).collect();
    let content = |index: usize| Request::ContentName(jobs[index].content().parse().unwrap());
    for job in &jobs {
        passes(&mut state, &[job.committed(0, 1), job.committed(1, 2)]);
    }
    assert_eq!(
        names_asked(&state),
        [0, 1, 2, 3].map(content),
        "a few at once"
    );
    let answer = |state: &mut State, name: Result<Option<String>, _>| {
        let waits = state.waits_for();
        let is_name = |it: &&_| {
            matches!(
                it,
                &&mikoshi_state::request::Wait {
                    request: Request::ContentName(_),
                    ..
                }
            )
        };
        let wait = waits.iter().find(is_name).unwrap();
        state.answer(wait, Answer::ContentName(name));
    };
    answer(&mut state, Ok(Some("found.pdf".into())));
    answer(&mut state, Ok(None));
    answer(&mut state, Err(silence()));
    assert_eq!(names_asked(&state), [3, 4, 5].map(content));
    for _ in 3..6 {
        answer(&mut state, Ok(None));
    }
    passes(
        &mut state,
        &[jobs[1].committed(2, 3), jobs[2].committed(2, 3)],
    );
    assert_eq!(names_asked(&state), []);
    let flow = state.signals().unwrap().flow();
    let named = flow.jobs().filter(|job| job.file == Some("found.pdf"));
    assert_eq!(named.count(), 1);

    run(&mut state, [Command::Reload]);
    assert_eq!(names_asked(&state).len(), 4, "a person asks again");
    passes(&mut state, &[jobs[1].made(9)]);
    assert!(
        !names_asked(&state).contains(&content(1)),
        "an event names it"
    );
}

#[test]
fn the_service_says_what_a_content_is_called() {
    let world = World::new();
    let plain = world.answer(&Request::Item(support::item(PLAIN)));
    let Some(Answer::Item(detail)) = plain else {
        panic!("{plain:?}")
    };
    let item = detail.unwrap().item;
    let asked = |sha| world.answer(&Request::ContentName(sha)).unwrap();
    assert_eq!(asked(item.sha256), Answer::ContentName(Ok(Some(item.name))));
    let other = Run::new(7, "x", 0).content().parse().unwrap();
    assert_eq!(asked(other), Answer::ContentName(Ok(None)));
}

#[test]
fn a_job_a_person_chose_stays_and_else_the_latest_shows() {
    let world = World::new();
    let mut state = world.open(SIGNALS);
    let one = Run::new(1, "one", 0);
    let events = [one.queued(0), Run::new(2, "two", 10).queued(0)];
    passes(&mut state, &events);
    assert_eq!(shown(&state), "two");
    let flow = state.signals().unwrap().flow();
    let first = flow.jobs().last().unwrap().id.clone();
    let choose = Command::ShowJob(first);
    assert!(!choose.writes());
    run(&mut state, [choose.clone()]);
    passes(&mut state, &[Run::new(3, "three", 20).queued(0)]);
    assert_eq!(shown(&state), "one");
    let lanes = lanes(&state);
    assert_eq!(lanes.origin, moment(0), "its own");

    world.run(
        &mut state,
        Command::Open(Location::read(&at_context(SHARE))),
    );
    assert_eq!(state.run(choose.clone()), Err(Refusal::NotThere));
    assert_eq!(state.signals_at(moment(0)), None);
    run(&mut state, [Command::Back]);
    assert_eq!(
        state.run(choose),
        Err(Refusal::NotThere),
        "nothing is read yet"
    );
}

#[test]
fn a_job_shows_the_upload_that_this_client_made_of_its_file() {
    let world = World::new();
    let mut state = world.open(&at_context(SHARE));
    files::send(&mut state, ["/a", "/b"].map(Into::into));
    let job = Run::new(1, "a", 0);
    let item = job.item().parse().unwrap();
    let listen = upload(&state, "a").unwrap();
    hear(
        &mut state,
        &listen,
        [Heard::Began(moment(-900)), sending(40, Reached::Nothing)],
    );
    let id = named(&state, "a").id();
    run(&mut state, [Command::Pause(id), Command::GoOn(id)]);
    let listen = upload(&state, "a").unwrap();
    let on = [
        Heard::Began(moment(-500)),
        sending(100, Reached::Arrived(item)),
        placed(item, false),
    ];
    hear(&mut state, &listen, on);
    let listen = upload(&state, "b").unwrap();
    hear(&mut state, &listen, [Heard::Began(moment(-800))]);

    run(&mut state, [Command::Open(Location::Signals)]);
    passes(&mut state, &job.whole(1));
    let shown = lanes(&state);
    assert_eq!(shown.lanes[0].kind, LaneKind::Upload);
    let sent = Bar {
        from: moment(-900),
        to: Some(moment(0)),
    };
    assert_eq!(shown.lanes[0].bars().collect::<Vec<_>>(), [sent]);
    passes(&mut state, &Run::new(2, "b", 10).whole(1));
    let shown = lanes(&state);
    assert_ne!(
        shown.lanes[0].kind,
        LaneKind::Upload,
        "it isn't an item yet"
    );
}

/// An app at the view, on a service that is asked again in no time.
fn live_app(service: &Service) -> App {
    let start = Start {
        location: Location::read(SIGNALS),
        ..Start::in_zone(Zone::UTC)
    };
    let brief = Duration::from_millis(1);
    let options = Options {
        reconnect: Reconnect {
            attempts: 1,
            delay: brief,
            longest_delay: brief,
        },
        ..Options::default()
    };
    let disk = Disk::none(service.client());
    App::new(disk, Arc::new(runtime()), start, options, || {})
}

fn is_signals(line: &Line) -> bool {
    line.request.line.ends_with("events?start=end")
}

#[test]
fn an_app_reads_the_relay_beside_the_events_it_lives_by_and_goes_on_where_it_was() {
    let desk = Desk::new(Vec::new());
    let mut app = desk.open(SIGNALS, true);
    let lines = [desk.feed(), desk.feed()];
    let [read, live] = match is_signals(&lines[0]) {
        true => lines,
        false => {
            let [live, read] = lines;
            [read, live]
        }
    };
    assert!(is_signals(&read), "{}", read.request.line);
    assert!(live.request.line.contains("type="), "{}", live.request.line);
    let events = busy();
    for (index, passed) in events.iter().enumerate() {
        read.at(&format!("1:{index}:1:0"), passed.json.clone());
    }
    let count = |state: &State| state.signals().map_or(0, |it| it.flow().log().read());
    let all = u64::try_from(events.len()).unwrap();
    app.wait_until(SOON, |state| count(state) == all);
    assert_eq!(counted(app.state()), format!("{all} events read"));
    let arrival = app
        .state()
        .signals()
        .unwrap()
        .flow()
        .log()
        .get(0)
        .unwrap()
        .at;
    assert!(arrival > moment(0), "by this machine's clock");

    read.does(Say::Break);
    let read = desk.feed();
    let last = format!("1:{}:1:0", events.len() - 1);
    assert_eq!(read.request.header("last-event-id"), Some(last.as_str()));
    read.at("2:0:1:0", events[0].json.clone());
    read.at("2:1:1:0", Run::new(77, "late", 0).queued(0).json);
    app.wait_until(SOON, |state| count(state) > all);
    assert_eq!(
        counted(app.state()),
        format!("{} events read", all + 1),
        "once each"
    );

    go(
        &mut app,
        Command::Open(Location::read(&format!(
            "/contexts/{}",
            mikoshi_fixture::answers::SHARE
        ))),
    );
    app.settle();
    assert!(read.is_hung_up());
}

#[test]
fn a_service_that_refuses_the_read_is_asked_again_and_the_view_says_so() {
    let is_full = Arc::new(AtomicBool::new(true));
    let refuses = Arc::clone(&is_full);
    let service = Store::usual().serve(move |request, stream| {
        if !request.line.contains("events?start=end") {
            return false;
        }
        if refuses.load(Ordering::SeqCst) {
            refuse(stream);
        } else {
            open_events(stream);
            send(stream, &retried());
            wait_for_close(stream);
        }
        true
    });
    let mut app = live_app(&service);
    let live = |state: &State| state.signals().unwrap().live().clone();
    app.wait_until(SOON, |state| matches!(live(state), Live::Lost(_)));
    let told = standing(app.state());
    assert!(
        told.contains("serves as many reads as it may") && told.ends_with('.'),
        "{told}"
    );
    is_full.store(false, Ordering::SeqCst);
    let count = u64::try_from(retried().len()).unwrap();
    app.wait_until(SOON, |state| {
        state.signals().unwrap().flow().log().read() == count
    });
    assert_eq!(counted(app.state()), format!("{count} events read"));
}

fn queue(state: &State, at: i64) -> String {
    let shown = state.signals_at(moment(at)).unwrap();
    shown.pressure.queue_text()
}

#[test]
fn a_job_that_waited_before_a_gap_is_not_said_to_wait_after_it() {
    let world = World::new();
    let mut state = world.open(SIGNALS);
    let [one, other] = [Run::new(1, "one", 0), Run::new(2, "two", 0)];
    hears(&mut state, [connected(true)]);
    passes(&mut state, &[one.queued(0), other.queued(10)]);
    hears(&mut state, [told(Told::Lost(silence())), connected(false)]);
    let known = "Queue: 2 jobs waiting, oldest one for 5s";
    assert_eq!(queue(&state, 5_000), known, "nothing was missed");

    hears(&mut state, [told(Told::Lost(silence())), connected(true)]);
    let unsure = "Queue: 2 jobs queued before a gap in the reading may wait still";
    assert_eq!(queue(&state, 5_000_000), unsure);
    passes(&mut state, &[Run::new(3, "three", 5_000).queued(0)]);
    assert_eq!(
        queue(&state, 9_000),
        "Queue: 1 job waiting, oldest three for 4s; 2 jobs queued before a gap in the reading may wait still"
    );
    passes(&mut state, &[one.part(6_000), other.done(7_000)[0].clone()]);
    assert_eq!(
        queue(&state, 9_000),
        "Queue: 1 job waiting, oldest three for 4s"
    );

    hears(&mut state, [Heard::Lost]);
    let unsure = "Queue: 1 job queued before a gap in the reading may wait still";
    assert_eq!(queue(&state, 9_000), unsure, "nothing reads any more");
    passes_again(&world, &mut state);
    passes(&mut state, &[Run::new(3, "three", 8_000).queued(1)]);
    assert_eq!(
        queue(&state, 9_001),
        "Queue: 1 job waiting, oldest three for 1s"
    );
}

fn passes_again(world: &World, state: &mut State) {
    world.run(state, Command::Reload);
    hears(state, [connected(true)]);
}

#[test]
fn what_shows_is_of_one_moment_and_says_how_long_it_stays() {
    let world = World::new();
    let mut state = world.open_as(Start {
        location: Location::read(SIGNALS),
        ..Start::in_zone(Zone::named("America/New_York").unwrap())
    });
    let shown = state.signals_at(moment(0)).unwrap();
    assert_eq!(shown.stays, None);
    let none = vec![("No job read yet".to_owned(), false)];
    assert_eq!(options(&state), (none, Some(0)), "it stands there");
    let shown = state.signals_at(moment(0)).unwrap();
    assert_eq!((shown.job, shown.title().as_str()), (None, "Latency"));

    let waits = Run::new(1, "one", 0);
    hears(&mut state, [connected(true)]);
    passes(&mut state, &[waits.queued(0)]);
    let shown = state.signals_at(moment(20_300)).unwrap();
    assert!(shown.chart.as_ref().unwrap().waterfall.is_open());
    let second = Some(Duration::from_millis(700));
    assert_eq!(shown.stays, second, "a bar that grows waits for the line");
    assert_eq!(
        shown.chart.as_ref().unwrap().axis.range(),
        Duration::from_millis(20_300)
    );
    assert_eq!(shown.title(), "Latency of one");

    passes(&mut state, &Run::new(2, "two", 1_000).whole(1));
    let shown = state.signals_at(moment(20_300)).unwrap();
    let started = |name: &str, second: &str| {
        (
            format!("{name} \u{b7} Dec 19, 2026, 11:03:{second}\u{a0}AM"),
            true,
        )
    };
    let jobs = vec![started("two", "01"), started("one", "00")];
    assert_eq!(options(&state), (jobs, Some(0)));
    assert_eq!(
        shown.stays,
        Some(Duration::from_millis(700)),
        "the queue's line"
    );
    let ahead = state.signals_at(moment(-400)).unwrap();
    assert_eq!(ahead.stays, Some(Duration::from_millis(1_400)));
    let before = queue(&state, 21_000);
    assert_ne!(queue(&state, 20_999), before);

    let lost = Heard::Signal(Told::Lost(silence()), moment(21_000));
    hears(&mut state, [lost]);
    let again = Heard::Signal(Told::Lost(silence()), moment(50_000));
    hears(&mut state, [again]);
    assert_eq!(queue(&state, 90_000), before, "as it was when it was lost");
    assert_eq!(state.signals_at(moment(90_000)).unwrap().stays, None);
    hears(&mut state, [connected(false)]);
    assert_ne!(queue(&state, 90_000), before);
    passes(&mut state, &[waits.started(90_000, 1)]);
    assert_eq!(state.signals_at(moment(91_000)).unwrap().stays, None);
}
