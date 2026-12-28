//! A session while answers stream into it, cut off at every point there is.

use std::collections::BTreeMap;

use crate::support::TOUR;
use crate::support::chat::{
    Kept, agent, answer, before, committed, message, opened, parse, text, told, took, words,
};
use mikoshi_domain::chat::Transcript;
use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::thread::{Thread, Told};
use mikoshi_domain::chat::turn::{Author, Part, SubagentStatus};
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::id::SubagentId;
use mikoshi_fixture::answers::PDF;
use mikoshi_fixture::chat::{
    AGENT, Held, SESSION, answered, asked, called, child, launched, numbered, pending, queued,
    reported, returned, transcript, turn,
};

/// The rules: after a cut at any point, however much further the service came without telling, and whether or
/// not it had noticed by the first read, (1) every word told still shows, (2) no word shows twice, and (3)
/// the turns are the service's own.
#[test]
fn an_answer_cut_off_anywhere_loses_no_word_and_repeats_none() {
    let steps = answer();
    let mut tried = 0;
    for heard in 0..=steps.len() {
        for further in heard..=(heard + 4).min(steps.len()) {
            for has_noticed in [true, false] {
                let case = format!("cut after {heard}, kept {further}, noticed {has_noticed}");
                let mut thread = opened(&before());
                for (update, _) in &steps[..heard] {
                    thread.take(update.clone());
                }
                let kept = match further {
                    0 => before(),
                    further => steps[further - 1].1.clone(),
                };
                thread.cut();
                let check = |thread: &Thread, when: &str| {
                    let words = words(thread);
                    for word in told(&steps[..heard]) {
                        assert!(words.contains_key(&word), "{case}, {when}: {word} is lost");
                    }
                    for (word, count) in words {
                        assert_eq!(count, 1, "{case}, {when}: {word} shows {count} times");
                    }
                };
                check(&thread, "at the cut");
                for (has_noticed, when) in [(has_noticed, "read"), (true, "read again")] {
                    let (read, worker) = kept.read(has_noticed);
                    let turns = read.turns.len();
                    thread.renew(read);
                    if let Some(worker) = worker {
                        thread.fill(worker);
                    }
                    check(&thread, when);
                    assert_eq!(thread.lane(None).unwrap().turns().len(), turns, "{case}");
                    tried += 1;
                }
                assert!(!thread.is_unsettled(), "{case}");
            }
        }
    }
    assert!(tried > 300, "{tried}");
}

#[test]
fn an_answer_that_ends_is_what_a_read_gives() {
    let steps = answer();
    let mut thread = opened(&before());
    for (update, _) in &steps {
        thread.take(update.clone());
    }
    let edition = thread.edition();
    let lane = thread.lane(None).unwrap();
    assert!(lane.arriving().is_empty() && !lane.is_cut());
    assert_eq!(lane.next_seq(), 5);
    let mut read = thread.clone();
    read.renew(steps.last().unwrap().1.read(true).0);
    for (told, kept) in std::iter::zip(lane.turns(), read.lane(None).unwrap().turns()) {
        let (told, kept) = (told.as_ref().unwrap(), kept.as_ref().unwrap());
        assert_eq!((told.seq, &told.parts), (kept.seq, &kept.parts));
    }
    assert_eq!(read.edition(), edition, "nothing has to be read anew");
    let worker = &thread.workers()[0];
    assert!(worker.lane().turns()[0].as_ref().unwrap().has_answer());
}

/// A view that reads what is new of each part, by how much of it it had read.
#[derive(Default)]
struct View {
    edition: u64,
    read: BTreeMap<(Option<SubagentId>, u32, usize), String>,
    bytes: usize,
}

impl View {
    fn look(&mut self, thread: &Thread) {
        if self.edition != thread.edition() {
            self.read.clear();
            self.edition = thread.edition();
        }
        let workers = thread.workers().iter().map(|it| Some(it.subagent().id));
        for agent in workers.chain([None]) {
            let Some(lane) = thread.lane(agent) else {
                panic!("{agent:?} has no side of it");
            };
            let kept = lane.turns().iter().flatten().flat_map(|turn| {
                let parts = turn.parts.iter().flatten().enumerate();
                parts.map(|(index, part)| (turn.seq, index, part))
            });
            let arriving = lane.arriving().iter().enumerate();
            let arriving = arriving.map(|(index, part)| (lane.next_seq(), index, part));
            for (seq, index, part) in kept.chain(arriving) {
                if let Part::Said { text, .. } = part {
                    let read = self.read.entry((agent, seq, index)).or_default();
                    let new = &text[read.len()..];
                    self.bytes += new.len();
                    read.push_str(new);
                    assert_eq!(read, text, "{agent:?} {seq} {index}");
                }
            }
        }
    }
}

