//! An item's stages, from the events the service keeps of its ingest.

use crate::support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::support::{PDF, Service, pdf};
use mikoshi_domain::events::{Events, Heard};
use mikoshi_domain::items::IngestState;
use mikoshi_domain::signals::{Flow, Signal};
use mikoshi_domain::stages::{Progress, Stage, Stages, Standing, Step};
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

/// The stages after `events`, without a service to send them, for a test of very many.
fn taken(events: &[Told]) -> Stages {
    let mut stages = Stages::default();
    steps(events).into_iter().for_each(|it| stages.take(it));
    stages
}

fn steps(events: &[Told]) -> Vec<Progress> {
    let step = |told: &Told| {
        let reason = |it: &str| Some(it.to_owned());
        let (job, step) = match *told {
            Told::Created => (None, Step::Uploaded),
            Told::Queued(job) => (Some(job), Step::Queued),
            Told::Started(job, attempt) => {
                let (attempt, replica) = (Some(attempt), reason("replica"));
                (Some(job), Step::Started { attempt, replica })
            }
            Told::AttemptFailed(job, _, why) => (Some(job), Step::AttemptFailed(reason(why))),
            Told::Completed(job) => (Some(job), Step::Completed),
            Told::Failed(job, why) => (Some(job), Step::Failed(reason(why))),
            Told::Batch(job, number) => (Some(job), Step::Committed(number.into())),
            Told::Ingested(job) => (Some(job), Step::Ingested),
            Told::Ended(job, outcome, why) => {
                let outcome = IngestState::from(outcome.to_owned());
                let reason = why.and_then(reason);
                (job, Step::Ended { outcome, reason })
            }
            Told::Retried => (None, Step::Retried),
        };
        Progress {
            time: "2026-12-19T16:03:00Z".parse().ok(),
            job: job.map(str::to_owned),
            step,
        }
    };
    events.iter().map(step).collect()
}

/// How each stage stands, in a letter: pending, active, complete, failed, or unknown.
fn letters(stages: &Stages) -> String {
    letters_of(&going(stages))
}

fn letters_of(stages: &[Stage; 5]) -> String {
    let letter = |standing| match standing {
        Standing::Pending => 'p',
        Standing::Active => 'a',
        Standing::Complete => 'c',
        Standing::Failed => 'f',
        Standing::Cancelled => 'x',
        Standing::Unknown => 'u',
        Standing::Partly => 'o',
    };
    stages.iter().map(|it| letter(it.standing)).collect()
}

/// The stages of an ingest that was read as one that goes on.
fn going(stages: &Stages) -> [Stage; 5] {
    stages.each(&IngestState::Running)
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
        (&[], "ppppp", IngestState::Pending),
        (&[Created], "cpppp", IngestState::Pending),
        (&[Queued(J1)], "ccppp", IngestState::Pending),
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
            IngestState::Pending,
        ),
        (
            &[Started(J1, 1), Completed(J1)],
            "cccap",
            IngestState::Running,
        ),
        (
            &[Started(J1, 1), Completed(J1), Ingested(J1)],
            "ccccc",
            IngestState::Pending,
        ),
        (&[Ingested(J1)], "ccccc", IngestState::Pending),
        (&failed, "ccfof", IngestState::Pending),
        (
            &[Ended(None, "failed", None)],
            "ccfof",
            IngestState::Pending,
        ),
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
        assert_eq!(stages.lifted(&IngestState::Pending), state, "{events:?}");
        assert_eq!(stages.is_over(), !expected.ends_with('p'), "{events:?}");
    }
}

