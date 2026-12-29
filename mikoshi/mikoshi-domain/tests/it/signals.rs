//! What the relay's events add up to, by the web client's own cases (`web/test/unit/signals.test.ts` and
//! `waterfall-axis.test.ts` at `ce3a365`) and beyond them. Where a case differs from the web's, it says why.

use std::collections::BTreeSet;
use std::time::Duration;

use mikoshi_domain::digest::Sha256;
use mikoshi_domain::signals::{
    Bar, DATA_BYTES, Data, Flow, KEPT_BARS, KEPT_BYTES, KEPT_EVENTS, KEPT_ITEMS, KEPT_JOBS,
    LANE_BARS, LaneKind, Signal, duration_text,
};
use mikoshi_domain::time::{Timestamp, Zone};
use mikoshi_fixture::relay::{Passed, Run, at, busy, retried};

const TAPE: &str = "ghost-tape-3.ogg";

fn moment(ms: i64) -> Timestamp {
    at(ms).parse().unwrap()
}

fn take(flow: &mut Flow, events: &[Passed]) {
    for passed in events {
        flow.take(Signal::read(&passed.json), passed.at.parse().unwrap());
    }
}

fn after(events: &[Passed]) -> Flow {
    let mut flow = Flow::default();
    take(&mut flow, events);
    flow
}

fn tape() -> Run {
    Run::new(0xaa, TAPE, 0)
}

/// The web's own job, event by event.
fn ran() -> Vec<Passed> {
    let run = tape();
    vec![
        run.made(100),
        run.queued(200),
        run.started(500, 1),
        run.part(600),
        run.bunrei(700, "output", "docproc", 3, "{}"),
        run.inference(900, 150),
        run.batch(1000, 4),
        run.committed(1040, 4),
        run.attempt_failed(1100, 1),
        run.started(1200, 2),
        run.inference(1400, 50),
        run.batch(1500, 8),
        run.committed(1560, 8),
        run.batch(1600, 9),
        run.bunrei(1700, "completed", "bunrei", 10, "{}"),
        run.of_content(1750, "ingested", ""),
    ]
}

fn names(flow: &Flow) -> Vec<String> {
    flow.jobs().map(|job| job.name().into_owned()).collect()
}

fn sha(run: &Run) -> Sha256 {
    run.content().parse().unwrap()
}

/// The bars of a lane of the job that shows, in the order of when they begin.
fn bars(flow: &Flow, kind: LaneKind) -> Vec<Bar> {
    let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
    let lane = shown.lanes.iter().find(|lane| lane.kind == kind).unwrap();
    let mut bars: Vec<Bar> = lane.bars().collect();
    bars.sort_by_key(|bar| (bar.from, bar.to));
    bars
}

fn summary(flow: &Flow, kind: LaneKind) -> String {
    let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
    let mut lanes = shown.lanes.into_iter();
    lanes.find(|lane| lane.kind == kind).unwrap().summary
}

fn ticks(flow: &Flow) -> Vec<Timestamp> {
    let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
    shown.lanes.iter().flat_map(|lane| lane.ticks()).collect()
}

fn bar(from: i64, to: i64) -> Bar {
    Bar {
        from: moment(from),
        to: Some(moment(to)),
    }
}

