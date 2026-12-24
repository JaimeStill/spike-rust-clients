//! An item's stages, from the events the service keeps of its ingest.

use crate::support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::support::{PDF, Service, pdf};
use mikoshi_domain::events::{Events, Heard};
use mikoshi_domain::items::IngestState;
use mikoshi_domain::signals::{Flow, Signal};
use mikoshi_domain::stages::{Stages, Standing, Step};
use mikoshi_fixture::answers::DIGEST;
use mikoshi_fixture::ingest::{J1, J2, Told, told};
use mikoshi_fixture::server::{end, open_events, resumable};
use native_core::events::Reconnect;

/// The stages after `events`, as the service would send them.
fn after(events: &[Told]) -> Stages {
    after_sent(told(PDF, events))
}

fn after_sent(events: Vec<String>) -> Stages {
    let count = events.len();
    let service = Service::handled(move |_, stream| {
        open_events(stream);
        for (index, event) in events.iter().enumerate() {
            resumable(stream, &index.to_string(), event);
        }
        support::wait_for_close(stream);
    });
    let feed = Events::new(service.client()).of_item(pdf(), Reconnect::default());
    let mut feed = feed.unwrap_or_else(|error| panic!("{error}"));
    let mut stages = Stages::default();
    service.wait(async {
        assert_eq!(feed.next().await, Heard::Connected { missed: true });
        for _ in 0..count {
            match feed.next().await {
                Heard::Event(Ok(step)) => stages.take(step),
                other => panic!("{other:?}"),
            }
        }
    });
    let line = service.line();
    assert!(
        line.contains(&format!("item={PDF}")) && !line.contains("start="),
        "{line}"
    );
    stages
}

/// How each stage stands, in a letter: pending, active, complete, or failed.
fn letters(stages: &Stages) -> String {
    let letter = |standing| match standing {
        Standing::Pending => 'p',
        Standing::Active => 'a',
        Standing::Complete => 'c',
        Standing::Failed => 'f',
    };
    stages.each().iter().map(|it| letter(it.standing)).collect()
}

#[test]
fn the_stages_follow_the_ingest() {
    use Told::{Batch, Completed, Created, Ended, Failed, Ingested, Queued, Retried, Started};
    let failed = [
        Created,
        Queued(J1),
        Started(J1, 1),
        Failed(J1, "no model"),
        Ended(Some(J1), "failed", Some("no model")),
    ];
    let cases: [(&[Told], &str, IngestState); 15] = [
        (&[], "ppppp", IngestState::Incomplete),
        (&[Created], "cpppp", IngestState::Incomplete),
        (&[Queued(J1)], "ccppp", IngestState::Incomplete),
        (
            &[Created, Queued(J1), Started(J1, 1)],
            "ccaap",
            IngestState::Running,
        ),
        (
            &[Created, Started(J1, 1), Batch(J1, 0)],
            "ccaap",
            IngestState::Running,
        ),
        (
            &[Queued(J1), Started(J1, 1), Queued(J2)],
            "ccppp",
            IngestState::Incomplete,
        ),
        (
            &[Started(J1, 1), Completed(J1)],
            "cccap",
            IngestState::Running,
        ),
        (
            &[Started(J1, 1), Completed(J1), Ingested(J1)],
            "ccccc",
            IngestState::Completed,
        ),
        (&[Ingested(J1)], "ccccc", IngestState::Completed),
        (&failed, "ccfcf", IngestState::Failed),
        (&[Ended(None, "failed", None)], "ccfcf", IngestState::Failed),
        (
            &[&failed[..], &[Retried]].concat(),
            "cpppp",
            IngestState::Pending,
        ),
        (
            &[&failed[..], &[Retried, Batch(J1, 4)]].concat(),
            "cpppp",
            IngestState::Running,
        ),
        (
            &[&failed[..], &[Retried, Queued(J2), Started(J2, 1)]].concat(),
            "ccaap",
            IngestState::Running,
        ),
        (
            &[
                &failed[..],
                &[Retried, Queued(J2), Started(J1, 9), Failed(J1, "late")],
            ]
            .concat(),
            "ccppp",
            IngestState::Pending,
        ),
    ];
    for (events, expected, state) in cases {
        let stages = after(events);
        assert_eq!(letters(&stages), expected, "{events:?}");
        assert_eq!(stages.ingest(&IngestState::Incomplete), state, "{events:?}");
        assert_eq!(stages.is_over(), !expected.ends_with('p'), "{events:?}");
    }
}

#[test]
fn they_tell_the_attempt_its_machine_the_batches_and_why_it_failed() {
    use Told::{AttemptFailed, Batch, Ended, Failed, Queued, Started};
    let mut events = vec![
        Queued(J1),
        Started(J1, 1),
        AttemptFailed(J1, 1, "lost"),
        Started(J1, 2),
    ];
    let [.., processing, _, _] = after(&events).each();
    assert_eq!(processing.attempt, Some(2));
    assert_eq!(processing.note.as_deref(), Some("replica-2"));
    assert_eq!(processing.reason.as_deref(), Some("lost"));
    assert!(processing.began.is_some() && processing.ended.is_none());

    events.extend([Batch(J1, 0), Batch(J1, 1), Batch(J1, 1)]);
    let [.., batches, _] = after(&events).each();
    assert_eq!(batches.note.as_deref(), Some("2 batches committed"));

    events.extend([
        Failed(J1, "out of tries"),
        Ended(Some(J1), "incomplete", None),
    ]);
    let [.., processing, batches, ingested] = after(&events).each();
    assert_eq!(processing.reason.as_deref(), Some("out of tries"));
    assert_eq!(batches.standing, Standing::Complete);
    assert_eq!(
        ingested.reason.as_deref(),
        Some("The ingest ended incomplete.")
    );
    let [.., nothing, _, _] = after(&[]).each();
    assert_eq!(nothing.note.as_deref(), Some("No replica yet"));
}