/// A retry follows the same job on, or another. Bunrei's events come by a stream of their own, so one of the old job can
/// come after the retry, and their times are of another clock. What tells which job goes on is the next event of
/// Mikoshi's own, or another job's `queued`.
#[test]
fn after_a_retry_the_old_jobs_events_count_once_it_is_known_to_go_on() {
    use Told::{Batch, Completed, Ended, Failed, Ingested, Queued, Retried, Started};
    let ended = [
        Queued(J1),
        Started(J1, 1),
        Ended(Some(J1), "failed", Some("no space")),
        Retried,
    ];
    let cases: [(&[Told], &str); 9] = [
        (&[Completed(J1)], "ppppp"),
        (&[Failed(J1, "late")], "ppppp"),
        (&[Started(J1, 2), Completed(J1), Queued(J2)], "ccppp"),
        (&[Completed(J1), Queued(J2), Started(J2, 1)], "ccaap"),
        (&[Completed(J1), Ingested(J2)], "ccccc"),
        // The same job goes on.
        (&[Ingested(J1)], "ccccc"),
        (&[Started(J1, 2), Batch(J1, 3)], "ccaap"),
        (&[Started(J1, 2), Batch(J1, 3), Completed(J1)], "cccap"),
        (&[Completed(J1), Ended(Some(J1), "failed", None)], "cccuf"),
    ];
    for (events, expected) in cases {
        let events = [&ended[..], events].concat();
        for apart in [-5, 0, 5] {
            let sent = told(PDF, &events).into_iter().enumerate();
            let sent = sent.map(|(index, event)| {
                let is_theirs = event.contains(r#""type":"bunrei"#);
                let second = 20 + i32::try_from(index).unwrap() + if is_theirs { apart } else { 0 };
                let time = |second: i32| format!("16:03:{second:02}Z");
                event.replace(&time(index.try_into().unwrap()), &time(second))
            });
            let stages = after_sent(sent.collect());
            assert_eq!(letters(&stages), expected, "{events:?}, {apart} s apart");
            assert_eq!(stages.is_over(), !expected.ends_with('p'), "{events:?}");
        }
    }
}

/// Where the ingest had no job before the retry, there is none that could go on, so the first that is told of is the new
/// one. So is one after a submission that was refused twice.
#[test]
fn after_a_retry_with_no_job_before_it_the_new_job_counts_at_once() {
    use Told::{Completed, Created, Ended, Queued, Retried, Started};
    let refused = [Created, Ended(None, "failed", Some("too large")), Retried];
    for before in [refused.to_vec(), [&refused[..], &refused[1..]].concat()] {
        let cases: [(&[Told], &str); 4] = [
            (&[], "cpppp"),
            (&[Queued(J2)], "ccppp"),
            (&[Queued(J2), Started(J2, 1)], "ccaap"),
            (&[Queued(J2), Started(J2, 1), Completed(J2)], "cccap"),
        ];
        for (events, expected) in cases {
            let stages = after(&[&before[..], events].concat());
            assert_eq!(letters(&stages), expected, "{events:?}");
        }
    }
}

/// The events come from the oldest on each time a file opens, so while they come they tell of a run that is long over, or
/// that another followed. Only the read says how it ended.
#[test]
fn what_happened_before_the_item_was_read_does_not_change_how_it_stands() {
    use Told::{Batch, Ended, Queued, Retried, Started};
    let run = [Queued(J1), Started(J1, 1), Batch(J1, 1)];
    let failed = [&run[..], &[Ended(Some(J1), "failed", None), Retried]].concat();
    let again = [Queued(J2), Started(J2, 1), Ended(Some(J2), "failed", None)];
    let all = [&failed[..], &again].concat();
    for count in 0..=all.len() {
        let stages = after(&all[..count]);
        for read in [
            IngestState::Completed,
            IngestState::Failed,
            IngestState::Incomplete,
            IngestState::Cancelled,
            IngestState::Running,
        ] {
            let now = stages.lifted(&read);
            assert_eq!(now, read, "after {:?}", &all[..count]);
        }
    }
}

/// The service names the job in each of these: only an ingest that was refused, or whose content went, ends without one.
#[test]
fn a_step_of_no_job_is_not_taken_for_the_run_that_goes_on() {
    let mut run = Stages::default();
    let take = |stages: &mut Stages, job: Option<&str>, step| {
        stages.take(Progress {
            time: None,
            job: job.map(str::to_owned),
            step,
        });
    };
    let started = Step::Started {
        attempt: Some(1),
        replica: None,
    };
    take(&mut run, Some(J1), started.clone());
    for step in [
        Step::Queued,
        started,
        Step::AttemptFailed(None),
        Step::Completed,
        Step::Failed(None),
        Step::Cancelled,
        Step::Committed(1),
        Step::Ingested,
    ] {
        let mut stages = run.clone();
        take(&mut stages, None, step.clone());
        assert_eq!(stages, run, "{step:?}");
    }
    let outcome = IngestState::Failed;
    take(
        &mut run,
        None,
        Step::Ended {
            outcome,
            reason: None,
        },
    );
    assert!(run.is_over());
}

#[test]
fn they_tell_the_attempt_its_machine_the_batches_and_why_it_failed() {
    use Told::{AttemptFailed, Batch, Created, Ended, Failed, Queued, Started};
    let mut events = vec![
        Created,
        Queued(J1),
        Started(J1, 1),
        AttemptFailed(J1, 1, "lost"),
        Started(J1, 2),
    ];
    let [.., processing, _, _] = going(&after(&events));
    assert_eq!(processing.attempt, Some(2));
    assert_eq!(processing.note.as_deref(), Some("replica-2"));
    assert_eq!(processing.reason.as_deref(), Some("lost"));
    assert!(processing.began.is_some() && processing.ended.is_none());

    events.extend([Batch(J1, 0), Batch(J1, 1), Batch(J1, 1)]);
    let [.., batches, _] = going(&after(&events));
    assert_eq!(batches.note.as_deref(), Some("2 batches committed"));

    events.extend([
        Failed(J1, "out of tries"),
        Ended(Some(J1), "incomplete", None),
    ]);
    let [.., processing, batches, ingested] = going(&after(&events));
    assert_eq!(processing.reason.as_deref(), Some("out of tries"));
    let batches = (batches.standing, batches.note.as_deref());
    assert_eq!(batches, (Standing::Partly, Some("2 batches committed")));
    assert_eq!(ingested.reason, None, "nobody says why");
    let [.., nothing, _, _] = going(&after(&[]));
    assert_eq!(nothing.note.as_deref(), Some("No replica yet"));
}

/// Why it failed is said by the job, by the end of the ingest, or by both. It is said once, with the first of the steps that failed,
/// and a reason with nothing in it is none.
#[test]
fn why_it_failed_is_said_once_by_whoever_says_it() {
    let own = |why: &str| Some(why.to_owned());
    let failed = |why| Step::Failed(own(why));
    let ended = |reason| {
        let outcome = IngestState::Failed;
        Step::Ended { outcome, reason }
    };
    let (model, space) = (Some("no model"), Some("no space"));
    let cases = [
        (
            vec![failed("no model"), ended(own("no model"))],
            [model, None],
        ),
        (vec![failed("no model"), ended(None)], [model, None]),
        (vec![failed("no model")], [model, None]),
        (vec![failed("\n"), ended(own("no space"))], [space, None]),
        (
            vec![failed("no model"), ended(own("no space"))],
            [model, space],
        ),
        (vec![failed(" "), ended(own("\n"))], [None, None]),
        (vec![Step::Completed, ended(own("no space"))], [None, space]),
        (vec![ended(own("no space"))], [space, None]),
        // The service ends the ingest, and has the job stopped for that.
        (vec![ended(own("no space")), Step::Cancelled], [space, None]),
        (vec![Step::Cancelled, ended(None)], [None, None]),
    ];
    for (steps, expected) in cases {
        let mut stages = Stages::default();
        for step in [Step::Queued].iter().chain(&steps) {
            stages.take(Progress {
                time: None,
                job: own(J1),
                step: step.clone(),
            });
        }
        let each = stages.each(&IngestState::Failed);
        let [_, _, processing, _, ingested] = &each;
        let said = [processing, ingested].map(|it| it.reason.as_deref());
        assert_eq!(said, expected, "{steps:?}");
    }
}

/// Somebody had it stopped, which is no failure, unless the service had: that ends the ingest as failed first, and says why.
#[test]
fn what_was_cancelled_is_not_said_to_have_failed() {
    let ended = |outcome: &IngestState| Step::Ended {
        outcome: outcome.clone(),
        reason: None,
    };
    let (stopped, failed) = (IngestState::Cancelled, IngestState::Failed);
    for (steps, read, expected) in [
        (vec![Step::Cancelled, ended(&stopped)], &stopped, "ccxux"),
        (vec![ended(&stopped)], &stopped, "ccxux"),
        (vec![Step::Cancelled], &stopped, "ccxuu"),
        (vec![Step::Cancelled], &IngestState::Running, "ccxpp"),
        (vec![ended(&failed), Step::Cancelled], &failed, "ccfuf"),
        (vec![Step::Cancelled], &failed, "ccfuu"),
    ] {
        let mut stages = Stages::default();
        for step in [Step::Queued].iter().chain(&steps) {
            stages.take(Progress {
                time: None,
                job: Some(J1.to_owned()),
                step: step.clone(),
            });
        }
        assert_eq!(
            letters_of(&stages.each(read)),
            expected,
            "{steps:?}, {read:?}"
        );
    }
}

/// Bunrei's clock is another than the service's, by any time. What a step took is what one of them says.
#[test]
fn what_a_step_took_is_by_one_clock() {
    use Told::{Batch, Completed, Ended, Failed, Ingested, Queued, Started};
    let begun = [Queued(J1), Started(J1, 1), Batch(J1, 1)];
    // How the job ended, and then the ingest; and whether how long is known of the job's work and of the batches.
    let cases: [(&[Told], [bool; 2]); 5] = [
        (&[Completed(J1), Ingested(J1)], [true, true]),
        (&[Ingested(J1)], [false, false]),
        (
            &[Failed(J1, "no model"), Ended(Some(J1), "failed", None)],
            [true, false],
        ),
        (&[Ended(Some(J1), "failed", None)], [false, false]),
        (
            &[Completed(J1), Ended(Some(J1), "failed", None)],
            [true, false],
        ),
    ];
    for (ends, is_known) in cases {
        let events = [&begun[..], ends].concat();
        let read = match ends.last() {
            Some(Ingested(_)) => IngestState::Completed,
            _ => IngestState::Failed,
        };
        let took = |apart: i32| {
            let sent = told(PDF, &events).into_iter().enumerate();
            let sent = sent.map(|(index, event)| {
                let is_theirs = event.contains(r#""type":"bunrei"#);
                let second = i32::try_from(index).unwrap();
                let there = 20 + second + if is_theirs { apart } else { 0 };
                let time = |second: i32| format!("16:03:{second:02}Z");
                event.replace(&time(second), &time(there))
            });
            let [.., processing, batches, _] = after_sent(sent.collect()).each(&read);
            [processing, batches].map(|it| Some(it.ended?.since(it.began?)))
        };
        let expected = took(0);
        assert_eq!(expected.map(|it| it.is_some()), is_known, "{events:?}");
        for apart in [-9, 9] {
            assert_eq!(took(apart), expected, "{events:?}, {apart} s apart");
        }
    }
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

        let stages = going(&after_sent(sent));
        assert_eq!(stages[2].standing, Standing::Active, "{odd}");
        assert_eq!(stages[2].attempt, attempt);
        assert_eq!(stages[2].note.as_deref(), Some("replica-7"));
        assert_eq!(
            stages[3].note.as_deref(),
            Some("At least 1 batch committed")
        );
    }
}

/// The kinds of event of one run, in their order, and all that can be left of them.
fn subsets(run: &[Told]) -> impl Iterator<Item = Vec<Told>> + '_ {
    (0..1_u32 << run.len()).map(|left| {
        let kept = run.iter().enumerate();
        let kept = kept.filter(|(at, _)| left & (1 << at) != 0);
        kept.map(|(_, told)| *told).collect()
    })
}

