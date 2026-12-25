//! Answers and events over real connections: what breaks, what resumes, and what is hung up.

use crate::support;

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::support::chat::said;
use crate::support::finished;
use crate::support::service::{id, name};
use crate::support::stream::{Desk, Reply, Say, go, known, path, say};
use mikoshi_domain::chat::NewMessage;
use mikoshi_fixture::answers::{DIGEST, SHARE, TOUR};
use mikoshi_fixture::chat::{
    Held, OTHER, SESSION, answered, asked, committed, delta, happened, numbered, pending, took,
    turn, turn_happened,
};
use mikoshi_fixture::server::SOON;
use mikoshi_state::app::App;
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Change, Choice, Command, Field, NoticeKey, Task};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Pace, Request};
use mikoshi_state::service::Options;
use mikoshi_state::state::{Live, State};

const GO: &str = r#"{"text":"go","interrupt":false}"#;

fn first() -> Held {
    Held {
        turns: vec![turn(1, &[asked("Hello?"), answered("Who is it?")])],
        ..Held::default()
    }
}

fn until(app: &mut App, is_so: impl Fn(&State) -> bool) {
    app.wait_until(SOON, &is_so);
    assert!(is_so(app.state()), "{:?}", app.state().location());
}

fn says(app: &mut App, session: &str, ending: &str) {
    until(app, |state| {
        said(state, known(session), None).ends_with(ending)
    });
}

#[test]
fn an_answer_whose_connection_breaks_goes_on_from_what_the_service_kept() {
    for keeps in [false, true] {
        let desk = Desk::new(vec![(SESSION, first())]);
        let mut app = desk.open(&path(SESSION), false);
        desk.messages();
        go(&mut app, say(SESSION, "go"));
        let line = desk.answer();
        line.say("message_started", took(&numbered(9), "go"));
        line.say("text_delta", delta("one "));
        line.say("text_delta", delta("two"));
        says(&mut app, SESSION, "go|one two");
        if keeps {
            let kept = turn(2, &[asked("go"), answered("one two three")]);
            desk.keeps(SESSION, |held| held.turns.push(kept));
        }
        line.does(Say::Break);
        finished(&mut app, SOON);
        let end = if keeps { "one two three" } else { "one two" };
        let said = said(app.state(), known(SESSION), None);

        assert!(said.ends_with(end), "{said}");
        assert_eq!(said.matches("one").count(), 1, "{said}");
        assert_eq!(app.state().standing(known(SESSION)), Standing::Stopped);
        assert_eq!(desk.messages(), [GO], "it is sent once");
    }
}

#[test]
fn stopping_hangs_up_and_so_does_dropping_the_client() {
    for stops in [true, false] {
        let desk = Desk::new(vec![(SESSION, first())]);
        let mut app = desk.open(&path(SESSION), true);
        let feed = desk.feed();
        go(&mut app, say(SESSION, "go"));
        let line = desk.answer();
        line.say("message_started", took(&numbered(9), "go"));
        line.say("text_delta", delta("one"));
        says(&mut app, SESSION, "go|one");
        if stops {
            go(&mut app, Command::Stop(known(SESSION)));
            assert!(line.is_hung_up());
            let kept = turn(2, &[asked("go"), answered("one")]);
            desk.keeps(SESSION, |held| held.turns.push(kept));
            finished(&mut app, SOON);
            says(&mut app, SESSION, "Who is it?|go|one");
        } else {
            drop(app);
            assert!(line.is_hung_up());
            assert!(feed.is_hung_up());
        }
    }
}