#[test]
fn a_view_reads_each_word_that_streams_once() {
    let mut thread = opened(&before());
    let mut view = View::default();
    view.look(&thread);
    for (update, _) in answer() {
        thread.take(update);
        view.look(&thread);
    }
    let said: usize = view.read.values().map(String::len).sum();
    assert_eq!(view.bytes, said);
}

#[test]
fn words_that_were_cut_off_show_until_the_next_answer_starts() {
    let mut thread = opened(&before());
    thread.take(took(None, 1, "ask1"));
    thread.take(text(None, "half a"));
    let edition = thread.edition();
    thread.take(Update::Ended(Ending::Cut(None)));
    assert_ne!(thread.edition(), edition);
    let lane = thread.lane(None).unwrap();
    assert!(lane.is_cut());
    let said = |text: &str| Part::Said {
        refusal: None,
        by: Author::Agent,
        text: text.to_owned(),
        to: None,
    };
    assert_eq!(lane.arriving(), [said("half a")]);
    let mut view = View::default();
    view.look(&thread);
    thread.take(took(None, 1, "ask1"));
    thread.take(text(None, "whole"));
    let lane = thread.lane(None).unwrap();
    assert!(!lane.is_cut());
    assert_eq!(lane.arriving()[1], said("whole"));
    assert_eq!(thread.queued().len(), 2);
    view.look(&thread);
}