/// The read says how it ended, and none of the events that are left says otherwise.
#[test]
fn whichever_events_are_left_of_an_ingest_that_is_over_no_stage_waits_or_goes_on() {
    use Told::{
        AttemptFailed, Batch, Completed, Created, Ended, Failed, Ingested, Queued, Started,
    };
    let begun = [
        Created,
        Queued(J1),
        Started(J1, 1),
        AttemptFailed(J1, 1, "lost"),
    ];
    let begun = [&begun[..], &[Started(J1, 2), Batch(J1, 1), Batch(J1, 2)]].concat();
    let complete = [&begun[..], &[Completed(J1), Ingested(J1)]].concat();
    let fails = |outcome| {
        let ends = [
            Failed(J1, "no model"),
            Ended(Some(J1), outcome, Some("no model")),
        ];
        [&begun[..], &ends].concat()
    };
    let cases = [
        (IngestState::Completed, complete.clone()),
        (IngestState::Failed, fails("failed")),
        (IngestState::Incomplete, fails("incomplete")),
        (IngestState::Cancelled, fails("cancelled")),
        // What is left is of a run before, which ended in another way.
        (IngestState::Completed, fails("failed")),
        (IngestState::Failed, complete),
    ];
    for (read, run) in &cases {
        for left in subsets(run) {
            let stages = taken(&left);
            let each = stages.each(read);
            let letters = letters_of(&each);
            let what = format!("{read:?} after {left:?}: {letters}");
            assert!(!letters.contains(['p', 'a']), "{what}");
            if *read == IngestState::Completed {
                assert_eq!(letters, "ccccc", "{what}");
            }
            let is_left = |it: fn(&Told) -> bool| left.iter().any(it);
            let fails = is_left(|it| matches!(it, Failed(..) | Ended(..)));
            assert!(
                fails || !letters.contains('f'),
                "nothing says which failed: {what}"
            );
            assert_ne!(each[2].note.as_deref(), Some("No replica yet"), "{what}");
        }
    }
}