#[test]
fn two_sessions_answer_at_once_while_a_context_is_renamed() {
    let desk = Desk::new(vec![(SESSION, first()), (OTHER, first())]);
    let mut app = desk.open(&path(SESSION), false);
    go(&mut app, say(SESSION, "a"));
    let one = desk.answer();
    one.say("message_started", took(&numbered(8), "a"));
    one.say("text_delta", delta("first "));
    says(&mut app, SESSION, "a|first ");
    go(&mut app, Command::Open(Location::read(&path(OTHER))));
    until(&mut app, |state| {
        state.shown_chat().unwrap().thread().shown().is_some()
    });
    go(&mut app, say(OTHER, "b"));
    let two = desk.answer();
    two.say("message_started", took(&numbered(9), "b"));
    let rename = Change::RenameContext(id(TOUR), name("trip"));
    go(&mut app, Command::Change(rename));
    let mut reports = Vec::new();
    while app.state().sending().is_some() {
        reports.extend(support::told_of(
            app.wait_until(SOON, |state| state.sending().is_none()),
        ));
    }
    assert_eq!(reports.len(), 1);
    for (line, text) in [(&one, "goes "), (&two, "second"), (&one, "on")] {
        line.say("text_delta", delta(text));
    }
    says(&mut app, SESSION, "a|first goes on");
    says(&mut app, OTHER, "b|second");
    go(&mut app, Command::Open(Location::read(&path(SESSION))));
    assert!(said(app.state(), known(SESSION), None).ends_with("a|first goes on"));
    for line in [&one, &two] {
        line.say("turn_committed", committed(None));
        line.say("done", "{}");
        line.does(Say::End);
    }
    finished(&mut app, SOON);
    assert_eq!(app.state().standing(known(OTHER)), Standing::Quiet);
}

#[test]
fn a_message_that_got_no_answer_is_looked_for_and_never_sent_again() {
    for arrived in [false, true] {
        let desk = Desk::new(vec![(SESSION, first())]);
        let mut app = desk.open(&path(SESSION), false);
        desk.messages();
        *desk.replies.lock().unwrap() = vec![Reply::Silence];
        if arrived {
            let kept = turn(2, &[asked("go"), answered("gone")]);
            desk.keeps(SESSION, |held| held.turns.push(kept));
        }
        go(&mut app, Command::Write(Field::Message, "go".to_owned()));
        go(&mut app, say(SESSION, "go"));
        assert_eq!(app.state().draft(), "");
        finished(&mut app, SOON);
        let posts = desk.posts();
        let bodies: Vec<&str> = posts.iter().map(|(body, _)| body.as_str()).collect();
        assert_eq!(bodies, [GO], "sent once, and never again by itself");
        assert!(posts[0].1.is_some(), "it carries the key of its write");
        assert_eq!(app.state().draft(), if arrived { "" } else { "go" });
        let trouble = app.state().returned();
        assert_eq!(trouble.is_none(), arrived);
        // Shown once when the service kept it, and else kept where it was written: never twice, never lost.
        let shown = said(app.state(), known(SESSION), None);
        let times = shown.split('|').filter(|text| *text == "go").count();
        assert_eq!(times, usize::from(arrived), "{shown}");
    }
}

#[test]
fn a_message_sent_while_an_answer_streams_waits_in_the_service() {
    let desk = Desk::new(vec![(SESSION, first())]);
    let mut app = desk.open(&path(SESSION), false);
    go(&mut app, say(SESSION, "go"));
    let line = desk.answer();
    line.say("message_started", took(&numbered(8), "go"));
    says(&mut app, SESSION, "go");
    let replies = vec![Reply::Queues(9), Reply::Refuses(422, "too long")];
    *desk.replies.lock().unwrap() = replies;
    go(&mut app, say(SESSION, "next"));
    let queue = |state: &State| {
        let thread = state.shown_chat().unwrap().thread().shown().unwrap();
        thread.queued().len()
    };
    until(&mut app, |state| queue(state) == 1);
    go(&mut app, say(SESSION, "long"));
    until(&mut app, |state| state.draft() == "long");
    line.say("turn_committed", committed(None));
    line.say("message_started", took(&numbered(9), "next"));
    line.say("text_delta", delta("yes"));
    says(&mut app, SESSION, "go|next|yes");
    assert_eq!(queue(app.state()), 0);
}

#[test]
fn the_first_message_makes_its_session_once() {
    let desk = Desk::new(vec![]);
    let mut app = desk.open(&format!("/contexts/{SHARE}/chat"), false);
    desk.messages();
    let first = NewMessage::new("hi").unwrap();
    go(&mut app, Command::Say(Address::New(id(SHARE)), first));
    let line = desk.answer();
    assert!(line.request.line.contains(&numbered(1)));
    line.say("message_started", took(&numbered(9), "hi"));
    line.say("text_delta", delta("hello"));
    says(&mut app, &numbered(1), "hi|hello");
    assert_eq!(app.state().location().to_string(), path(&numbered(1)));
    assert_eq!(desk.messages().len(), 2);
}