/// Nothing that stands over a call goes away while a person may be deciding on it, nor as the last call is decided. Another
/// client's answer can keep a turn meanwhile, and so can the service keep the very turn that was cut off here, after a first
/// read that came too early for that. Then its words show once, in that turn.
#[test]
fn words_that_were_cut_off_stay_over_a_call_that_waits_and_show_once() {
    // What the second turn says, if there is one, how many turns there are, and which calls wait.
    let read = |second: &str, turns: u32, waits: &[u32]| -> Transcript {
        let turns = (1..=turns).map(|seq| match seq {
            2 => turn(seq, &[answered(second)]),
            _ => turn(seq, &[asked("And?"), answered("So.")]),
        });
        // Whose they are isn't known, so they show on the main agent's side.
        let calls = waits.iter();
        let calls = calls.map(|it| pending(&numbered(*it), &format!("c/{it}"), "list", "{}"));
        parse(&transcript(
            SESSION,
            &Held {
                turns: turns.collect(),
                pending: calls.collect(),
                ..Held::default()
            },
        ))
    };
    // What is read after the cut: how many turns, what waits, and whether the cut-off words still show beside the turns.
    type Read = (u32, &'static [u32], bool);
    let other = "Something else.";
    let same = "half a word and the rest";
    let cases: [(&str, &[Read]); 7] = [
        // Another's turn while calls wait. The words are still there once none does, however often it is read.
        (
            other,
            &[
                (1, &[31], true),
                (2, &[32], true),
                (3, &[], true),
                (4, &[], true),
            ],
        ),
        (other, &[(1, &[31], true), (2, &[], true), (2, &[], true)]),
        // The turn that they were of.
        (same, &[(1, &[31], true), (2, &[31], false)]),
        (same, &[(1, &[31], true), (3, &[], false)]),
        (same, &[(2, &[31], false)]),
        // Where nothing waited they go with any turn that is newer.
        (other, &[(1, &[], true), (2, &[31], false)]),
        (other, &[(1, &[31], true), (1, &[], true), (2, &[], false)]),
    ];
    for (second, case) in cases {
        let mut thread = Thread::new(read(second, 1, &[]));
        thread.take(text(None, "half a"));
        thread.take(Update::Ended(Ending::Cut(None)));
        for (at, (turns, waits, stays)) in case.iter().enumerate() {
            let edition = thread.edition();
            thread.renew(read(second, *turns, waits));
            let case = format!("{second}: {case:?}, read {at}");
            let lane = thread.lane(None).unwrap();
            let shows = (lane.is_cut(), !lane.arriving().is_empty());
            assert_eq!(shows, (*stays, *stays), "{case}");
            let kept = lane.turns().iter().flatten().flat_map(|it| &it.parts);
            let all = kept.flatten().chain(lane.arriving());
            let times = all
                .filter(|it| matches!(it, Part::Said { text, .. } if text.starts_with("half a")));
            assert!(times.count() <= 1, "{case}: they show twice");
            assert!(*stays || thread.edition() != edition, "{case}");
        }
        // What is said here next takes their place.
        thread.take(text(None, "New."));
        assert!(!thread.lane(None).unwrap().is_cut());
        assert_eq!(thread.lane(None).unwrap().arriving().len(), 1);
    }
}

#[test]
fn an_update_that_cannot_be_read_costs_its_own_words_until_the_session_is_read() {
    let steps = answer();
    let mut thread = opened(&before());
    for (index, (update, _)) in steps.iter().enumerate() {
        thread.take(match index {
            1 => Update::Unreadable(Unreadable {
                id: Some("text_delta".to_owned()),
                reason: "cut".to_owned(),
            }),
            _ => update.clone(),
        });
    }
    let heard = words(&thread);
    assert!(!heard.contains_key("one") && heard.contains_key("two"));
    let edition = thread.edition();
    thread.renew(steps.last().unwrap().1.read(true).0);
    assert!(words(&thread).contains_key("one"));
    assert_ne!(
        thread.edition(),
        edition,
        "its text changed other than by growing"
    );
}

#[test]
fn a_sub_agent_that_ends_is_told_of_in_the_turn_after_the_one_under_way() {
    let mut thread = opened(&before());
    for (update, _) in answer().into_iter().take(12) {
        thread.take(update);
    }
    thread.take(Update::Finished {
        agent: agent(),
        status: parse("\"finished\""),
        item: None,
    });
    let reports = |parts: &[Part]| {
        let reports = parts.iter().filter(|it| matches!(it, Part::Reported(_)));
        reports.count()
    };
    let lane = |thread: &Thread| thread.lane(None).unwrap().clone();
    assert_eq!(reports(lane(&thread).arriving()), 0);
    assert!(thread.workers()[0].subagent().status.is_ended());
    thread.take(committed(None));
    assert_eq!(reports(lane(&thread).arriving()), 1);
    thread.take(committed(None));
    assert!(lane(&thread).arriving().is_empty());
    assert!(matches!(
        lane(&thread).turns().last(),
        Some(Ok(turn)) if matches!(turn.parts[..], [Ok(Part::Reported(_))])
    ));
}

/// The order is that of a real answer, as it was heard on 2026-12-24: the turn that starts the sub-agent, another of the main
/// agent's, the sub-agent's own and its end, and the turn that has its result.
fn surveyed(status: &str) -> (Thread, Transcript) {
    const START: &str = r#"{"target":"share/tour","instruction":"survey","name":"Survey"}"#;
    let mut thread = opened(&before());
    let started = [
        took(None, 1, "ask1"),
        Update::Called {
            agent: None,
            call: parse(&called("call-1", "start_subagent", START)),
        },
        Update::Started {
            agent: agent(),
            call: parse("\"call-1\""),
            target: parse(&format!("\"{TOUR}\"")),
            name: Some("Survey".to_owned()),
        },
        Update::Returned {
            agent: None,
            call: parse("\"call-1\""),
            output: launched(AGENT, TOUR),
        },
        committed(None),
        text(None, "Wait."),
        committed(None),
        text(Some(agent()), "All "),
        text(Some(agent()), "quiet."),
        committed(Some(agent())),
        Update::Finished {
            agent: agent(),
            status: parse(&format!("\"{status}\"")),
            item: Some(parse(&format!("\"{PDF}\""))),
        },
        text(None, "Done."),
        committed(None),
        Update::Ended(Ending::Done),
    ];
    for update in started {
        thread.take(update);
    }
    let held = Held {
        turns: vec![
            turn(1, &[asked("before"), answered("long ago")]),
            turn(
                2,
                &[
                    asked("ask1"),
                    called("call-1", "start_subagent", START),
                    returned("call-1", &launched(AGENT, TOUR)),
                ],
            ),
            turn(3, &[answered("Wait.")]),
            turn(
                4,
                &[reported(AGENT, TOUR, PDF, "All quiet."), answered("Done.")],
            ),
        ],
        children: vec![child(AGENT, "call-1", TOUR, status)],
        ..Held::default()
    };
    (thread, parse(&transcript(SESSION, &held)))
}

#[test]
fn what_a_sub_agent_came_to_is_the_same_live_and_after_a_read() {
    let (mut thread, read) = surveyed("finished");
    let parts = |thread: &Thread| -> Vec<Part> {
        let turns = thread.lane(None).unwrap().turns().iter().flatten();
        turns
            .flat_map(|turn| &turn.parts)
            .flatten()
            .cloned()
            .collect()
    };
    let (live, edition) = (parts(&thread), thread.edition());
    let reports = live.iter().filter_map(|part| match part {
        Part::Reported(outcome) => outcome.content.as_deref(),
        _ => None,
    });
    assert_eq!(reports.collect::<Vec<_>>(), ["All quiet."]);
    thread.renew(read);
    assert_eq!(parts(&thread), live);
    assert_eq!(thread.edition(), edition, "a view reads nothing again");
}

/// What it said is no answer then, and why it ended comes with the read.
#[test]
fn a_sub_agent_that_failed_is_not_told_to_have_answered() {
    let (thread, _) = surveyed("failed");
    let turns = thread.lane(None).unwrap().turns();
    let last = turns.last().unwrap().as_ref().unwrap();
    assert!(matches!(
        &last.parts[0],
        Ok(Part::Reported(outcome)) if outcome.content.is_none() && outcome.error.is_none()
    ));
}

/// The service says that it runs until the next answer, though nothing does its work (docs/chat.md, "a cut").
#[test]
fn a_sub_agent_whose_answer_was_cut_off_has_stopped_whatever_a_read_says() {
    let status = |thread: &Thread| thread.workers()[0].subagent().status.as_str().to_owned();
    let steps = answer();
    let mut thread = opened(&before());
    for (update, _) in &steps[..6] {
        thread.take(update.clone());
    }
    assert_eq!(status(&thread), "running");
    thread.cut();
    assert_eq!(status(&thread), "stopped");
    let (read, worker) = steps[8].1.read(true);
    thread.renew(read);
    assert_eq!(status(&thread), "stopped", "after a read");
    thread.fill(worker.unwrap());
    assert_eq!(status(&thread), "stopped", "after its own");
    thread.take(steps[4].0.clone());
    assert_eq!(status(&thread), "running", "it was taken on again");
    // One that is only read, another client's answer may be running.
    let (read, _) = steps[8].1.read(true);
    assert_eq!(status(&Thread::new(read)), "running");
}

/// The service has noticed the cut once a read says anything but that it runs. What runs then is another client's answer.
#[test]
fn a_sub_agent_that_another_client_takes_on_after_a_cut_was_noticed_runs() {
    let status = |thread: &Thread| thread.workers()[0].subagent().status.clone();
    let steps = answer();
    let read = |status: &str| {
        let held = Held {
            children: vec![child(AGENT, "call-1", TOUR, status)],
            ..Held::default()
        };
        parse::<Transcript>(&transcript(SESSION, &held))
    };
    let mut thread = opened(&before());
    for (update, _) in &steps[..6] {
        thread.take(update.clone());
    }
    thread.cut();
    thread.renew(read("running"));
    assert_eq!(status(&thread), SubagentStatus::Stopped, "not noticed yet");
    thread.renew(read("stopped"));
    thread.renew(read("running"));
    assert_eq!(status(&thread), SubagentStatus::Running);
}

/// By which the main agent's side says whom it was for, as the answer comes and once it is read.
#[test]
fn a_message_that_the_main_agent_took_is_for_the_sub_agent_live_and_after_a_read() {
    let to = |thread: &Thread| {
        let lane = thread.lane(None).unwrap();
        let kept = lane.turns().iter().flatten().flat_map(|turn| &turn.parts);
        let parts = kept.flatten().chain(lane.arriving());
        let to = parts.filter_map(|part| match part {
            Part::Said {
                by: Author::Person,
                text,
                to,
                ..
            } => Some((text.clone(), *to)),
            _ => None,
        });
        to.collect::<Vec<_>>()
    };
    let child = child(AGENT, "call-1", TOUR, "finished");
    let read = |turns: Vec<String>| {
        let held = Held {
            turns,
            children: vec![child.clone()],
            ..Held::default()
        };
        parse::<Transcript>(&transcript(SESSION, &held))
    };
    let mut thread = Thread::new(read(Vec::new()));
    let late = asked("late").replace(
        r#""role":"user""#,
        &format!(r#""role":"user","to":"{AGENT}""#),
    );
    let expected = [
        ("late".to_owned(), Some(agent())),
        ("next".to_owned(), None),
    ];
    thread.goes_on();
    for update in [
        Update::Redirected {
            agent: agent(),
            status: SubagentStatus::Finished,
        },
        took(None, 1, "late"),
        took(None, 2, "next"),
    ] {
        thread.take(update);
    }
    assert_eq!(to(&thread), expected, "as it streams");
    assert_eq!(thread.passed_on(), [], "no turn has it yet");
    thread.take(committed(None));
    assert_eq!(to(&thread), expected, "as it is kept");
    assert_eq!(thread.passed_on(), [agent()]);
    thread.renew(read(vec![turn(1, &[late, asked("next")])]));
    assert_eq!(to(&thread), expected, "as it is read");
}

/// A read has them by their ids. Two that start at once may be told of in another order.
#[test]
fn sub_agents_stand_in_the_order_that_a_read_has_them() {
    let started = |number| Update::Started {
        agent: parse(&format!("\"{}\"", numbered(number))),
        call: parse("\"call-1\""),
        target: parse(&format!("\"{TOUR}\"")),
        name: Some("Survey".to_owned()),
    };
    let mut thread = opened(&before());
    for number in [72, 71, 73] {
        thread.take(started(number));
    }
    let ids = thread
        .workers()
        .iter()
        .map(|it| it.subagent().id.to_string());
    let ids: Vec<String> = ids.filter(|id| id != AGENT).collect();
    assert_eq!(ids, [71, 72, 73].map(numbered));
}

#[test]
fn a_paused_sub_agent_whose_calls_are_decided_is_queued() {
    let read = |status: &str, decision: &str| {
        let call = pending(&numbered(31), "call-1/c1", "list", "{}");
        let held = Held {
            pending: vec![call.replace(r#""{}"}"#, &format!(r#""{{}}"{decision}}}"#))],
            children: vec![child(AGENT, "call-1", TOUR, status)],
            ..Held::default()
        };
        Thread::new(parse(&transcript(SESSION, &held)))
    };
    let decided = r#","decision":"approve""#;
    assert!(read("paused", decided).is_queued(agent()));
    assert!(!read("paused", "").is_queued(agent()));
    assert!(!read("running", decided).is_queued(agent()));
}

/// The answer that goes on from the decisions starts without a word of the sub-agent, which gets a slot when there is one.
#[test]
fn a_sub_agent_is_queued_from_when_its_calls_are_decided_until_it_goes_on() {
    let held = Held {
        pending: vec![pending(&numbered(31), "call-1/c1", "list", "{}")],
        children: vec![child(AGENT, "call-1", TOUR, "paused")],
        ..Held::default()
    };
    let read = || Thread::new(parse(&transcript(SESSION, &held)));
    let mut thread = read();
    thread.goes_on();
    assert!(thread.is_queued(agent()));
    let started = Update::Started {
        agent: agent(),
        call: parse("\"call-1\""),
        target: parse(&format!("\"{TOUR}\"")),
        name: Some("Survey".to_owned()),
    };
    let paused = Update::Paused {
        agent: agent(),
        calls: Vec::new(),
    };
    thread.take(started);
    assert!(!thread.is_queued(agent()), "it runs");
    thread.take(paused.clone());
    assert!(!thread.is_queued(agent()), "it asks again");
    let mut thread = read();
    thread.goes_on();
    thread.take(paused);
    assert!(!thread.is_queued(agent()), "it asks at once");
}

#[test]
fn a_message_told_to_wait_after_the_answer_took_it_shows_once() {
    let mut thread = opened(&before());
    thread.take(took(None, 9, "late"));
    let waits = queued(&numbered(9), "late");
    thread.wait(parse(&waits), None);
    assert_eq!(words(&thread)["late"], 1);
}

/// The messages wait again, and the words that came show on. Each is where it was said among them.
#[test]
fn a_cut_turn_says_where_each_message_it_had_taken_stood() {
    let kept = Kept {
        main: vec![turn(1, &[asked("before"), answered("long ago")])],
        ..Kept::default()
    };
    let mut thread = opened(&kept);
    thread.take(took(None, 8, "first"));
    thread.take(text(None, "It is"));
    thread.take(took(None, 9, "second"));
    thread.take(text(None, "And so"));
    let stood = |thread: &Thread| thread.lane(None).unwrap().asked().to_vec();
    assert_eq!(stood(&thread), [], "nothing was cut");
    thread.cut();
    let places = [
        (0, numbered(8).parse().unwrap()),
        (1, numbered(9).parse().unwrap()),
    ];
    assert_eq!(stood(&thread), places);
    assert_eq!(thread.lane(None).unwrap().arriving().len(), 2);
    thread.renew(kept.read(true).0);
    assert_eq!(stood(&thread), places, "as long as the words show");
    thread.take(took(None, 8, "first"));
    assert_eq!(stood(&thread), []);
}

/// Both rules of a cut hold together: the message stands over its words while it waits, and once the service has kept
/// their turn after all, it neither waits nor leaves its words behind.
#[test]
fn a_message_over_its_cut_words_goes_with_them_once_the_turn_is_kept() {
    let mut kept = Kept {
        main: vec![turn(1, &[asked("before"), answered("long ago")])],
        ..Kept::default()
    };
    let mut thread = opened(&kept);
    thread.take(took(None, 8, "late"));
    thread.take(text(None, "It is"));
    thread.cut();
    thread.renew(kept.read(true).0);
    let lane = |thread: &Thread| thread.lane(None).unwrap().clone();
    let id = numbered(8).parse().unwrap();
    assert_eq!(lane(&thread).asked(), [(0, id)]);
    let waits = thread.queued()[0].as_ref().unwrap();
    assert_eq!(waits.message.id, id);
    let turn = turn(2, &[asked("late"), answered("It is so.")]);
    kept.main.push(turn);
    thread.renew(kept.read(true).0);
    assert_eq!(words(&thread)["late"], 1);
    assert!(thread.queued().is_empty() && !thread.is_unsettled());
    let lane = lane(&thread);
    assert!(lane.asked().is_empty() && lane.arriving().is_empty() && !lane.is_cut());
}

/// The turns are counted here while an answer streams, so what comes after a cut takes the number that the service gave
/// to the turn it kept after all.
#[test]
fn a_message_kept_after_a_cut_waits_no_more_whatever_was_said_before_the_next_read() {
    let first = turn(1, &[asked("before"), answered("long ago")]);
    let mut kept = Kept {
        main: vec![first],
        ..Kept::default()
    };
    let mut thread = opened(&kept);
    thread.take(took(None, 8, "late"));
    thread.cut();
    thread.take(took(None, 9, "more"));
    thread.take(committed(None));
    thread.take(Update::Ended(Ending::Done));
    assert!(thread.is_unsettled());
    kept.main.push(turn(2, &[asked("late")]));
    kept.main.push(turn(3, &[asked("more")]));
    thread.renew(kept.read(true).0);
    assert_eq!(words(&thread)["late"], 1);
    assert!(thread.queued().is_empty() && !thread.is_unsettled());
}

#[test]
fn what_an_agent_was_told_is_counted_apart_from_the_others() {
    let mut thread = Thread::new(parse(&{
        let held = Held {
            turns: vec![turn(1, &[asked("go")])],
            queued: vec![queued(&numbered(8), "go")],
            children: vec![child(AGENT, "call-1", TOUR, "paused")],
            ..Held::default()
        };
        transcript(SESSION, &held)
    }));
    let main = message("go");
    let side = message("go").to(Some(agent()));
    let told = |sure, unclear, is_all| Told {
        sure,
        unclear,
        is_all,
    };
    assert_eq!(thread.told(&main), told(1, 1, true));
    let unread = told(0, 1, false);
    assert_eq!(thread.told(&side), unread, "its turns weren't read");
    thread.wait(parse(&queued(&numbered(9), "go")), None);
    assert_eq!(thread.told(&main), told(2, 1, true));
    assert_eq!(thread.told(&side), unread);
    thread.take(took(Some(agent()), 8, "go"));
    assert_eq!(thread.told(&main), told(2, 0, true));
    assert_eq!(thread.told(&side), told(1, 0, false));
}

/// The service's queue doesn't say for whom a message is, and where there is no sub-agent it has no need to.
#[test]
fn what_waits_in_a_session_with_no_sub_agent_is_for_the_main_one() {
    let told = |children| {
        let held = Held {
            queued: vec![queued(&numbered(8), "go")],
            children,
            ..Held::default()
        };
        let thread = Thread::new(parse(&transcript(SESSION, &held)));
        let told = thread.told(&message("go"));
        (told.sure, told.unclear)
    };
    assert_eq!(told(Vec::new()), (1, 0));
    assert_eq!(told(vec![child(AGENT, "call-1", TOUR, "paused")]), (0, 1));
    let unreadable = format!(r#"{{"id":"{AGENT}"}}"#);
    assert_eq!(told(vec![unreadable]), (0, 1), "it may be for that one");
}

/// An answer ends with a turn of the main agent's that calls nothing. That it said nothing is told live and after a read, and
/// never of one that goes on, waits, or says anything at all.
#[test]
fn an_answer_that_ends_without_a_word_is_known_and_no_other() {
    const THOUGHT: &str = r#"{"type":"reasoning","content":[{"type":"text","text":"Hm."}]}"#;
    const REFUSED: &str =
        r#"{"type":"message","role":"assistant","content":[{"type":"refusal","refusal":"No."}]}"#;
    let call = called("call-1", "search", "{}");
    let searched = turn(1, &[asked("go"), call.clone(), returned("call-1", "[]")]);
    let thought = || turn(2, &[THOUGHT.to_owned()]);
    let held = |last: String| Held {
        turns: vec![searched.clone(), last],
        ..Held::default()
    };
    let with = |change: &dyn Fn(&mut Held)| {
        let mut held = held(thought());
        change(&mut held);
        held
    };
    let agent = |status: &str| child(AGENT, "call-1", TOUR, status);
    let cases = [
        ("it only thought", held(thought()), true),
        ("nothing at all", held(turn(2, &[])), true),
        ("spaces", held(turn(2, &[answered(" \n")])), true),
        ("only a question", held(turn(2, &[asked("go on")])), true),
        ("words", held(turn(2, &[answered("So.")])), false),
        ("a refusal", held(turn(2, &[REFUSED.to_owned()])), false),
        ("a call", held(turn(2, &[call])), false),
        (
            "a part of no kind known",
            held(turn(2, &[r#"{"type":"song"}"#.to_owned()])),
            false,
        ),
        ("no turn", Held::default(), false),
        // What a person decided on is kept as a turn of its own, before the model is asked.
        (
            "what decided calls gave",
            held(turn(2, &[returned("call-1", "[]")])),
            false,
        ),
        (
            "a sub-agent ended since, and the main agent wasn't told",
            with(&|it| {
                let later = agent("finished").replace(r#""ended_at":"2026"#, r#""ended_at":"2027"#);
                assert_ne!(later, agent("finished"));
                it.children.push(later);
            }),
            false,
        ),
        (
            "a message waits",
            with(&|it| it.queued.push(queued(&numbered(8), "and?"))),
            false,
        ),
        (
            "a sub-agent goes on",
            with(&|it| it.children.push(agent("running"))),
            false,
        ),
        (
            "a sub-agent waits",
            with(&|it| it.children.push(agent("paused"))),
            false,
        ),
        (
            "a sub-agent ended",
            with(&|it| it.children.push(agent("finished"))),
            true,
        ),
        (
            "a call waits",
            with(&|it| {
                it.pending
                    .push(pending(&numbered(9), "call-2", "search", "{}"))
            }),
            false,
        ),
    ];
    for (what, held, is_silent) in cases {
        let thread = Thread::new(parse(&transcript(SESSION, &held)));
        assert_eq!(thread.ended_silent(), is_silent, "{what}");
    }
    // Live, once the turn is kept and nothing more comes.
    let mut thread = opened(&Kept {
        main: vec![searched],
        ..Kept::default()
    });
    assert!(!thread.ended_silent());
    thread.take(took(None, 8, "more"));
    assert!(!thread.ended_silent(), "a turn is under way");
    thread.take(committed(None));
    assert!(thread.ended_silent());
}