/// Of one that goes on, the events are the ones that tell.
#[test]
fn whichever_events_are_left_of_an_ingest_that_runs_it_is_not_said_to_be_over() {
    use Told::{Batch, Created, Queued, Retried, Started};
    let first = [
        Created,
        Queued(J1),
        Started(J1, 1),
        Batch(J1, 1),
        Batch(J1, 2),
    ];
    let again = [
        Retried,
        Queued(J2),
        Started(J2, 1),
        Batch(J2, 1),
        Batch(J2, 2),
    ];
    for run in [first, again] {
        for left in subsets(&run) {
            let each = going(&taken(&left));
            let letters = letters_of(&each);
            let what = format!("{left:?}: {letters}");
            assert!(
                letters.ends_with('p') && !letters.contains(['f', 'u']),
                "{what}"
            );
        }
    }
}

/// What can be left of a run: each of the two streams keeps its last events, and lets go of the first. They keep them for
/// times of their own.
fn kept(run: &[Told]) -> impl Iterator<Item = Vec<Told>> + '_ {
    let is_own = |told: &Told| {
        use Told::{Batch, Created, Ended, Ingested, Retried};
        matches!(
            told,
            Created | Batch(..) | Ingested(_) | Ended(..) | Retried
        )
    };
    let cuts = (0..=run.len()).flat_map(|own| (0..=run.len()).map(move |theirs| (own, theirs)));
    cuts.map(move |(own, theirs)| {
        let all = run.iter().enumerate();
        let left = all.filter(|(at, told)| *at >= if is_own(told) { own } else { theirs });
        left.map(|(_, told)| *told).collect()
    })
}