#[test]
fn a_first_message_whose_session_isn_t_made_comes_back_with_why() {
    let refused = "the context is full";
    for (reply, why) in [
        (Reply::Refuses(422, refused), "T: the context is full."),
        (Reply::Silence, "Your message wasn't sent. No answer came"),
        (
            Reply::Refuses(500, "it broke"),
            "Your message wasn't sent, but an empty session may have been made. T: it broke.",
        ),
    ] {
        let desk = Desk::new(vec![]);
        *desk.unmade.lock().unwrap() = vec![reply];
        let mut app = desk.open(&format!("/contexts/{SHARE}/chat"), false);
        desk.posts();
        go(&mut app, Command::Write(Field::Message, "hi".to_owned()));
        let say = || {
            let first = NewMessage::new("hi").unwrap();
            Command::Say(Address::New(id(SHARE)), first)
        };
        go(&mut app, say());
        until(&mut app, |state| state.returned().is_some());
        let trouble = app.state().returned().unwrap();
        assert!(trouble.to_string().starts_with(why), "{trouble}");
        assert!(!trouble.may_be_done(), "the message wasn't sent");
        assert_eq!(app.state().draft(), "hi");
        finished(&mut app, SOON);
        assert_eq!(desk.posts().len(), 1, "nothing is sent again by itself");
        go(&mut app, say());
        let line = desk.answer();
        line.say("message_started", took(&numbered(9), "hi"));
        says(&mut app, &numbered(1), "hi");
        assert_eq!(app.state().returned(), None);
        assert_eq!(app.state().draft(), "");
        assert_eq!(desk.messages().len(), 2, "a session, and the message once");
    }
}

#[test]
fn decisions_that_another_client_gave_first_are_told_and_read() {
    let held = Held {
        pending: vec![pending(&numbered(5), "call-1", "extract", "{}")],
        ..first()
    };
    let desk = Desk::new(vec![(SESSION, held)]);
    let mut app = desk.open(&path(SESSION), true);
    let feed = desk.feed();
    // As it connects it reads everything again, and decisions wait for that.
    until(&mut app, |state| *state.live() == Live::Connected);
    finished(&mut app, SOON);
    let call = app.state().shown_chat().unwrap().asks(None)[0].clone();
    go(
        &mut app,
        Command::Choose(known(SESSION), call, Choice::Approve),
    );
    let decided = app.state().shown_chat().unwrap().decisions().unwrap();
    desk.keeps(SESSION, |held| held.pending.clear());
    go(&mut app, Command::Decide(known(SESSION), decided));
    until(&mut app, |state| {
        let chat = state.shown_chat().unwrap();
        state.trouble_of_decisions(chat.id()).is_some() && chat.asks(None).is_empty()
    });
    let waits = NoticeKey::Waits(known(SESSION));
    assert_eq!(app.state().notices().get(&waits), None);

    let kept = turn(2, &[answered("Done.")]);
    desk.keeps(SESSION, |held| held.turns.push(kept));
    feed.at("e1", turn_happened("e1", SESSION));
    says(&mut app, SESSION, "Done.");
}

#[test]
fn a_burst_of_events_is_few_reads() {
    let desk = Desk::new(vec![(SESSION, first())]);
    let mut app = desk.open(&path(SESSION), true);
    let feed = desk.feed();
    until(&mut app, |state| *state.live() == Live::Connected);
    finished(&mut app, SOON);
    let before = desk.reads.load(Ordering::SeqCst);
    let kept = turn(2, &[asked("theirs"), answered("last")]);
    for number in 0..1000 {
        if number == 999 {
            desk.keeps(SESSION, |held| held.turns.push(kept.clone()));
        }
        feed.at("e", turn_happened(&format!("e{number}"), SESSION));
        if number % 100 == 0 {
            app.settle();
        }
    }
    says(&mut app, SESSION, "theirs|last");
    finished(&mut app, SOON);
    let reads = desk.reads.load(Ordering::SeqCst) - before;
    assert!((1..=20).contains(&reads), "{reads} reads");
}

#[test]
fn a_read_that_an_event_asks_for_rests_and_a_persons_does_not() {
    let desk = Desk::new(vec![(SESSION, first())]);
    let mut app = desk.open_calm(&path(SESSION), true, SOON * 100);
    let feed = desk.feed();
    let rests = |state: &State| {
        let mut waits = state.waits_for().into_iter();
        waits.any(|it| matches!(it.request, Request::Session(..)) && it.pace == Pace::Calm)
    };
    feed.at("c1", turn_happened("e1", SESSION));
    until(&mut app, rests);
    let reads = || desk.reads.load(Ordering::SeqCst);
    let before = reads();
    let rename = Change::RenameContext(id(TOUR), name("trip"));
    feed.at("c2", turn_happened("e2", SESSION));
    app.wait_until(Duration::from_millis(50), |_| false);
    assert_eq!(reads(), before, "it rests");
    go(&mut app, Command::Change(rename));
    until(&mut app, |state| !rests(state));
    go(&mut app, Command::Reload);
    until(&mut app, |state| state.waits_for().is_empty());
    assert!(reads() > before, "a person's goes at once");
}