/// `json` without a member, whose value ends at the next comma.
fn without(passed: &Passed, member: &str) -> Passed {
    let (before, rest) = passed.json.split_once(&format!(r#""{member}":"#)).unwrap();
    let (_, rest) = rest.split_once(',').unwrap();
    Passed {
        json: format!("{before}{rest}"),
        ..passed.clone()
    }
}

fn with(passed: &Passed, from: &str, to: &str) -> Passed {
    assert!(passed.json.contains(from), "{from}");
    Passed {
        json: passed.json.replacen(from, to, 1),
        ..passed.clone()
    }
}

#[test]
fn the_latest_job_to_start_is_first_and_each_has_its_files_name() {
    let mut events = ran();
    events.push(Run::new(0xbb, "notes.pdf", 0).queued(300));
    let flow = after(&events);
    assert_eq!(names(&flow), ["notes.pdf", TAPE]);
    assert_eq!(flow.job_count(), 2);
    let tape = flow.jobs().last().unwrap();
    assert_eq!(tape.start, moment(200), "the item was made before it");
    assert_eq!(
        tape.option(&Zone::UTC),
        "ghost-tape-3.ogg \u{b7} Dec 19, 2026, 4:03:00\u{a0}PM"
    );
}

#[test]
fn a_job_is_called_by_the_first_that_is_known_of_its_file() {
    let run = tape();
    let mut flow = after(&[run.started(900, 1)]);
    assert_eq!(names(&flow), ["job 000000aa"]);
    assert_eq!(flow.unnamed().count(), 0, "nobody can ask what it is of");
    take(&mut flow, &[run.committed(950, 4)]);
    assert_eq!(names(&flow), ["content 000000000000"]);
    assert_eq!(flow.jobs().next().unwrap().file, None);
    flow.name_content(sha(&run), Some("resolved.ogg".into()));
    assert_eq!(names(&flow), ["resolved.ogg"]);
    take(&mut flow, &[with(&run.made(960), TAPE, "made.ogg")]);
    assert_eq!(names(&flow), ["made.ogg"]);
    take(&mut flow, &[run.queued(970)]);
    assert_eq!(names(&flow), [TAPE]);
}

#[test]
fn a_content_without_a_name_is_looked_for_once() {
    let (one, other) = (tape(), Run::new(0x0b, "b.ogg", 0));
    let mut flow = after(&[
        one.committed(900, 1),
        one.committed(950, 2),
        other.done(960)[1].clone(),
    ]);
    let unnamed = |flow: &Flow| flow.unnamed().collect::<Vec<_>>();
    assert_eq!(unnamed(&flow), [sha(&one), sha(&other)], "as they came");
    flow.name_content(sha(&one), None);
    assert_eq!(unnamed(&flow), [sha(&other)]);
    take(&mut flow, &[one.committed(1000, 3)]);
    assert_eq!(unnamed(&flow), [sha(&other)], "it was looked for already");
    flow.look_again();
    assert_eq!(unnamed(&flow), [sha(&other), sha(&one)]);
    take(&mut flow, &[one.made(1100)]);
    flow.name_content(sha(&other), Some("b.ogg".into()));
    flow.look_again();
    assert_eq!(unnamed(&flow), []);
}

#[test]
fn contents_are_looked_for_again_in_the_same_order_each_time() {
    let runs: Vec<Run> = (1..=12).map(|it| Run::new(it, "a.ogg", 0)).collect();
    let committed: Vec<_> = runs.iter().map(|it| it.committed(900, 1)).collect();
    let mut flow = after(&committed);
    for run in &runs {
        flow.name_content(sha(run), None);
    }
    assert_eq!(flow.unnamed().count(), 0);
    flow.look_again();
    let again: Vec<_> = flow.unnamed().collect();
    assert_eq!(again.len(), runs.len());
    assert!(again.is_sorted(), "{again:?}");
}

#[test]
fn a_job_crosses_seven_lanes() {
    let flow = after(&ran());
    let id = flow.shown().unwrap().id.clone();
    let shown = flow.waterfall(&id, []).unwrap();
    assert_eq!(shown.origin, moment(100), "when its item was made");
    assert!(!shown.is_open());
    let kinds: Vec<String> = shown
        .lanes
        .iter()
        .map(|lane| lane.kind.to_string())
        .collect();
    let all = [
        "upload",
        "queue",
        "docproc",
        "docinfer",
        "model calls",
        "batch commit",
        "relay to client",
    ];
    assert_eq!(kinds, all[1..], "nobody uploaded it from here");

    assert_eq!(bars(&flow, LaneKind::Queue), [bar(200, 500)]);
    assert_eq!(bars(&flow, LaneKind::Docproc), [bar(600, 700)]);
    assert_eq!(bars(&flow, LaneKind::Docinfer), [bar(900, 1600)]);
    let calls = [bar(750, 900), bar(1350, 1400)];
    assert_eq!(bars(&flow, LaneKind::ModelCalls), calls);
    assert_eq!(summary(&flow, LaneKind::ModelCalls), "2 calls, 200ms total");
    let commits = [bar(1000, 1040), bar(1500, 1560)];
    assert_eq!(bars(&flow, LaneKind::BatchCommit), commits);
    assert_eq!(ticks(&flow), [moment(1600)], "one that wasn't committed");
    assert_eq!(summary(&flow, LaneKind::BatchCommit), "avg 50ms");
    let relay = bars(&flow, LaneKind::Relay);
    assert_eq!((relay.len(), relay[0]), (ran().len(), bar(100, 102)));
    assert_eq!(summary(&flow, LaneKind::Relay), "p50 2ms, p95 2ms");

    let began = moment(-300);
    let item = tape().item().parse().unwrap();
    let other = Run::new(1, "a", 0).item().parse().unwrap();
    let shown = flow
        .waterfall(&id, [(other, moment(-400)), (item, began)])
        .unwrap();
    let kinds: Vec<String> = shown
        .lanes
        .iter()
        .map(|lane| lane.kind.to_string())
        .collect();
    assert_eq!(kinds, all);
    assert_eq!(shown.lanes[0].bars().collect::<Vec<_>>(), [bar(-300, 100)]);
    assert_eq!(shown.origin, began);
    let late = flow.waterfall(&id, [(item, moment(5000))]).unwrap();
    let late: Vec<Bar> = late.lanes[0].bars().collect();
    assert_eq!(late, [bar(5000, 5000)], "it was there before it was sent");
}

/// What a flow says, whatever order it says it in.
fn said(flow: &Flow) -> Vec<String> {
    let now = moment(90_000);
    let pressure = flow.pressure(now);
    let mut said = vec![
        pressure.queue_text(),
        pressure.retries_text(),
        flow.counted(),
    ];
    for job in flow.jobs() {
        said.push(job.option(&Zone::UTC));
        let shown = flow.waterfall(job.id, []).unwrap();
        said.push(format!("{:?} {:?}", shown.origin, shown.axis(now)));
        for lane in &shown.lanes {
            let bars: BTreeSet<String> = lane.bars().map(|bar| format!("{bar:?}")).collect();
            let ticks: Vec<Timestamp> = lane.ticks().collect();
            said.push(format!("{} {} {bars:?} {ticks:?}", lane.kind, lane.summary));
        }
    }
    said
}

#[test]
fn events_out_of_order_come_to_the_same() {
    let mut events = busy();
    assert!((300..320).contains(&events.len()), "{}", events.len());
    let expected = said(&after(&events));
    assert_eq!(after(&events).job_count(), 11);
    assert!(
        expected[0].starts_with("Queue: 2 jobs waiting"),
        "{expected:?}"
    );
    assert!(
        expected[1].starts_with("Retries: 2: attempt 2 of ghost"),
        "{expected:?}"
    );
    events.reverse();
    assert_eq!(said(&after(&events)), expected);
    // Every seventh, then every seventh of the rest, and so on.
    let count = events.len();
    let mixed = (0..count).map(|index| events[index * 7 % count].clone());
    assert_ne!(count % 7, 0, "it takes each once");
    assert_eq!(said(&after(&mixed.collect::<Vec<_>>())), expected);
}

#[test]
fn a_job_that_waits_has_a_bar_that_grows() {
    let run = tape();
    let mut flow = after(&[run.queued(300)]);
    let open = Bar {
        from: moment(300),
        to: None,
    };
    assert_eq!(bars(&flow, LaneKind::Queue), [open]);
    assert_eq!(open.lasts(moment(2_300)), Duration::from_secs(2));
    let id = flow.shown().unwrap().id.clone();
    let shown = flow.waterfall(&id, []).unwrap();
    assert!(shown.is_open());
    assert_eq!(shown.axis(moment(300)).range(), Duration::from_secs(1));
    let later = shown.axis(moment(20_300));
    assert_eq!(later.range(), Duration::from_secs(20));
    assert_eq!(later.span(&open), (0.0, 1.0));
    take(
        &mut flow,
        &[run.bunrei(400, "cancelled", "bunrei", 2, "{}")],
    );
    assert_eq!(bars(&flow, LaneKind::Queue), [], "it ended without a start");
    assert_eq!(flow.pressure(moment(500)).waiting, 0);

    let begun = after(&ran()[3..]);
    assert_eq!(bars(&begun, LaneKind::Queue), [], "that wasn't read");
    let shown = begun.waterfall(begun.shown().unwrap().id, []).unwrap();
    assert_eq!(shown.origin, moment(600), "only what was read");
}

#[test]
fn times_that_go_backward_make_no_bar_of_less_than_nothing() {
    let run = tape();
    let early = Passed {
        at: at(-5_000),
        ..run.queued(300)
    };
    let flow = after(&[
        early,
        run.started(100, 1),
        run.batch(200, 4),
        run.committed(150, 4),
    ]);
    assert_eq!(bars(&flow, LaneKind::Relay)[3], bar(300, 300));
    assert_eq!(bars(&flow, LaneKind::Queue), []);
    assert_eq!(bars(&flow, LaneKind::BatchCommit), []);
    assert_eq!(ticks(&flow), [moment(200)]);
    let waits = after(&[run.queued(300)]);
    let pressure = waits.pressure(moment(0));
    assert_eq!(pressure.oldest.unwrap().wait, Duration::ZERO);
}

#[test]
fn what_an_event_lacks_costs_only_what_it_says() {
    let run = tape();
    let untimed = without(&run.started(100, 2), "time");
    let flow = after(std::slice::from_ref(&untimed));
    assert_eq!(
        (flow.job_count(), flow.counted()),
        (0, "1 event read".into())
    );
    let mut flow = after(&[untimed, run.queued(50)]);
    assert_eq!(flow.pressure(moment(500)).waiting, 0, "it began, whenever");
    assert_eq!(flow.pressure(moment(500)).retries, 0);
    assert_eq!(bars(&flow, LaneKind::Queue), []);
    let numberless = without(&run.batch(300, 4), "jobsequence");
    take(
        &mut flow,
        &[numberless.clone(), numberless, run.committed(320, 4)],
    );
    assert_eq!(ticks(&flow), [moment(300); 2]);

    let took = |took: &str| with(&run.inference(400, 7), r#""took_ms":7"#, took);
    let strange = [
        took(r#""took_ms":"7""#),
        took(r#""took_ms":-7"#),
        took(r#""took_ms":1e300"#),
        took(r#""took_ms":1e17"#),
        took(r#""took":7"#),
        run.bunrei(400, "inference", "docinfer", 4, "[1]"),
        run.bunrei(400, "started", "bunrei", 4, r#"{"attempt":-1,"replica":7}"#),
        run.bunrei(400, "seance", "ether", 4, "null"),
        with(&run.queued(400), "sha256", "sha"),
        with(
            &run.part(400),
            &format!(r#""correlationid":"{}""#, run.job()),
            r#""x":1"#,
        ),
        with(&run.part(400), &run.job(), "x").clone(),
    ];
    take(&mut flow, &strange);
    assert_eq!(summary(&flow, LaneKind::ModelCalls), "");
    assert!(flow.log().iter().all(|it| it.event.is_ok()));
    let half = took(r#""took_ms":7.5"#);
    take(&mut flow, &[half]);
    assert_eq!(summary(&flow, LaneKind::ModelCalls), "1 call, 8ms total");
}

/// The web takes a retry's correlation for its job, though that names the request that asked for it, and so lists a job
/// that is none.
#[test]
fn an_event_that_names_no_job_is_of_none() {
    let run = tape();
    let content = run.content();
    let data = format!(r#"{{"sha256":"{content}","state":"pending","retries":1}}"#);
    let retry = run.mikoshi(100, "content.ingest.retried", &content, &data);
    let long = "7".repeat(200);
    let endless = with(
        &run.part(200),
        &format!(r#"correlationid":"{}"#, run.job()),
        &format!(r#"correlationid":"{long}"#),
    );
    let flow = after(&[retry, endless, run.made(300)]);
    assert_eq!(flow.job_count(), 0);
    assert_eq!(flow.log().read(), 3);
    assert_eq!(flow.unnamed().count(), 0);
}

#[test]
fn an_event_that_cannot_be_read_keeps_its_place_in_the_log() {
    let run = tape();
    let broken = Passed {
        json: "not json".into(),
        at: at(0),
    };
    let nameless = without(&run.part(20), "id");
    let kindless = without(&run.part(10), "type");
    let flow = after(&[broken, nameless, kindless, run.part(30)]);
    let ids: Vec<Option<Option<String>>> = flow
        .log()
        .iter()
        .map(|it| it.event.as_ref().err().map(|it| it.id.clone()))
        .collect();
    let id = "000000aa-10-part-3".to_owned();
    assert_eq!(ids, [Some(None), Some(None), Some(Some(id)), None]);
    assert_eq!(flow.counted(), "4 events read");
}

#[test]
fn the_log_has_each_event_as_it_was_sent() {
    let run = tape();
    let sent = with(
        &run.batch(1000, 4),
        r#""layer""#,
        r#""batchchunks":3,"layer""#,
    );
    let flow = after(&[sent, without(&run.made(0), "subject")]);
    let arrival = flow.log().get(0).unwrap();
    assert_eq!((arrival.number, arrival.at), (1, moment(1002)));
    let signal = arrival.event.as_ref().unwrap();
    assert_eq!(
        (signal.kind.as_str(), signal.source.as_str()),
        ("bunrei.job.batch", "bunrei")
    );
    assert_eq!(signal.subject.as_deref(), Some(run.job().as_str()));
    assert_eq!(signal.time, Some(moment(1000)));
    let extensions = [
        ("batchchunks", "3"),
        ("correlationid", &run.job()),
        ("jobsequence", "4"),
        ("layer", "docinfer"),
    ];
    let extensions = extensions.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(signal.extensions, extensions);
    assert_eq!(signal.data, Data::Json(r#"{"chunks":[]}"#.into()));
    let other = flow.log().get(1).unwrap().event.as_ref().unwrap();
    assert_eq!(other.subject, None);
}

#[test]
fn an_event_is_about_a_file() {
    let run = tape();
    let mut events = ran();
    let (item, context) = (run.item(), "019adf00-0000-7000-8000-0000000000b2");
    let placed = format!(r#"{{"context_id":"{context}","item_id":"{item}"}}"#);
    let gone = |item: &str| {
        let data = format!(r#"{{"id":"{item}"}}"#);
        run.mikoshi(3000, "item.deleted", item, &data)
    };
    events.push(run.mikoshi(2000, "context.item.added", context, &placed));
    events.extend([gone(&item), gone(context)]);
    let flow = after(&events);
    let files = |flow: &Flow| -> Vec<Option<String>> {
        let each = flow.log().iter().map(|it| it.event.as_ref().unwrap());
        each.map(|it| flow.file_of(it).map(str::to_owned)).collect()
    };
    let mut expected = vec![Some(TAPE.to_owned()); events.len()];
    expected[events.len() - 1] = None;
    assert_eq!(files(&flow), expected);

    let mut flow = after(&[run.started(0, 1), run.done(900)[1].clone()]);
    assert_eq!(files(&flow), [None, None]);
    flow.name_content(sha(&run), Some("resolved.ogg".into()));
    let resolved = Some("resolved.ogg".to_owned());
    assert_eq!(files(&flow), [resolved.clone(), resolved]);
}

#[test]
fn what_waits_and_what_is_tried_again_press_on_the_jobs() {
    let mut events = ran();
    events.extend([
        Run::new(0xd4, "later.pdf", 0).queued(800),
        Run::new(0xbb, "notes.pdf", 0).queued(300),
    ]);
    let flow = after(&events);
    let pressure = flow.pressure(moment(5_300));
    assert_eq!(pressure.waiting, 2);
    assert_eq!(
        pressure.queue_text(),
        "Queue: 2 jobs waiting, oldest notes.pdf for 5s"
    );
    assert_eq!(
        pressure.retries_text(),
        "Retries: 2: attempt 2 of ghost-tape-3.ogg on replica-2, attempt 1 of ghost-tape-3.ogg failed on replica-1"
    );
    let none = after(&ran()[..3]);
    let none = none.pressure(moment(1_000));
    assert_eq!(none.queue_text(), "Queue: no job read is waiting");
    assert_eq!(none.retries_text(), "Retries: none");

    // The start of the attempt is heard of after its failure, and both are heard twice.
    let run = tape();
    let mut flow = after(&[run.attempt_failed(1100, 1)]);
    assert_eq!(
        flow.pressure(moment(0)).retries_text(),
        "Retries: 1: attempt 1 of job 000000aa failed"
    );
    take(
        &mut flow,
        &[
            run.started(500, 1),
            run.attempt_failed(1100, 1),
            run.started(500, 1),
        ],
    );
    let told = "Retries: 1: attempt 1 of job 000000aa failed on replica-1";
    assert_eq!(flow.pressure(moment(0)).retries_text(), told);

    let mut many = Flow::default();
    for number in 0..25 {
        let run = Run::new(number, "a", i64::from(number));
        take(&mut many, &[run.queued(0), run.started(1, 2)]);
    }
    let pressure = many.pressure(moment(0));
    assert_eq!((pressure.retries, pressure.latest.len()), (25, 20));
    assert!(pressure.retries_text().ends_with(", and 5 earlier"));
    assert_eq!(pressure.latest[0].at, moment(25));
}

#[test]
fn a_chosen_job_stays_and_the_latest_shows_until_then() {
    let (one, other) = (tape(), Run::new(0xbb, "notes.pdf", 0));
    let mut flow = after(&[one.queued(0)]);
    assert_eq!(flow.shown().unwrap().name(), TAPE);
    let (first, is_chosen) = (flow.shown().unwrap().id.clone(), flow.is_chosen());
    take(&mut flow, &[other.queued(100)]);
    assert_eq!(
        (flow.shown().unwrap().name().as_ref(), is_chosen),
        ("notes.pdf", false)
    );
    assert!(flow.choose(&first));
    take(&mut flow, &[Run::new(0xcc, "c", 0).queued(200)]);
    assert_eq!(flow.shown().unwrap().name(), TAPE);
    let mut empty = Flow::default();
    assert!(!empty.choose(&first), "it isn't there");
    assert_eq!(empty.shown(), None);
}

#[test]
fn the_log_keeps_the_latest_and_says_how_many_there_were() {
    let run = tape();
    let mut flow = after(&[run.queued(0)]);
    for ms in 0..5_100 {
        take(&mut flow, &[run.part(ms)]);
    }
    let log = flow.log();
    assert_eq!((log.read(), log.len()), (5_101, KEPT_EVENTS));
    assert_eq!(log.get(0).unwrap().number, 102, "the oldest went");
    let places = [101, 102, 5_101, 5_102].map(|number| log.place(number));
    assert_eq!(places, [None, Some(0), Some(KEPT_EVENTS - 1), None]);
    assert_eq!(log.get(KEPT_EVENTS), None);
    assert_eq!(flow.counted(), "5101 events read, the latest 5000 kept");
    assert_eq!(
        flow.shown().unwrap().start,
        moment(0),
        "the job lost nothing"
    );
    assert_eq!(names(&flow), [TAPE]);
}

#[test]
fn large_events_take_no_more_than_their_share() {
    let run = tape();
    let long = |bytes: usize| format!(r#"{{"a":"{}"}}"#, "a".repeat(bytes - 8));
    let mut flow = Flow::default();
    let sent = |bytes: usize| run.bunrei(0, "batch", "docinfer", 1, &long(bytes));
    take(&mut flow, &[sent(DATA_BYTES), sent(DATA_BYTES + 1)]);
    let data = |index: usize| {
        let arrival = flow.log().get(index).unwrap();
        arrival.event.as_ref().unwrap().data.clone()
    };
    assert_eq!(data(0), Data::Json(long(DATA_BYTES).into()));
    assert_eq!(data(1), Data::TooLong(DATA_BYTES + 1));
    for _ in 0..300 {
        take(&mut flow, &[sent(DATA_BYTES)]);
    }
    let kept = flow.log().len();
    assert!(kept * DATA_BYTES <= KEPT_BYTES && kept > 200, "{kept}");
    assert_eq!(flow.log().read(), 302);

    let name = "\u{1f47b}".repeat(100_000);
    let mut flow = after(&[Run::new(1, &name, 0).queued(0)]);
    assert!(flow.shown().unwrap().name().len() < 1_100);
    let crowded = (0..500).map(|index| format!(r#""x{index}":"{name}","#));
    let crowded = with(
        &run.part(0),
        r#""layer""#,
        &(crowded.collect::<String>() + r#""layer""#),
    );
    take(&mut flow, &[crowded]);
    let signal = flow.log().get(1).unwrap().event.as_ref().unwrap();
    assert_eq!(signal.extensions.len(), 32);
    assert!(
        signal
            .extensions
            .iter()
            .all(|(_, value)| value.len() < 1_100)
    );
}

#[test]
fn too_many_jobs_let_go_of_those_that_are_over_and_never_the_chosen_one() {
    let most = u32::try_from(KEPT_JOBS).unwrap();
    let run = |number: u32| Run::new(number, &format!("{number}"), i64::from(number));
    let mut flow = after(&[run(0).queued(0), run(0).done(1)[0].clone()]);
    let chosen = flow.shown().unwrap().id.clone();
    assert!(flow.choose(&chosen));
    take(&mut flow, &[run(1).queued(0), run(1).started(1, 2)]);
    for number in 2..most {
        take(
            &mut flow,
            &[run(number).queued(0), run(number).done(1)[0].clone()],
        );
    }
    assert_eq!((flow.job_count(), flow.jobs_let_go()), (KEPT_JOBS, 0));
    for number in most..most + 10 {
        take(&mut flow, &[run(number).queued(0)]);
    }
    assert_eq!((flow.job_count(), flow.jobs_let_go()), (KEPT_JOBS, 10));
    let left: BTreeSet<String> = names(&flow).into_iter().collect();
    assert!(
        left.contains("0") && left.contains("1"),
        "chosen, and going on"
    );
    let gone: Vec<u32> = (0..most + 10)
        .filter(|it| !left.contains(&it.to_string()))
        .collect();
    assert_eq!(gone, (2..12).collect::<Vec<_>>());
    assert_eq!(flow.pressure(moment(0)).waiting, 10);

    // With none that is over, the one not heard of for longest goes, and its retry is counted still.
    for number in most + 10..2 * most + 10 {
        take(&mut flow, &[run(number).queued(0)]);
    }
    assert!(!names(&flow).contains(&"1".to_owned()));
    assert_eq!(flow.shown().unwrap().name(), "0");
    let pressure = flow.pressure(moment(0));
    assert_eq!((pressure.retries, pressure.latest.len()), (1, 0));
    assert_eq!(pressure.retries_text(), "Retries: 1, no longer kept");
}

#[test]
fn a_job_of_very_many_events_keeps_its_latest_bars_and_counts_all() {
    let run = tape();
    let mut flow = Flow::default();
    let extra = 100;
    let most = i64::try_from(LANE_BARS).unwrap() + extra;
    for ms in 0..most {
        let slow = Passed {
            at: at(ms + if ms < extra { 9_000 } else { 3 }),
            ..run.inference(ms, 1)
        };
        let number = u32::try_from(ms).unwrap();
        take(&mut flow, &[slow, run.batch(ms, number)]);
    }
    let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
    for lane in shown.lanes {
        let marks = lane.bars().count() + lane.ticks().count();
        match lane.kind {
            LaneKind::ModelCalls | LaneKind::BatchCommit => {
                assert_eq!((marks, lane.let_go), (LANE_BARS, 100), "{}", lane.kind);
                assert_eq!(lane.let_go_text().unwrap(), "100 earlier not shown");
            }
            LaneKind::Relay => {
                assert_eq!((marks, lane.let_go), (LANE_BARS, 200 + 4_096));
                assert_eq!(lane.summary, "p50 2ms, p95 3ms of the latest 4096");
            }
            _ => assert_eq!((lane.let_go, lane.let_go_text()), (0, None)),
        }
    }
    assert_eq!(
        summary(&flow, LaneKind::ModelCalls),
        "4196 calls, 4.2s total"
    );
    assert_eq!(shown.origin, moment(-1), "where the first of them was");
}

#[test]
fn the_middle_and_the_tail_of_the_relays_delay_are_by_the_nearest_rank() {
    let late = |(index, passed): (usize, Passed)| Passed {
        at: at(passed_at(&passed) + i64::try_from(index).unwrap()),
        ..passed
    };
    let events: Vec<Passed> = ran().into_iter().enumerate().map(late).collect();
    assert_eq!(
        summary(&after(&events), LaneKind::Relay),
        "p50 9ms, p95 17ms"
    );
    let one = after(&events[1..2]);
    assert_eq!(summary(&one, LaneKind::Relay), "p50 3ms, p95 3ms");
}

/// When it arrives, in the milliseconds that `at` takes.
fn passed_at(passed: &Passed) -> i64 {
    let arrives: Timestamp = passed.at.parse().unwrap();
    i64::try_from(arrives.since(moment(0)).as_millis()).unwrap()
}

#[test]
fn an_axis_has_a_few_labels_in_whole_steps() {
    let labels = |ms: i64| {
        let flow = after(&[tape().queued(0)]);
        let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
        let axis = shown.axis(moment(ms));
        let labels = axis.labels();
        assert!((0.0..=1.0).contains(&axis.place_of(*labels.last().unwrap())));
        labels.into_iter().map(duration_text).collect::<Vec<_>>()
    };
    assert_eq!(labels(1_000), ["0s", "500ms", "1s"]);
    assert_eq!(labels(12_000), ["0s", "5s", "10s"]);
    assert_eq!(labels(19_400), ["0s", "5s", "10s", "15s"]);
    assert_eq!(labels(40_000), ["0s", "10s", "20s", "30s", "40s"]);
    assert_eq!(labels(150_000), ["0s", "1m", "2m"]);
    assert_eq!(labels(3 * 3_600_000), ["0s", "1h", "2h", "3h"]);
    let flow = after(&[tape().queued(0)]);
    let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
    let days = shown.axis("2027-01-08T16:03:00Z".parse().unwrap()).labels();
    let days: Vec<String> = days.into_iter().map(duration_text).collect();
    assert_eq!(days, ["0s", "5d", "10d", "15d", "20d"]);
}

/// When what is in each lane of the job that shows was, in words, at a time.
fn whens(flow: &Flow, now: i64) -> Vec<String> {
    let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
    let axis = shown.axis(moment(now));
    shown.lanes.iter().map(|it| axis.when_text(it)).collect()
}

#[test]
fn when_what_is_in_a_lane_was_is_said_from_the_axis_beginning() {
    let ended = [
        "300ms, from 100ms to 400ms",
        "100ms, from 500ms to 600ms",
        "700ms, from 800ms to 1.5s",
        "from 650ms to 1.3s",
        // The tick of a batch that wasn't committed is after its bars.
        "from 900ms to 1.5s",
        "from 0s to 1.7s",
    ];
    let flow = after(&ran());
    assert_eq!(whens(&flow, 5_000), ended);
    let run = tape();
    let waits = after(&[run.queued(300)]);
    let said = whens(&waits, 400);
    assert_eq!(said[..2], ["from 0s, goes on", "nothing"]);
    assert_eq!(
        whens(&waits, 90_000),
        said,
        "a second that passes is no news"
    );
    // A batch that wasn't committed is a moment.
    let ticked = after(&[run.started(100, 1), run.batch(300, 4)]);
    assert_eq!(whens(&ticked, 400)[4], "at 200ms");
}

#[test]
fn a_job_is_told_from_another_of_its_name_by_the_time_it_started() {
    let flow = after(&ran());
    let job = flow.shown().unwrap();
    let short = job.started_text(&Zone::UTC);
    let whole = job.option(&Zone::UTC);
    assert!(whole.starts_with(TAPE) && whole.ends_with(&short));
    let start = "2026-12-22T23:12:05Z".parse::<Timestamp>().unwrap();
    assert_eq!(start.local(&Zone::UTC).clock_in_words(), "11:12:05\u{a0}PM");
}

/// What was used today says the time, and else the day: which day it is, is by the person's own clock.
#[test]
fn a_time_of_today_is_said_without_its_date_and_another_without_its_time() {
    let at = |zone: &str| {
        let zone = Zone::named(zone).unwrap();
        move |time: &str| time.parse::<Timestamp>().unwrap().local(&zone)
    };
    let (here, there) = (at("UTC"), at("Asia/Tokyo"));
    let (used, now) = ("2026-12-22T14:12:05Z", "2026-12-22T23:59:00Z");
    assert_eq!(here(used).shortly_in_words(here(now)), "2:12\u{a0}PM");
    assert_eq!(there(used).shortly_in_words(there(now)), "Dec 22, 2026");
    let next = here("2026-12-23T00:00:00Z");
    assert_eq!(here(used).shortly_in_words(next), "Dec 22, 2026");
}

#[test]
fn a_time_is_said_in_few_letters() {
    for (micros, said) in [
        (0, "0s"),
        (300, "<1ms"),
        (700, "1ms"),
        (40_000, "40ms"),
        (999_600, "1s"),
        (19_400_000, "19.4s"),
        (20_000_000, "20s"),
        (59_970_000, "1m"),
        (90_000_000, "1m 30s"),
        (3_600_000_000, "1h"),
        (90_061_000_000, "1d 1h 1m 1s"),
    ] {
        assert_eq!(
            duration_text(Duration::from_micros(micros)),
            said,
            "{micros}"
        );
    }
}

#[test]
fn the_fixtures_retry_is_one_job_of_two_attempts() {
    let flow = after(&retried());
    let retries = flow.pressure(moment(30_000)).retries_text();
    assert!(
        retries.starts_with("Retries: 2: attempt 2 of ghost-tape-3.ogg on replica-2, attempt 1")
    );
    assert_eq!(flow.job_count(), 1);
}

#[test]
fn a_job_that_is_worked_on_waits_no_more_though_its_start_was_not_read() {
    let run = tape();
    let warned = run.bunrei(400, "warning", "docproc", 3, "{}");
    for next in [
        run.part(400),
        run.bunrei(400, "output", "docproc", 3, "{}"),
        run.inference(400, 5),
        run.batch(400, 4),
        run.attempt_failed(400, 1),
        run.committed(400, 4),
        run.done(400)[1].clone(),
        run.of_content(400, "ingest.ended", r#","outcome":"failed""#),
        warned,
    ] {
        let unreadable = without(&run.started(300, 1), "type");
        let flow = after(&[run.queued(200), unreadable, next.clone()]);
        assert_eq!(flow.pressure(moment(9_000)).waiting, 0, "{}", next.json);
        assert_eq!(bars(&flow, LaneKind::Queue), [], "{}", next.json);
    }
    let other = run.bunrei(400, "noticed", "bunrei", 3, "{}");
    let flow = after(&[run.queued(200), other]);
    assert_eq!(flow.pressure(moment(9_000)).waiting, 1, "that is no work");
}

#[test]
fn an_attempt_or_a_batch_that_was_let_go_of_counts_once() {
    let run = tape();
    let mut flow = Flow::default();
    for attempt in 2..=71 {
        take(&mut flow, &[run.started(i64::from(attempt), attempt)]);
    }
    assert_eq!(flow.pressure(moment(0)).retries, 70);
    take(&mut flow, &[run.started(2, 2), run.started(3, 3)]);
    assert_eq!(flow.pressure(moment(0)).retries, 70, "heard of again");

    let mut flow = Flow::default();
    let most = u32::try_from(LANE_BARS).unwrap();
    for number in 0..=most {
        take(&mut flow, &[run.batch(i64::from(number), number)]);
    }
    let let_go = |flow: &Flow| {
        let shown = flow.waterfall(flow.shown().unwrap().id, []).unwrap();
        let mut lanes = shown.lanes.iter();
        lanes
            .find(|it| it.kind == LaneKind::BatchCommit)
            .unwrap()
            .let_go
    };
    assert_eq!(let_go(&flow), 1);
    take(&mut flow, &[run.committed(5_000, 0)]);
    assert_eq!(let_go(&flow), 1);
}

#[test]
fn an_item_that_was_let_go_of_leaves_its_name_only_with_its_jobs() {
    let run = |number: u32| Run::new(number, &format!("{number}.pdf"), 0);
    let gone = |number: u32| {
        let item = run(number).item();
        let data = format!(r#"{{"id":"{item}"}}"#);
        run(number).mikoshi(5, "item.deleted", &item, &data)
    };
    let first = run(0);
    let mut flow = after(&[first.committed(0, 1)]);
    let most = u32::try_from(KEPT_ITEMS).unwrap();
    for number in 0..=most {
        take(&mut flow, &[run(number).made(1)]);
    }
    let mut about = |passed: Passed| {
        let signal = Signal::read(&passed.json).unwrap();
        take(&mut flow, &[passed]);
        flow.file_of(&signal).map(str::to_owned)
    };
    assert_eq!(about(gone(0)), None, "the oldest went");
    assert_eq!(about(gone(1)).as_deref(), Some("1.pdf"));
    assert_eq!(about(first.committed(9, 2)).as_deref(), Some("0.pdf"));
}

#[test]
fn too_many_bars_let_go_of_whole_jobs() {
    let each = i64::try_from(LANE_BARS).unwrap();
    // An answer of a model has a bar in two lanes.
    let whole = u32::try_from(KEPT_BARS / (2 * LANE_BARS)).unwrap();
    let mut flow = Flow::default();
    for number in 0..=whole {
        let run = Run::new(number, "a", i64::from(number));
        let calls: Vec<Passed> = (0..each).map(|ms| run.inference(ms, 1)).collect();
        assert_eq!(flow.jobs_let_go(), 0, "before job {number}");
        take(&mut flow, &calls);
    }
    assert_eq!(flow.jobs_let_go(), 1);
    assert_eq!(
        flow.jobs_let_go_text().unwrap(),
        "1 more job is no longer kept"
    );
    assert_eq!(flow.job_count(), usize::try_from(whole).unwrap());
    let oldest = flow.jobs().last().unwrap();
    assert_eq!(oldest.start, moment(1), "the one not heard of for longest");
}

#[test]
fn what_is_missing_of_a_job_is_said() {
    let run = tape();
    let summary_of = |events: &[Passed]| summary(&after(events), LaneKind::Queue);
    let unread = "its start wasn't read";
    assert_eq!(summary_of(&[run.queued(0), run.part(5)]), unread);
    assert_eq!(summary_of(&[run.queued(0)]), "");
    assert_eq!(summary_of(&[run.queued(0), run.started(5, 1)]), "");
    let cancelled = run.bunrei(5, "cancelled", "bunrei", 2, "{}");
    assert_eq!(summary_of(&[run.queued(0), cancelled]), "", "it had none");
    let mut flow = after(&[run.queued(0)]);
    assert!(!flow.shown().unwrap().is_from_its_middle);
    flow.miss();
    assert_eq!(
        summary(&flow, LaneKind::Queue),
        "not known since a gap in the reading"
    );
    assert!(after(&[run.part(5)]).shown().unwrap().is_from_its_middle);
}

#[test]
fn a_row_of_the_log_says_which_file_it_is_about_and_that_its_data_is_too_long() {
    let run = tape();
    let long = format!(r#"{{"a":"{}"}}"#, "a".repeat(DATA_BYTES));
    let long = run.bunrei(1, "batch", "docinfer", 1, &long);
    let events = [
        run.part(0),
        run.queued(0),
        long,
        without(&run.queued(2), "subject"),
    ];
    let told = |events: &[Passed]| -> Vec<(Option<String>, String)> {
        let flow = after(events);
        let each = flow.log().iter().map(|it| it.event.as_ref().unwrap());
        let each = each.map(|it| {
            (
                flow.subject_of(it).map(Into::into),
                it.data.text().into_owned(),
            )
        });
        each.collect()
    };
    let job = run.job();
    let rows = told(&events);
    let both = Some(format!("ghost-tape-3.ogg \u{b7} {job}"));
    assert_eq!(
        rows[0],
        (both.clone(), r#"{"outcome":"prepared"}"#.to_owned())
    );
    let bytes = DATA_BYTES + 8;
    let said = format!("The data is too long to be kept here: {bytes} bytes");
    assert_eq!(rows[2], (both, said));
    assert_eq!(rows[3].0.as_deref(), Some(TAPE));
    assert_eq!(told(&events[..1])[0].0, Some(job));
    let none = after(&[]);
    assert_eq!(none.jobs_let_go_text(), None);
}

mod stress {
    use std::time::Instant;

    use super::*;

    /// What a frame asks, of as many jobs as are kept, one of them with every lane full that has many bars. It has neither as
    /// many bars in all nor as many items as are kept: nothing a frame asks walks those.
    #[test]
    #[ignore = "a measure, in release"]
    fn a_frame_with_full_lanes_and_as_many_jobs_as_are_kept_asks_in_well_under_its_time() {
        let mut flow = Flow::default();
        for number in 0..u32::try_from(KEPT_JOBS).unwrap() {
            let run = Run::new(number, &format!("{number}"), i64::from(number));
            take(&mut flow, &[run.queued(0), run.started(5, 2)]);
        }
        let run = Run::new(5_000, TAPE, 90_000);
        let many = i64::try_from(LANE_BARS).unwrap();
        for ms in 0..many {
            let number = u32::try_from(ms).unwrap();
            take(
                &mut flow,
                &[
                    run.inference(ms, 1),
                    run.batch(ms, number),
                    run.committed(ms + 9, number),
                ],
            );
        }
        let now = moment(100_000);
        let began = Instant::now();
        for _ in 0..100 {
            let shown = flow.shown().unwrap();
            let lanes = flow.waterfall(shown.id, []).unwrap();
            let axis = lanes.axis(now);
            let bars = lanes.lanes.iter().flat_map(|lane| lane.bars());
            let drawn = bars.map(|bar| axis.span(&bar).1).sum::<f64>();
            std::hint::black_box((drawn, flow.pressure(now), flow.jobs().take(20).count()));
        }
        let each = began.elapsed() / 100;
        println!("a frame's questions: {each:?}");
        assert!(each < Duration::from_millis(2), "{each:?}");
    }

    /// The most that comes at once, 4096 events in a frame.
    #[test]
    #[ignore = "a measure, in release"]
    fn a_frame_full_of_events_is_taken_in_its_time() {
        let run = tape();
        let events: Vec<Passed> = (0..4_096).map(|ms| run.batch(ms, 1)).collect();
        let mut flow = Flow::default();
        let began = Instant::now();
        take(&mut flow, &events);
        println!("4096 events read and taken: {:?}", began.elapsed());
        assert!(began.elapsed() < Duration::from_millis(100));
    }
}

/// Its own event and the one of the whole ingest say it. What says otherwise after it counts instead.
#[test]
fn a_job_that_was_cancelled_says_so_beside_its_name() {
    let run = tape();
    let cancelled = || run.bunrei(700, "cancelled", "bunrei", 2, "{}");
    let ended = |ms, data: &str| run.of_content(ms, "ingest.ended", data);
    let done = run.bunrei(900, "completed", "bunrei", 3, "{}");
    let lines = [
        (vec![run.started(500, 1)], TAPE.to_owned()),
        (vec![cancelled()], format!("Cancelled: {TAPE}")),
        (
            vec![ended(700, r#","outcome":"cancelled""#)],
            format!("Cancelled: {TAPE}"),
        ),
        (
            vec![cancelled(), ended(750, "")],
            format!("Cancelled: {TAPE}"),
        ),
        (vec![cancelled(), done], TAPE.to_owned()),
        (vec![ended(700, r#","outcome":"failed""#)], TAPE.to_owned()),
    ];
    for (then, line) in lines {
        let mut events = vec![run.made(100), run.queued(200)];
        events.extend(then);
        let flow = after(&events);
        assert_eq!(flow.shown().unwrap().line(), line);
        assert_eq!(names(&flow), [TAPE], "a list names it as before");
    }
}