/// Ingests as they went, from the first event on, with how many batches the last job of each committed in all.
fn ingests() -> Vec<(IngestState, Vec<Told>, usize)> {
    use IngestState::{Completed as Complete, Failed as Lost};
    use Told::{Batch, Completed, Created, Ended, Failed, Ingested, Queued, Retried, Started};
    let failed = |job| Ended(Some(job), "failed", Some("no space"));
    let refused = Ended(None, "failed", Some("too large"));
    let begun = [Queued(J1), Started(J1, 1), Batch(J1, 4), Batch(J1, 7)];
    let ended = [Completed(J1), Ingested(J1)];
    let again = [
        Created,
        Queued(J1),
        Started(J1, 1),
        Batch(J1, 4),
        failed(J1),
        Retried,
    ];
    vec![
        (Complete, [&[Created], &begun[..], &ended].concat(), 2),
        // The item was made over content that was there, after its ingest or while that ran.
        (Complete, [&begun[..], &ended, &[Created]].concat(), 2),
        (
            Complete,
            [&begun[..3], &[Created], &begun[3..], &ended].concat(),
            2,
        ),
        // The same job goes on after a retry, and what it committed before it stays.
        (Complete, [&again[..], &[Batch(J1, 7)], &ended].concat(), 2),
        (Complete, [&again[..], &ended].concat(), 1),
        (
            Complete,
            [
                &again[..],
                &[Batch(J1, 7), failed(J1), Retried, Batch(J1, 9)],
                &ended,
            ]
            .concat(),
            3,
        ),
        // Another job commits all of them again.
        (
            Complete,
            [
                &again[..],
                &[Queued(J2), Started(J2, 1), Batch(J2, 4), Batch(J2, 7)],
                &[Completed(J2), Ingested(J2)],
            ]
            .concat(),
            2,
        ),
        (
            Lost,
            [
                &again[..],
                &[Queued(J2), Failed(J2, "no model"), failed(J2)],
            ]
            .concat(),
            0,
        ),
        (
            Lost,
            vec![
                Created,
                Queued(J1),
                Started(J1, 1),
                Failed(J1, "no model"),
                failed(J1),
            ],
            0,
        ),
        (
            Lost,
            vec![Queued(J1), Failed(J1, "no model"), failed(J1), Created],
            0,
        ),
        (Lost, vec![Created, refused], 0),
        (Lost, vec![Created, refused, Retried, refused], 0),
    ]
}