/// The place a feed was at can be forgotten. It starts over, and everything comes again, though it came before.
#[test]
fn after_a_break_with_no_place_to_go_on_from_everything_comes_again() {
    let events = told(PDF, &[Told::Created, Told::Queued(J1)]);
    let opened = AtomicUsize::new(0);
    let service = Service::handled(move |request, stream| {
        if request.header("last-event-id").is_some() {
            let (status, body) = support::problem(400, "unknown cursor", "");
            let kind = "urn:standards-lab:problem:unknown-cursor";
            return support::respond(stream, status, &body.replace("about:blank", kind));
        }
        open_events(stream);
        opened.fetch_add(1, Ordering::SeqCst);
        for (index, event) in events.iter().enumerate() {
            resumable(stream, &index.to_string(), event);
        }
        end(stream);
    });
    let quick = Reconnect {
        attempts: 2,
        delay: Duration::from_millis(1),
        longest_delay: Duration::from_millis(5),
    };
    let mut feed = Events::new(service.client()).of_item(pdf(), quick).unwrap();
    let mut steps = Vec::new();
    service.wait(async {
        while steps.len() < 6 {
            match feed.next().await {
                Heard::Event(Ok(told)) => steps.push(Some(told.step)),
                Heard::Connected { missed: true } => steps.push(None),
                _ => {}
            }
        }
    });
    let once = [None, Some(Step::Uploaded), Some(Step::Queued)];
    assert_eq!(steps, [&once[..], &once[..]].concat());
}

#[test]
fn a_step_that_cannot_be_read_is_named() {
    let batch = &told(PDF, &[Told::Batch(J1, 0)])[0];
    let is_unreadable = |event: String| {
        let service = Service::handled(move |_, stream| {
            open_events(stream);
            resumable(stream, "1", &event);
            support::wait_for_close(stream);
        });
        let mut feed = Events::new(service.client())
            .of_item(pdf(), Reconnect::default())
            .unwrap();
        service.wait(async {
            feed.next().await;
            match feed.next().await {
                Heard::Event(Ok(_)) => false,
                Heard::Event(Err(unreadable)) => unreadable.id.is_some(),
                other => panic!("{other:?}"),
            }
        })
    };
    let broken = batch.replace(r#""sequence":0"#, r#""sequence":"x""#);
    assert!(broken.contains(r#":"x""#) && broken.contains(DIGEST));
    assert!(is_unreadable(broken));

    // It would say that the ingest is complete, of a job that nobody knows.
    let done = &told(PDF, &[Told::Ingested(J1)])[0];
    let job = format!(r#""job":"{J1}""#);
    assert!(done.contains(&job));
    for wrong in [r#""job":" ""#, r#""job":7"#, r#""job":["a"]"#] {
        assert!(is_unreadable(done.replace(&job, wrong)), "{wrong}");
    }
    let (envelope, _) = done.split_once(r#","data":"#).unwrap();
    for data in ["", r#","data":null"#, r#","data":"x""#, r#","data":[]"#] {
        assert!(is_unreadable(format!("{envelope}{data}}}")), "{data}");
    }
    for none in [r#""job":null"#, r#""work":1"#] {
        assert!(!is_unreadable(done.replace(&job, none)), "it names none");
    }
}

/// The signal flow reads the same events, by the same reading.
#[test]
fn an_attempt_and_a_batch_with_an_odd_number_are_taken_as_the_signal_flow_takes_them() {
    let events = [Told::Queued(J1), Told::Started(J1, 7), Told::Batch(J1, 4)];
    for (odd, attempt) in [
        ("\"7\"", Some(7)),
        ("-1", None),
        ("1.5", None),
        ("null", None),
    ] {
        let mut sent = told(PDF, &events);
        sent[1] = sent[1].replace(r#""attempt":7"#, &format!(r#""attempt":{odd}"#));
        sent[2] = sent[2].replace(r#""sequence":4"#, r#""sequence":"4""#);
        assert!(sent[1].contains(odd) && sent[2].contains(r#":"4""#));
        let mut flow = Flow::default();
        for json in &sent {
            flow.take(Signal::read(json), "2026-12-19T16:04:00Z".parse().unwrap());
        }
        let pressure = flow.pressure("2026-12-19T16:04:00Z".parse().unwrap());
        assert_eq!(pressure.waiting, 0);
        let retried: Vec<u32> = pressure.latest.iter().map(|it| it.attempt).collect();
        assert_eq!(retried, Vec::from_iter(attempt), "{odd}");

        let stages = after_sent(sent).each();
        assert_eq!(stages[2].standing, Standing::Active, "{odd}");
        assert_eq!(stages[2].attempt, attempt);
        assert_eq!(stages[2].note.as_deref(), Some("replica-7"));
        assert_eq!(stages[3].note.as_deref(), Some("1 batch committed"));
    }
}