#[test]
fn events_go_on_after_a_break_and_after_a_gap_everything_is_read_again() {
    let desk = Desk::new(vec![(SESSION, first())]);
    let mut app = desk.open(&path(SESSION), true);
    let feed = desk.feed();
    assert_eq!(feed.request.header("last-event-id"), None);
    feed.at("c1", turn_happened("e1", SESSION));
    until(&mut app, |state| *state.live() == Live::Connected);
    finished(&mut app, SOON);
    let reads = || desk.reads.load(Ordering::SeqCst);
    let wait_for = |app: &mut App, more: usize| {
        let deadline = Instant::now() + SOON;
        while reads() < more && Instant::now() < deadline {
            app.wait_until(Duration::from_millis(20), |_| false);
        }
        finished(app, SOON);
        assert_eq!(reads(), more, "{:?}", app.state().live());
    };
    let before = {
        app.wait_until(Duration::from_millis(200), |_| false);
        reads()
    };
    feed.does(Say::Break);
    let feed = desk.feed();
    assert_eq!(feed.request.header("last-event-id"), Some("c1"));
    let known_content = format!(r#"{{"sha256":"{DIGEST}"}}"#);
    let kind = "mikoshi.content.ingested";
    feed.at("c1b", turn_happened("e1", SESSION));
    feed.at("c2", happened("e2", kind, DIGEST, &known_content));
    feed.at("c3", turn_happened("e3", SESSION));
    wait_for(&mut app, before + 1);
    feed.at("c4", "{\"half\":".to_owned());
    wait_for(&mut app, before + 2);
    assert_eq!(app.state().live(), &Live::Connected);
}

#[test]
fn an_event_is_taken_in_under_an_open_dialog() {
    let desk = Desk::new(vec![(SESSION, first())]);
    let mut app = desk.open(&path(SESSION), true);
    let feed = desk.feed();
    until(&mut app, |state| *state.live() == Live::Connected);
    go(&mut app, Command::Begin(Task::CreateContext));
    go(&mut app, Command::Write(Field::Name, "half".to_owned()));
    let kept = turn(2, &[asked("theirs")]);
    desk.keeps(SESSION, |held| held.turns.push(kept));
    feed.at("c1", turn_happened("e1", SESSION));
    says(&mut app, SESSION, "theirs");
    let dialog = app.state().dialog().unwrap();
    assert_eq!(dialog.text(Field::Name), Some("half"));
}

#[test]
fn a_reader_that_is_slow_and_draws_only_when_woken_misses_nothing() {
    const WORDS: usize = 20_000;
    const AT_ONCE: usize = 100;
    let desk = Desk::new(vec![(SESSION, first())]);
    let options = Options {
        at_once: NonZeroUsize::new(AT_ONCE).unwrap(),
        ..Options::default()
    };
    let is_woken = Arc::new(AtomicBool::new(false));
    let woken = Arc::clone(&is_woken);
    let wake = move || woken.store(true, Ordering::SeqCst);
    let mut app = desk.open_with(&path(SESSION), false, options, wake);
    go(&mut app, say(SESSION, "go"));
    let line = desk.answer();
    line.say("message_started", took(&numbered(9), "go"));
    let expected: String = (0..WORDS).map(|number| format!("{number} ")).collect();
    for number in 0..WORDS {
        line.say("text_delta", delta(&format!("{number} ")));
    }
    let ending = format!("go|{expected}");
    let mut frames = 0;
    let mut woken_at = Instant::now();
    while !said(app.state(), known(SESSION), None).ends_with(&ending) {
        std::thread::sleep(Duration::from_millis(1));
        if is_woken.swap(false, Ordering::SeqCst) {
            app.settle();
            frames += 1;
            woken_at = Instant::now();
        }
        assert!(woken_at.elapsed() < SOON, "not woken after {frames} frames");
    }
    assert!(frames >= WORDS / AT_ONCE, "{frames} frames");
}