/// The service keeps its own events for a week, and Bunrei's of the job for longer. What is said of the batches is held
/// against what the whole ingest did, and never against what the events that are left seem to say.
#[test]
fn whatever_is_left_the_batches_are_never_told_as_fewer_than_there_were() {
    for (read, run, batches) in ingests() {
        let whole = taken(&run).each(&read)[3].note.clone();
        // Nothing can have gone before the item's making where that is the first of all.
        if matches!(run[0], Told::Created) {
            let words = whole.as_deref().unwrap_or_default().split(' ').next();
            let expected = [batches.to_string(), "No".to_owned()];
            assert_eq!(
                words,
                Some(&*expected[usize::from(batches == 0)]),
                "{run:?}"
            );
        }
        for left in kept(&run) {
            let each = taken(&left).each(&read);
            let what = format!(
                "{batches} in {run:?}, of which {left:?} is left: {:?}",
                each[3]
            );
            let is_end_left = left
                .iter()
                .any(|it| matches!(it, Told::Ingested(_) | Told::Ended(..)));
            let words: Vec<&str> = each[3]
                .note
                .as_deref()
                .unwrap_or_default()
                .split(' ')
                .collect();
            match words[..] {
                [""] => assert!(each[3].is_unkept, "it is silent: {what}"),
                ["No", ..] => assert!(batches == 0 && is_end_left, "{what}"),
                ["At", "least", count, ..] => {
                    let count: usize = count.parse().unwrap();
                    assert!(count > 0 && count <= batches, "{what}");
                }
                [count, ..] => assert_eq!(count, batches.to_string(), "{what}"),
                [] => unreachable!(),
            }
            // Nothing that is gone is left out without a word. One that was refused has no job, and lacks none.
            let is_all =
                left.len() == run.len() || matches!(run.last(), Some(Told::Ended(None, ..)));
            for stage in &each {
                let is_told = stage.ended.or(stage.began).is_some() || stage.note.is_some();
                assert!(is_told || stage.is_unkept || is_all, "{what}: {stage:?}");
            }
        }
    }
}

/// While it runs, nobody says that there are none, and a count says that there may have been more unless it is of all.
#[test]
fn the_batches_of_an_ingest_that_runs_are_counted_as_the_whole_only_where_it_is() {
    for (_, run, _) in ingests() {
        for ends in 0..run.len() {
            let so_far = &run[..ends];
            let done = |job| {
                let own = so_far
                    .iter()
                    .filter(|it| matches!(it, Told::Batch(own, _) if *own == job));
                own.count()
            };
            let batches = if so_far.iter().any(|it| matches!(it, Told::Queued(J2))) {
                done(J2)
            } else {
                done(J1)
            };
            for left in kept(so_far) {
                let stage = &going(&taken(&left))[3];
                let what = format!("{batches} in {so_far:?}, of which {left:?} is left: {stage:?}");
                let Some(note) = &stage.note else { continue };
                let is_end_left = left
                    .iter()
                    .any(|it| matches!(it, Told::Ingested(_) | Told::Ended(..)));
                match note.split(' ').collect::<Vec<_>>()[..] {
                    ["No", ..] => assert!(batches == 0 && is_end_left, "{what}"),
                    ["At", "least", count, ..] => {
                        assert!(count.parse::<usize>().unwrap() <= batches, "{what}");
                    }
                    [count, ..] => assert_eq!(count, batches.to_string(), "{what}"),
                    [] => unreachable!(),
                }
            }
        }
    }
}

/// An item that was made this week over content that was ingested long ago: Bunrei's events of the job, and its own making.
#[test]
fn an_item_over_content_that_was_ingested_long_ago_is_not_said_to_have_no_batches() {
    use Told::{Completed, Created, Queued, Started};
    let left = [Queued(J1), Started(J1, 1), Completed(J1), Created];
    let [.., batches, _] = after(&left).each(&IngestState::Completed);
    assert_eq!((batches.note.as_deref(), batches.is_unkept), (None, true));
}

/// The answer to a person's own retry comes, and the event of it, in either order. Where the same job goes on, what it had
/// committed counts whichever was first.
#[test]
fn a_retry_that_is_told_of_twice_keeps_what_its_job_had_committed() {
    use Told::{Batch, Created, Ended, Ingested, Queued};
    let first = [
        Created,
        Queued(J1),
        Batch(J1, 4),
        Ended(Some(J1), "failed", None),
    ];
    for answer_comes_first in [true, false] {
        let mut stages = taken(&first);
        let mut told = [Told::Retried, Ingested(J1)]
            .into_iter()
            .map(|it| steps(&[it]).remove(0));
        if answer_comes_first {
            stages.start_over();
        }
        stages.take(told.next().unwrap());
        if !answer_comes_first {
            stages.start_over();
        }
        stages.take(told.next().unwrap());
        let [.., batches, _] = stages.each(&IngestState::Completed);
        assert_eq!(
            batches.note.as_deref(),
            Some("1 batch committed"),
            "{answer_comes_first}"
        );
    }
}
