//! A session as a person reads it: each part of what was said and done in it, an answer as it comes, where its links
//! lead, and why something failed.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{
    self, Announced, Answers, Shown, go_to, open, painted, press, rest, silent, start, state,
};
use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::chat::answer::{Ending, Reason, Update};
use mikoshi_domain::chat::turn::Turn;
use mikoshi_domain::error::Error;
use mikoshi_domain::items::Citation;
use mikoshi_fixture::answers::{SHARE, occurrence, problem};
use mikoshi_fixture::chat::{
    self as fixture, AGENT, Held, SESSION, answered, asked, called, child, returned,
};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Address, Command, Field};
use mikoshi_state::focus::{Act, Focus, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble};
use mikoshi_state::settings::{Layout, Setting, Settings, TextSize};
use mikoshi_state::state::Start;
use native_contract::Driver;
use native_core::error::Error as ServiceError;
use native_core::problem::Problem;
use native_frame::App;
use native_interface::{Key, Modifiers};
use native_surface::{Rect, Wheel};
use std::cell::RefCell;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000011";

thread_local! {
    /// The session as the service keeps it, for the test that runs on this thread.
    static KEPT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn keeps(held: &Held) {
    KEPT.with_borrow_mut(|kept| *kept = fixture::transcript(SESSION, held));
}

fn service(request: &Request) -> Option<Answer> {
    let read = || KEPT.with_borrow(|kept| serde_json::from_str(kept).unwrap());
    matches!(request, Request::Session(..)).then(|| Answer::Session(Box::new(Ok(read()))))
}

/// That a session isn't there.
fn gone(request: &Request) -> Option<Answer> {
    let (_, body) = problem(404, "the session does not exist", "");
    let refused = serde_json::from_str(&body).unwrap();
    matches!(request, Request::Session(..))
        .then(|| request.failed(Error::Service(ServiceError::Refused(refused))))
}

fn at(width: f32) -> Shown {
    open(on_session(), service, width)
}

fn on_session() -> Start {
    let place = Location::Session {
        context: SHARE.parse().unwrap(),
        session: SESSION.parse().unwrap(),
        agent: None,
    };
    start(place, TextSize::default())
}

/// A turn whose text cites the item by `h1`.
fn citing(seq: u32, items: &[String]) -> String {
    let cites = format!(
        r#""citations":[{{"handle":"h1","occurrences":[{}]}}]"#,
        occurrence(ITEM, "output")
    );
    fixture::turn(seq, items).replace(r#""citations":[]"#, &cites)
}

/// Each message: its title, whether it is open where it folds, and what it says.
fn said(window: &Shown) -> Vec<(String, Option<bool>, String)> {
    let transcript = window.app().app.transcript();
    let messages = transcript.conversation().messages().iter();
    messages
        .map(|message| {
            let title = message.title().map(|title| title.words());
            let texts = message.blocks().iter().flat_map(|block| block.texts());
            let texts: Vec<String> = texts.map(|text| text.as_str().to_owned()).collect();
            (
                title.unwrap_or_default(),
                message.is_open(),
                texts.join("\n"),
            )
        })
        .collect()
}

fn titles(window: &Shown) -> Vec<String> {
    said(window).into_iter().map(|(title, ..)| title).collect()
}

/// Opens or folds a step, as a tool asks for it.
fn turn_over(window: &mut Shown, message: usize) {
    let transcript = window.app().app.transcript();
    let key = transcript.conversation().messages()[message].key;
    let fold = native_interface::node_id(&Id::Fold(key));
    window.ask(native_interface::aria::Action::Click, fold);
    rest(window);
}

/// Opens every step, each of which is folded.
fn open_all(window: &mut Shown) {
    for (message, (title, is_open, _)) in said(window).into_iter().enumerate() {
        if is_open.is_some() {
            assert_eq!(is_open, Some(false), "{title}");
            turn_over(window, message);
        }
    }
}

/// Sends a message, and returns what its answer is heard by.
fn send(window: &mut Shown, words: &str) -> Listen {
    let screen = &mut window.app_mut().app;
    screen.ask(Command::Write(Field::Message, words.to_owned()));
    let send = screen.state().control(&Focus::View(InView::Send)).unwrap();
    screen.ask(send.kind.click().unwrap().clone().unwrap());
    let posts = screen.state().listens().into_iter();
    let mut posts = posts.filter(|it| matches!(it.source, Source::Message(..)));
    let post = posts.next().unwrap();
    assert!(posts.next().is_none(), "it is sent once");
    rest(window);
    post
}

fn hear(window: &mut Shown, post: &Listen, heard: impl IntoIterator<Item = Heard>) {
    for heard in heard {
        window.app_mut().app.feed_mut().state.hear(post, heard);
    }
    rest(window);
}

fn part(json: &str) -> mikoshi_domain::chat::turn::Part {
    serde_json::from_str(json).unwrap()
}

/// A call as an answer tells of it.
fn calls(call: &str, name: &str, arguments: &str) -> Heard {
    use mikoshi_domain::chat::turn::Part;
    let Part::Called(call) = part(&called(call, name, arguments)) else {
        panic!("it is a call");
    };
    Heard::Update(Update::Called { agent: None, call })
}

fn gives(call: &str, output: &str) -> Heard {
    use mikoshi_domain::chat::turn::Part;
    let Part::Returned { call, output } = part(&returned(call, output)) else {
        panic!("it is what a call gave");
    };
    Heard::Update(Update::Returned {
        agent: None,
        call,
        output,
    })
}

fn takes(words: &str) -> Heard {
    Heard::Update(Update::Took {
        agent: None,
        message: fixture::numbered(61).parse().unwrap(),
        text: words.to_owned(),
    })
}

fn says(delta: &str) -> Heard {
    Heard::Update(Update::Text {
        agent: None,
        delta: delta.to_owned(),
    })
}

fn commits() -> Heard {
    let turn: Turn = serde_json::from_str(&citing(1, &[])).unwrap();
    let citations: Vec<Result<Citation, _>> = turn.citations;
    Heard::Update(Update::Committed {
        agent: None,
        citations,
    })
}

/// Goes by Tab to the next link of the conversation and follows it.
fn follow_a_link(window: &mut Shown) {
    for _ in 0..60 {
        window.tab(false);
        rest(window);
        if matches!(window.app().focus(), Some(Id::Link(_))) {
            press(window, Key::Enter);
            return;
        }
    }
    panic!("Tab comes to no link");
}

#[test]
fn every_part_of_a_turn_shows_in_its_order_and_nothing_goes_missing() {
    let cases = [
        ("{}", "{}"),
        (
            r#"{"b":1.0,"a":[1,{"c\"":"x, {y: \\"}],"d":[ ]}"#,
            "{\n  \"b\": 1.0,\n  \"a\": [\n    1,\n    {\n      \"c\\\"\": \"x, {y: \\\\\"\n    }\n  ],\n  \"d\": []\n}",
        ),
        ("{\"a\":", "{\"a\":"),
        ("plain, words", "plain, words"),
        ("", "No arguments."),
    ];
    let thought =
        r#"{"type":"reasoning","content":[{"type":"reasoning_text","text":"Look *there*."}]}"#;
    let silent = r#"{"type":"reasoning","content":[]}"#;
    let mut parts = vec![
        asked("What *is* it?"),
        thought.to_owned(),
        silent.to_owned(),
    ];
    parts.extend(cases.iter().map(|(from, _)| called("c1", "search", from)));
    parts.push(returned("c1", r#"{"hits":[]}"#));
    parts.push(returned("c9", ""));
    parts.push(r#"{"type":"image_call","id":"1"}"#.to_owned());
    let other =
        r#"{"type":"message","role":"system","content":[{"type":"text","text":"Be brief."}]}"#;
    parts.push(other.to_owned());
    parts.push(r#"{"type":"message"}"#.to_owned());
    parts.push(answered("It *is* [h1]."));
    keeps(&Held {
        turns: vec![citing(1, &parts)],
        ..Held::default()
    });
    let mut window = at(1280.0);
    open_all(&mut window);
    let said = said(&window);
    let of = |index: usize| {
        (
            said[index].0.as_str(),
            said[index].1,
            said[index].2.as_str(),
        )
    };
    assert_eq!(of(0), ("User", None, "What is it?"));
    assert_eq!(of(1), ("Reasoning", Some(true), "Look there."));
    assert_eq!(of(2), ("Reasoning", Some(true), "No reasoning text."));
    for (index, (from, to)) in cases.iter().enumerate() {
        assert_eq!(
            of(3 + index),
            ("Function call search c1", Some(true), *to),
            "{from}"
        );
    }
    assert_eq!(
        of(8),
        (
            "Function output search c1",
            Some(true),
            "{\n  \"hits\": []\n}"
        )
    );
    // What gave it isn't in the session.
    assert_eq!(of(9), ("Function output c9", Some(true), "No output."));
    let (title, _, why) = of(10);
    assert_eq!(title, "Something else image_call");
    assert!(why.contains("no name"), "{why}");
    assert_eq!(of(11), ("system", None, "Be brief."), "not the agent's");
    let (title, folds, why) = of(12);
    assert_eq!((title, folds), ("Unreadable", None));
    assert!(!why.is_empty());
    assert_eq!(of(13), ("Assistant", None, "It is [h1]."));
    assert_eq!(said.len(), 14);
}

/// Two sessions never mix: what one says goes as the other is read.
#[test]
fn a_session_that_is_not_read_yet_shows_nothing_of_another() {
    keeps(&Held {
        turns: vec![fixture::turn(1, &[answered("One.")])],
        ..Held::default()
    });
    let mut window = at(1280.0);
    assert_eq!(titles(&window), ["Assistant"]);
    let other = Location::Session {
        context: SHARE.parse().unwrap(),
        session: fixture::numbered(7).parse().unwrap(),
        agent: None,
    };
    let screen = &mut window.app_mut().app;
    screen.feed_mut().answer = silent;
    screen.ask(Command::Open(other));
    rest(&mut window);
    assert_eq!(titles(&window), [""; 0]);
    let standing = support::declared(&window, Region::Standing);
    assert_eq!(standing.as_deref(), Some("Reading the session\u{2026}"));
    assert_eq!(
        support::declared(&window, Region::Empty),
        None,
        "nobody knows that yet"
    );
}

/// Until a session is read, or where it can't be, there is no box with nothing in it: that it is read, or why it can't be,
/// stands right under the button that reads it again, or under the tabs.
#[test]
fn a_session_with_nothing_read_says_so_beside_what_reads_it_again() {
    let largest = *TextSize::ALL.last().unwrap();
    let fails: Answers = |request| match request {
        Request::Session(..) => Some(request.failed(Error::Service(ServiceError::Timeout))),
        _ => service(request),
    };
    let reads: Answers = |request| match request {
        Request::Session(..) => None,
        _ => service(request),
    };
    for (width, text) in [(1280.0, TextSize::default()), (390.0, largest)] {
        keeps(&Held::default());
        for (answer, said) in [(fails, Region::Failure), (reads, Region::Standing)] {
            let start = start(on_session().location, text);
            let mut window = open(start, answer, width);
            // At the largest the header alone takes much of a phone's height.
            window.resize((width, 900.0));
            rest(&mut window);
            let page = window.app().page();
            assert!(
                page.find(&Id::Region(Region::Conversation)).is_none(),
                "{said:?}"
            );
            let again = Id::View(InView::Reload);
            let again = page.find(&again).map(|_| support::extent(&window, &again));
            assert_eq!(again.is_some(), said == Region::Failure);
            let head = again.unwrap_or(support::extent(&window, &Id::View(InView::Top)));
            let said = support::shows(&window, &Id::Region(said));
            assert!(
                said.top >= head.bottom && said.top < head.bottom + 60.0,
                "{head:?} {said:?}"
            );
            drop(page);

            if again.is_none() {
                continue;
            }
            window.app_mut().app.feed_mut().answer = service;
            window.app_mut().app.ask(Command::Reload);
            rest(&mut window);
            let page = window.app().page();
            assert!(page.find(&Id::Region(Region::Conversation)).is_some());
        }
    }
}

/// What a call gave is anyone's text. Set out by its depth, this would be many gigabytes.
#[test]
fn a_call_that_gave_thousands_of_brackets_costs_little_more_than_they_do() {
    let depth = 20_000;
    let deep = "[".repeat(depth) + &"]".repeat(depth);
    keeps(&Held {
        turns: vec![fixture::turn(1, &[returned("c1", &deep)])],
        ..Held::default()
    });
    let mut window = at(1280.0);
    open_all(&mut window);
    let said = said(&window);
    let long = said[0].2.len();
    assert!(
        (depth * 2..depth * 200).contains(&long),
        "{long}: {:?}",
        said[0].0
    );
}

#[test]
fn an_answer_shows_as_it_comes_and_each_thing_once() {
    keeps(&Held {
        turns: vec![fixture::turn(1, &[asked("Before?"), answered("Then.")])],
        ..Held::default()
    });
    let mut window = at(1280.0);
    let post = send(&mut window, "And now?");
    assert_eq!(titles(&window), ["User", "Assistant", "User Sending"]);
    assert_eq!(said(&window)[2].2, "And now?");
    assert_eq!(
        support::declared(&window, Region::Sending).as_deref(),
        Some("Sending\u{2026}")
    );
    hear(&mut window, &post, [Heard::Started, takes("And now?")]);
    assert_eq!(titles(&window), ["User", "Assistant", "User"], "once");
    assert_eq!(
        support::declared(&window, Region::Standing).as_deref(),
        Some("Answering\u{2026}")
    );
    hear(&mut window, &post, [calls("c1", "search", "{\"q\":1}")]);
    assert_eq!(titles(&window)[3], "Function call search c1 Streaming");
    hear(&mut window, &post, [gives("c1", "[2]"), says("It is ")]);
    assert_eq!(
        titles(&window)[3..],
        [
            "Function call search c1",
            "Function output search c1",
            "Assistant Streaming"
        ]
    );
    hear(&mut window, &post, [says("*so* [h1].")]);
    assert_eq!(said(&window)[5].2, "It is so [h1].");
    let conversation = |window: &Shown| {
        let transcript = window.app().app.transcript();
        transcript.conversation().links(5, 0).len()
    };
    assert_eq!(conversation(&window), 0, "nobody said yet what h1 is");
    // Someone has opened the call; the service keeps the turn, and then the answer ends.
    turn_over(&mut window, 3);
    assert_eq!(said(&window)[3].1, Some(true));
    let before = said(&window);
    hear(&mut window, &post, [commits()]);
    let now = said(&window);
    assert_eq!(now[..5], before[..5]);
    assert_eq!((now[5].0.as_str(), &now[5].2), ("Assistant", &before[5].2));
    assert_eq!(conversation(&window), 1, "it leads to the item");
    // Read again from the service, the turn is the same.
    let parts = [
        asked("And now?"),
        called("c1", "search", "{\"q\":1}"),
        returned("c1", "[2]"),
        answered("It is *so* [h1]."),
    ];
    keeps(&Held {
        turns: vec![
            fixture::turn(1, &[asked("Before?"), answered("Then.")]),
            citing(2, &parts),
        ],
        ..Held::default()
    });
    let ended = Heard::Update(Update::Ended(Ending::Done));
    hear(&mut window, &post, [ended]);
    window.rest();
    assert_eq!(said(&window), now, "and the call is still open");
    assert_eq!(support::declared(&window, Region::Standing), None);
}

/// By the line beneath the conversation, and not again as the session is read, which is drawn anew.
#[test]
fn an_answer_that_ends_without_a_word_is_told_once() {
    let words = "The model ended without an answer. Asking again may help.";
    for width in [1280.0, 390.0] {
        keeps(&Held::default());
        let mut window = at(width);
        let post = send(&mut window, "And now?");
        let mut heard = Announced::default();
        hear(&mut window, &post, [Heard::Started, takes("And now?")]);
        heard.hear(&window);
        keeps(&Held {
            turns: vec![fixture::turn(1, &[asked("And now?")])],
            ..Held::default()
        });
        let ended = Heard::Update(Update::Ended(Ending::Done));
        for it in [commits(), ended] {
            hear(&mut window, &post, [it]);
            heard.hear(&window);
        }
        for _ in 0..5 {
            rest(&mut window);
            heard.hear(&window);
        }
        assert_eq!(heard.times(words), 1, "{width}: {:?}", heard.said);
        let shown = support::declared(&window, Region::Standing);
        assert_eq!(shown.as_deref(), Some(words), "{width}");
    }
}

/// What stands over the message to send of those that wait, as it is told.
fn waits(window: &Shown) -> Vec<String> {
    let page = window.app().page();
    let ids = page.ids().into_iter().filter(|(_, id)| {
        matches!(
            id,
            Id::Region(Region::Queued(_) | Region::UnreadQueued(_) | Region::Queueing)
        )
    });
    ids.map(|(_, id)| page.find(&id).unwrap().name.into())
        .collect()
}

#[test]
fn a_message_that_waits_stands_over_the_one_to_send_until_it_is_taken() {
    let held = Held {
        turns: vec![fixture::turn(1, &[asked("One?"), answered("One.")])],
        queued: vec![fixture::queued(&fixture::numbered(61), "Two?")],
        ..Held::default()
    };
    keeps(&held);
    let mut window = at(1280.0);
    assert_eq!(titles(&window), ["User", "Assistant"]);
    assert_eq!(waits(&window), ["Two?\nQueued"]);
    let post = send(&mut window, "Three?");
    assert_eq!(titles(&window), ["User", "Assistant", "User Sending"]);
    // The next answer takes the one that waited, and the other goes on waiting.
    hear(&mut window, &post, [Heard::Started, takes("Two?")]);
    let said = said(&window);
    let last: Vec<_> = said[2..]
        .iter()
        .map(|(title, _, text)| (title.as_str(), text.as_str()))
        .collect();
    assert_eq!(
        last,
        [("User", "Two?")],
        "it stands once, and waits no more"
    );
    assert_eq!(waits(&window), [""; 0]);
    // One that is written meanwhile will wait, so it stands there from the start.
    go_to(&mut window, &Id::View(InView::Message));
    window.text("Four?");
    press(&mut window, Key::Enter);
    assert_eq!(waits(&window), ["Four?\nSending"]);
    assert!(painted(&window, "Four?").is_some() && painted(&window, "Sending").is_some());
    assert_eq!(titles(&window).len(), 3);
}

/// An answer that is cut before its turn is kept gives its question back to the queue, and its words show on. A person
/// reads the question over what answers it, by Stop as by a connection that broke, and once it is all read again.
#[test]
fn a_question_stands_over_the_words_that_answered_it_after_a_cut() {
    let waits = fixture::queued(&fixture::numbered(62), "And later?");
    let first = fixture::turn(1, &[asked("One?"), answered("One.")]);
    for is_stopped in [false, true] {
        keeps(&Held {
            turns: vec![first.clone()],
            queued: vec![waits.clone()],
            ..Held::default()
        });
        let mut window = at(1280.0);
        let post = send(&mut window, "Two?");
        let heard = [Heard::Started, takes("Two?"), says("It is")];
        hear(&mut window, &post, heard);
        keeps(&Held {
            turns: vec![first.clone()],
            queued: vec![
                fixture::queued(&fixture::numbered(61), "Two?"),
                waits.clone(),
            ],
            ..Held::default()
        });
        if is_stopped {
            let stop = Focus::View(InView::Stop);
            let screen = &mut window.app_mut().app;
            let stop = screen.state().control(&stop).unwrap();
            screen.ask(stop.kind.click().unwrap().clone().unwrap());
        } else {
            let cut = Heard::Update(Update::Ended(Ending::Cut(None)));
            window.app_mut().app.feed_mut().state.hear(&post, cut);
        }
        let due = [
            ("User".to_owned(), "One?".to_owned()),
            ("Assistant".to_owned(), "One.".to_owned()),
            ("User Queued".to_owned(), "Two?".to_owned()),
            ("Assistant Incomplete".to_owned(), "It is".to_owned()),
        ];
        let shown = |window: &Shown| {
            let all = said(window).into_iter();
            all.map(|(title, _, text)| (title, text))
                .collect::<Vec<_>>()
        };
        rest(&mut window);
        assert_eq!(shown(&window), due, "stopped: {is_stopped}");
        for _ in 0..4 {
            rest(&mut window);
        }
        assert_eq!(shown(&window), due, "read again, stopped: {is_stopped}");
        assert_eq!(self::waits(&window), ["And later?\nQueued"]);
    }
}

#[test]
fn a_message_that_interrupts_is_marked_so_while_it_waits() {
    let urgent = fixture::queued(&fixture::numbered(62), "Now!");
    let urgent = urgent.replace(r#""interrupt":false"#, r#""interrupt":true"#);
    keeps(&Held {
        queued: vec![fixture::queued(&fixture::numbered(61), "Two?"), urgent],
        ..Held::default()
    });
    let window = at(1280.0);
    assert_eq!(waits(&window), ["Two?\nQueued", "Now!\nInterrupt"]);
    assert_eq!(
        support::declared(&window, Region::Beside).as_deref(),
        Some("Queued messages")
    );
    assert!(painted(&window, "Interrupt").is_some());
}

/// With a sub-agent there, one that waits says whom it is for, or that this isn't known.
#[test]
fn a_message_that_waits_tells_the_main_agent_from_one_that_nobody_knows() {
    keeps(&Held {
        queued: vec![fixture::queued(&fixture::numbered(61), "Two?")],
        children: vec![child(AGENT, "c0", SHARE, "running")],
        ..Held::default()
    });
    let mut window = at(1280.0);
    let unknown = "Two?\nQueued \u{b7} To which agent isn't known";
    assert_eq!(waits(&window), [unknown]);
    assert!(painted(&window, "Queued \u{b7} To which agent isn't known").is_some());
    let first = send(&mut window, "One?");
    hear(&mut window, &first, [Heard::Started]);
    let screen = &mut window.app_mut().app;
    let chat = screen.state().shown_chat().unwrap();
    let to = Address::Session(chat.context(), chat.id());
    let message = mikoshi_domain::chat::NewMessage::new("Three?").unwrap();
    screen.ask(Command::Say(to, message));
    rest(&mut window);
    let posts = window.app().app.state().listens().into_iter();
    let mut posts = posts.filter(|it| matches!(it.source, Source::Message(..)));
    let second = posts.nth(1).unwrap();
    let sending = "Three?\nSending \u{b7} To the main agent";
    assert_eq!(waits(&window), [unknown, sending]);
    let queued = fixture::queued(&fixture::numbered(62), "Three?");
    let queued = Heard::Queued(serde_json::from_str(&queued).unwrap());
    hear(&mut window, &second, [queued]);
    let known = "Three?\nQueued \u{b7} To the main agent";
    assert_eq!(waits(&window), [unknown, known]);
}

#[test]
fn a_message_that_waits_and_can_t_be_read_says_so() {
    keeps(&Held {
        queued: vec![
            r#"{"id":7}"#.to_owned(),
            fixture::queued(&fixture::numbered(61), "Two?"),
        ],
        ..Held::default()
    });
    let window = at(1280.0);
    let waits = waits(&window);
    let why = waits[0].strip_prefix("Unreadable\n").unwrap();
    assert!(painted(&window, why).is_some(), "{why}");
    assert_eq!(waits[1..], ["Two?\nQueued"]);
}

/// What the control with the focus is called.
fn focused(window: &Shown) -> Option<String> {
    let watched = window.app();
    let page = watched.page();
    page.find(watched.focus()?)
        .map(|control| control.name.into())
}

/// Which steps are open, by their titles.
fn opened(window: &Shown) -> Vec<String> {
    let all = said(window).into_iter();
    all.filter(|(_, is_open, _)| *is_open == Some(true))
        .map(|(title, ..)| title)
        .collect()
}

/// An answer that fails gives back the message it took, and a session that is read again can say more in its midst. What
/// a person opened, and where the keyboard is, go with the step and not with its number.
#[test]
fn what_a_person_opened_stays_open_wherever_it_comes_to_stand() {
    let turn = |first: &[String]| {
        let own = [
            called("c1", "search", "{}"),
            returned("c1", "[1]"),
            answered("One."),
        ];
        fixture::turn(1, &[first, &own].concat())
    };
    let before = [asked("One?")];
    keeps(&Held {
        turns: vec![turn(&before)],
        ..Held::default()
    });
    let mut window = at(1280.0);
    turn_over(&mut window, 1);
    let first = "Function call search c1";
    assert_eq!(opened(&window), [first]);
    let post = send(&mut window, "Two?");
    let came = [
        Heard::Started,
        takes("Two?"),
        calls("c2", "search", "{}"),
        gives("c2", "[2]"),
    ];
    hear(&mut window, &post, came);
    turn_over(&mut window, 5);
    let second = "Function call search c2";
    assert_eq!(opened(&window), [first, second]);
    for _ in 0..30 {
        if focused(&window).as_deref() == Some(second) {
            break;
        }
        window.tab(false);
        rest(&mut window);
    }
    assert_eq!(focused(&window).as_deref(), Some(second));
    // The service has more of the first turn by now, before the call in it.
    let thought = r#"{"type":"reasoning","content":[]}"#.to_owned();
    keeps(&Held {
        turns: vec![turn(&[asked("One?"), thought])],
        ..Held::default()
    });
    let failed = Ending::Failed {
        reason: Reason::Model,
        message: "The model is away.".to_owned(),
    };
    hear(&mut window, &post, [Heard::Update(Update::Ended(failed))]);
    window.rest();
    let now = [
        "User",
        "Reasoning",
        first,
        "Function output search c1",
        "Assistant",
        "User Queued",
        second,
        "Function output search c2 Incomplete",
    ];
    assert_eq!(titles(&window), now);
    assert_eq!(opened(&window), [first, second]);
    assert_eq!(focused(&window).as_deref(), Some(second));
}

#[test]
fn why_something_failed_is_shown_in_the_service_s_words_and_what_was_said_stays() {
    keeps(&Held::default());
    let mut window = at(390.0);
    assert_eq!(
        support::declared(&window, Region::Empty).as_deref(),
        Some("No messages yet.")
    );
    let post = send(&mut window, "Why?");
    assert_eq!(support::declared(&window, Region::Empty), None);
    hear(
        &mut window,
        &post,
        [Heard::Started, takes("Why?"), says("Beca")],
    );
    let failed = Ending::Failed {
        reason: Reason::Model,
        message: "The model is away.".to_owned(),
    };
    hear(&mut window, &post, [Heard::Update(Update::Ended(failed))]);
    assert_eq!(
        support::declared(&window, Region::Failure).as_deref(),
        Some("The model is away.")
    );
    window.rest();
    let said = said(&window);
    let said: Vec<_> = said
        .iter()
        .map(|(title, _, text)| (title.as_str(), text.as_str()))
        .collect();
    let stays = [("User Queued", "Why?"), ("Assistant Incomplete", "Beca")];
    assert_eq!(said, stays, "what came stays, and the message waits, once");
    let failure = Id::Region(Region::Failure);
    let words = window.app().marks().iter().any(|mark| {
        matches!(mark, native_contract::Mark::Text(text) if text.text == "The model is away.")
    });
    assert!(words, "{failure:?} is painted");
    support::shows(&window, &failure);
}

#[test]
fn a_citation_opens_its_item_and_only_a_page_of_the_web_opens_in_the_browser() {
    let links = [
        ("[a](https://example.com/a)", Some("https://example.com/a")),
        ("[a](HTTP://example.com)", Some("http://example.com/")),
        ("[a](/nowhere/at/all)", None),
    ];
    for (text, page) in links {
        keeps(&Held {
            turns: vec![fixture::turn(1, &[answered(text)])],
            ..Held::default()
        });
        let mut window = at(1280.0);
        let before = window.app().app.state().location();
        assert_eq!(window.visited(), None, "{text}: nobody followed it");
        follow_a_link(&mut window);
        assert_eq!(window.visited().as_deref(), page, "{text}");
        assert_eq!(window.app().app.state().location(), before, "{text}");
    }
    for text in [
        "[a](file:///etc/passwd)",
        "[a](https://[zz]/../../etc/passwd)",
        "[a](javascript:alert(1))",
        "[a](//example.com/a)",
        "[a](mailto:a@example.com)",
    ] {
        keeps(&Held {
            turns: vec![fixture::turn(1, &[answered(text)])],
            ..Held::default()
        });
        let mut window = at(1280.0);
        for _ in 0..60 {
            window.tab(false);
            rest(&mut window);
            let focus = window.app().focus();
            assert!(!matches!(focus, Some(Id::Link(_))), "{text} is no link");
        }
        assert_eq!(window.visited(), None, "{text}");
    }
    keeps(&Held {
        turns: vec![citing(1, &[answered("So [h1].")])],
        ..Held::default()
    });
    let mut window = at(1280.0);
    follow_a_link(&mut window);
    assert_eq!(window.visited(), None);
    let item = Location::Item {
        context: SHARE.parse().unwrap(),
        item: ITEM.parse().unwrap(),
    };
    assert_eq!(window.app().app.state().location(), item);
}

/// What was said before a message that the answer took since is whole.
#[test]
fn only_the_last_that_arrives_is_said_to_stream() {
    keeps(&Held::default());
    let mut window = at(1280.0);
    let post = send(&mut window, "Go.");
    hear(
        &mut window,
        &post,
        [Heard::Started, takes("Go."), says("One")],
    );
    assert_eq!(titles(&window), ["User", "Assistant Streaming"]);
    hear(&mut window, &post, [takes("And?")]);
    assert_eq!(titles(&window), ["User", "Assistant", "User"]);
    hear(&mut window, &post, [says("Two")]);
    assert_eq!(titles(&window)[3..], ["Assistant Streaming"]);
}

/// A session that was gone and is read again is another text, however alike the two are.
#[test]
fn a_session_read_anew_shows_what_it_says_now() {
    let says = |words: &str| Held {
        turns: vec![fixture::turn(1, &[answered(words)])],
        ..Held::default()
    };
    keeps(&says("One."));
    let mut window = at(1280.0);
    keeps(&says("Two."));
    for answer in [gone, service] {
        let screen = &mut window.app_mut().app;
        screen.feed_mut().answer = answer;
        screen.ask(Command::Reload);
        rest(&mut window);
    }
    let said: Vec<_> = said(&window).into_iter().map(|(.., text)| text).collect();
    assert_eq!(said.len(), 1);
    assert!(said[0].ends_with("Two."), "{said:?}");
}

/// A citation's hint is the item's name where a call of the session gave it, and else what the link does.
#[test]
fn what_a_citation_leads_to_shows_by_its_name_where_it_is_known() {
    let item = |id: &str| format!(r#"{{"id":"{id}","name":"decision.pdf","kind":"pdf"}}"#);
    let other = fixture::numbered(9);
    let cases = [
        (format!(r#"{{"item":{},"chunks":[]}}"#, item(ITEM)), true),
        (
            format!(r#"{{"items":[{},{}]}}"#, item(&other), item(ITEM)),
            true,
        ),
        (format!(r#"{{"items":[{}]}}"#, item(&other)), false),
        (r#"{"hits":[]}"#.to_owned(), false),
        ("no JSON".to_owned(), false),
    ];
    for (output, is_known) in cases {
        let first = fixture::turn(1, &[called("c1", "read", "{}"), returned("c1", &output)]);
        keeps(&Held {
            turns: vec![first, citing(2, &[answered("So [h1].")])],
            ..Held::default()
        });
        let mut window = at(1280.0);
        let (known, unknown) = ("decision.pdf", "Opens the cited item");
        assert!(!painted(&window, known).is_some() && !painted(&window, unknown).is_some());
        for _ in 0..60 {
            window.tab(false);
            rest(&mut window);
            if matches!(window.app().focus(), Some(Id::Link(_))) {
                break;
            }
        }
        assert_eq!(painted(&window, known).is_some(), is_known, "{output}");
        assert_eq!(painted(&window, unknown).is_some(), !is_known, "{output}");
    }
}

/// The words of each message that is being sent, and whether each interrupts.
fn sending(window: &Shown) -> Vec<(String, bool)> {
    let listens = window.app().app.state().listens().into_iter();
    let sources = listens.filter_map(|it| match it.source {
        Source::Message(_, message) => Some((message.text().to_owned(), message.interrupts())),
        _ => None,
    });
    sources.collect()
}

const ENTER: (Key, Modifiers) = (Key::Enter, Modifiers::NONE);
const SHIFT_ENTER: (Key, Modifiers) = (
    Key::Enter,
    Modifiers {
        shift: true,
        ..Modifiers::NONE
    },
);
/// What sends at once: Command on macOS, and Control elsewhere.
const URGENT: (Key, Modifiers) = (Key::Enter, <Shown>::COMMAND);
const ESCAPE: (Key, Modifiers) = (Key::Escape, Modifiers::NONE);

/// The composer's keys, as the web client has them, with nothing under way and with an answer that streams.
#[test]
fn the_composer_s_keys_send_queue_interrupt_and_stop() {
    let answering = ("Before?".to_owned(), false);
    let says = |words: &str, interrupts| vec![(words.to_owned(), interrupts)];
    let and = |words: &str, interrupts| vec![answering.clone(), (words.to_owned(), interrupts)];
    let cases = [
        // The key, whether an answer streams, what is on its way then, and what is left written.
        (ENTER, false, says("Now?", false), ""),
        (URGENT, false, says("Now?", false), ""),
        (SHIFT_ENTER, false, Vec::new(), "Now?\n"),
        (ESCAPE, false, Vec::new(), "Now?"),
        (ENTER, true, and("Now?", false), ""),
        (URGENT, true, and("Now?", true), ""),
        (SHIFT_ENTER, true, vec![answering.clone()], "Now?\n"),
        (ESCAPE, true, Vec::new(), "Now?"),
    ];
    for ((key, held), is_answering, on_its_way, left) in cases {
        keeps(&Held::default());
        let mut window = at(1280.0);
        if is_answering {
            let post = send(&mut window, "Before?");
            hear(&mut window, &post, [Heard::Started, takes("Before?")]);
        }
        let prompt = if is_answering {
            window.app().app.state().message_prompt()
        } else {
            "Ask a follow-up"
        };
        assert!(painted(&window, prompt).is_some(), "{prompt}");
        go_to(&mut window, &Id::View(InView::Message));
        window.text("Now?");
        rest(&mut window);
        assert!(
            !painted(&window, prompt).is_some(),
            "nothing stands over the text"
        );
        window.press(key, held);
        rest(&mut window);
        let what = format!("{key:?} with {held:?}, answering: {is_answering}");
        assert_eq!(sending(&window), on_its_way, "{what}");
        assert_eq!(window.app().app.state().draft(), left, "{what}");
        // Held down or pressed again, it does no more.
        window.press(key, held);
        rest(&mut window);
        assert_eq!(sending(&window).len(), on_its_way.len(), "{what}, again");
    }
    // What an input method composes is taken by its own Enter, which sends nothing.
    keeps(&Held::default());
    let mut window = at(1280.0);
    go_to(&mut window, &Id::View(InView::Message));
    window.compose("\u{6771}\u{4eac}");
    rest(&mut window);
    assert_eq!(sending(&window), []);
    assert_eq!(window.app().app.state().draft(), "\u{6771}\u{4eac}");
}

/// Enter while the message before is on its way says why it can't be sent, clear of the field. What is typed on goes in, and
/// ends that; so does the end of its reason.
#[test]
fn a_refused_enter_says_why_clear_of_the_field_until_a_person_types_on_or_it_holds_no_more() {
    let why = "The message before is still being sent.";
    for width in [1280.0, 390.0] {
        for types_on in [true, false] {
            keeps(&Held::default());
            let mut window = at(width);
            let post = send(&mut window, "Before?");
            let message = Id::View(InView::Message);
            go_to(&mut window, &message);
            window.text("Now");
            rest(&mut window);
            assert!(!painted(&window, why).is_some());
            press(&mut window, Key::Enter);
            assert!(painted(&window, why).is_some());
            let place = |is_it: fn(&Id) -> bool| {
                let mut places = window.app().places();
                places.find(|(id, ..)| is_it(id)).unwrap().1
            };
            let over = place(|id| matches!(id, Id::Refused(_)));
            let field = place(|id| *id == Id::View(InView::Message));
            assert!(over.bottom <= field.top, "{over:?} over {field:?}");
            window.point(over.center());
            rest(&mut window);
            assert!(
                painted(&window, why).is_some(),
                "a pointer is no reason to go"
            );
            if types_on {
                window.text(" and then");
                rest(&mut window);
            } else {
                hear(&mut window, &post, [Heard::Started]);
            }
            assert!(!painted(&window, why).is_some(), "types on: {types_on}");
            window.text("?");
            rest(&mut window);
            let draft = window.app().app.state().draft();
            assert_eq!(draft, if types_on { "Now and then?" } else { "Now?" });
            let control = window.app().page().find(&message).unwrap();
            assert_eq!(control.refused, None);
        }
    }
}

#[test]
fn an_answer_goes_on_while_another_view_shows() {
    keeps(&Held::default());
    let mut window = at(1280.0);
    let post = send(&mut window, "Why?");
    hear(
        &mut window,
        &post,
        [Heard::Started, takes("Why?"), says("Because ")],
    );
    let session = window.app().app.state().location();
    let elsewhere = Location::Context(SHARE.parse().unwrap());
    window.app_mut().app.ask(Command::Open(elsewhere));
    hear(&mut window, &post, [says("it *is*")]);
    let listens = window.app().app.state().listens();
    assert!(listens.contains(&post), "it is still listened to");
    window.app_mut().app.ask(Command::Open(session));
    hear(&mut window, &post, [says(" so.")]);
    assert_eq!(titles(&window), ["User", "Assistant Streaming"]);
    assert_eq!(said(&window)[1].2, "Because it is so.");
}

/// A person tries the other layout, and goes back, with an answer under way and a question half written.
#[test]
fn an_answer_goes_on_and_a_question_stays_as_the_layout_changes() {
    for width in [1280.0, 390.0] {
        keeps(&Held::default());
        let mut window = at(width);
        let post = send(&mut window, "Why?");
        let begins = [Heard::Started, takes("Why?"), says("Because")];
        hear(&mut window, &post, begins);
        go_to(&mut window, &Id::View(InView::Message));
        window.text("And");
        let place = state(&window).location();
        let (mut answer, mut draft) = ("Because".to_owned(), "And".to_owned());
        for (layout, more, typed) in [
            (Layout::Places, " it", " then"),
            (Layout::Standard, " is so.", " what?"),
        ] {
            support::lay_out(&mut window, layout);
            rest(&mut window);
            assert_eq!(
                support::declared(&window, Region::Areas).is_some(),
                layout == Layout::Places
            );
            assert!(state(&window).listens().contains(&post), "{layout:?}");
            // Each goes on where it was: the answer in its message, the person in the field.
            hear(&mut window, &post, [says(more)]);
            window.text(typed);
            rest(&mut window);
            answer.push_str(more);
            draft.push_str(typed);
            assert_eq!(said(&window)[1].2, answer, "{layout:?}");
            assert_eq!(state(&window).draft(), draft, "{layout:?}");
            assert_eq!(state(&window).location(), place);
            support::whole(&window, &Id::View(InView::Stop));
        }
        let posts = state(&window).listens().into_iter();
        let posts = posts.filter(|it| matches!(it.source, Source::Message(..)));
        assert_eq!(posts.collect::<Vec<_>>(), [post], "nothing else was sent");
    }
}

/// Presses a button of a message that wasn't sent.
fn act_on(window: &mut Shown, of: usize, act: Act) {
    let id = state(window).unsent().nth(of).unwrap().id();
    go_to(window, &Id::View(InView::Unsent(id, act)));
    press(window, Key::Enter);
}

/// What was refused while a person writes on stands over the field with why, and what they are typing isn't touched. By
/// its buttons it goes into the field, or away, and the focus stays where they can go on.
#[test]
fn what_was_not_sent_stands_over_the_message_that_is_being_written() {
    for width in [1280.0, 390.0] {
        keeps(&Held::default());
        let mut window = at(width);
        let text = "Who signed?\nAnd\nwho\npaid?\nAnd when?";
        for words in [text, "Why?"] {
            let post = send(&mut window, words);
            let screen = &mut window.app_mut().app;
            screen.ask(Command::Write(Field::Message, "half a".to_owned()));
            let refused: Problem = serde_json::from_str(&problem(422, "too long", "").1).unwrap();
            let error = Error::Service(ServiceError::Refused(refused));
            hear(&mut window, &post, [Heard::Refused(Trouble::Failed(error))]);
        }
        let ids: Vec<_> = window
            .app()
            .app
            .state()
            .unsent()
            .map(|it| it.id())
            .collect();
        let begins = "Who signed?\nAnd\nwho\npaid?\u{2026}";
        let first = support::declared(&window, Region::Unsent(ids[0])).unwrap();
        assert_eq!(
            first,
            format!("{begins}\nT: too long."),
            "it is told as it shows"
        );
        window.rest();
        let [first, second] = [begins, "Why?"].map(|it| painted(&window, it).unwrap());
        assert!(first.bottom < second.top, "in the order they were sent");
        assert_eq!(
            support::declared(&window, Region::Failure),
            None,
            "the draft is none of them"
        );
        let edit = Id::View(InView::Unsent(ids[0], Act::Edit));
        let edit = window.app().page().find(&edit).unwrap();
        assert_eq!(edit.about.as_deref(), Some(begins), "it says of which");

        act_on(&mut window, 1, Act::Discard);
        act_on(&mut window, 0, Act::Edit);
        let state = window.app().app.state();
        assert_eq!(state.draft(), format!("{text}\n\nhalf a"));
        assert_eq!(window.app().focus(), Some(&Id::View(InView::Message)));
        let left = support::declared(&window, Region::Unsent(ids[1])).unwrap();
        assert_eq!(left, format!("Why?\n{DISCARDED}"));
        assert_eq!(
            support::declared(&window, Region::Failure).as_deref(),
            Some("T: too long.")
        );
    }
}

/// What is said of a message that the person discarded, which is how long they can put it back.
const DISCARDED: &str = "Discarded. It goes for good once you send a message or leave the session.";

/// The session that a person writes in is gone. What they wrote shows there, whole, and starts a new one.
#[test]
fn what_was_written_in_a_session_that_is_gone_shows_there_and_is_sent_as_a_new_one() {
    for width in [1280.0, 390.0] {
        keeps(&Held::default());
        let mut window = at(width);
        let message = Id::View(InView::Message);
        go_to(&mut window, &message);
        window.text("One\nTwo\nThree\nFour\nFive");
        rest(&mut window);
        let feed = window.app_mut().app.feed_mut();
        feed.answer = gone;
        feed.state.run(Command::Reload).unwrap();
        rest(&mut window);
        window.rest();
        let draft = "One\nTwo\nThree\nFour\nFive";
        assert!(painted(&window, draft).is_some());
        let why = "The session is gone, so this wasn't sent.";
        assert!(painted(&window, why).is_some());
        let field = window.app().page().find(&message);
        assert_eq!(field, None, "there is nobody to write to");
        assert_eq!(window.app().focus(), Some(&Id::View(InView::Top)));
        act_on(&mut window, 0, Act::Copy);
        assert_eq!(window.copied().as_deref(), Some(draft));
        act_on(&mut window, 0, Act::Anew);
        let state = window.app().app.state();
        let to = Address::New(SHARE.parse().unwrap());
        assert_eq!(state.sent_to(to).map(NewMessage::text), Some(draft));
        assert!(matches!(state.location(), Location::Sessions(_)));
    }
}

fn is_post(listen: &Listen) -> bool {
    matches!(listen.source, Source::Message(..))
}

/// This many messages refused while the next was written.
fn refuse(window: &mut Shown, count: usize) {
    for _ in 0..count {
        let number = window.app().app.state().unsent().count();
        let post = send(window, &format!("Number {number}\nof several"));
        let screen = &mut window.app_mut().app;
        screen.ask(Command::Write(Field::Message, "half a".to_owned()));
        let error = refused_by_the_service();
        hear(window, &post, [Heard::Refused(Trouble::Failed(error))]);
    }
}

fn refused_by_the_service() -> Error {
    let (_, body) = problem(422, "the message is too long", "");
    let refused: Problem = serde_json::from_str(&body).unwrap();
    Error::Service(ServiceError::Refused(refused))
}

/// They scroll by themselves, and a finger rests on them as another comes.
#[test]
fn an_unsent_message_comes_into_view_once_a_finger_lifts() {
    keeps(&Held::default());
    let mut window = at(1280.0);
    refuse(&mut window, 4);
    window.rest();
    let place = support::shows(&window, &Id::Region(Region::Beside));
    window.finger(place.center(), true);
    window.frame();
    refuse(&mut window, 1);
    for _ in 0..5 {
        window.frame();
    }
    let ids = window.app().app.state().unsent().map(|it| it.id());
    let last = Id::View(InView::Unsent(ids.last().unwrap(), Act::Discard));
    assert!(window.app().whole(&last).is_none(), "it is held");
    window.finger(place.center(), false);
    rest(&mut window);
    assert!(window.app().whole(&last).is_some(), "it lifts");
}

/// The second Enter of a double press does nothing: the focus isn't on what else can be done, and after Edit, where it is
/// in the draft, what is there isn't sent.
#[test]
fn a_second_enter_on_a_button_of_an_unsent_message_does_nothing() {
    for (act, count) in [
        (Act::Again, 1),
        (Act::Again, 3),
        (Act::Edit, 3),
        (Act::Copy, 3),
        (Act::Discard, 1),
        (Act::Discard, 3),
    ] {
        keeps(&Held::default());
        let mut window = at(1280.0);
        refuse(&mut window, count);
        let state = &mut window.app_mut().app.feed_mut().state;
        for wait in state.waits_for() {
            if matches!(wait.request, Request::Pause(_)) {
                state.answer(&wait, Answer::Paused);
            }
        }
        act_on(&mut window, 0, act);
        let after = |window: &Shown| {
            let state = window.app().app.state();
            let unsent = state.unsent().map(|it| (it.id(), it.is_discarded()));
            let unsent: Vec<_> = unsent.collect();
            (unsent, state.draft().to_owned(), state.listens())
        };
        let once = after(&window);
        press(&mut window, Key::Enter);
        assert_eq!(after(&window), once, "{act:?}, {count}");
        let is_there = window.app().focus() == Some(&Id::View(InView::Message));
        assert_eq!(is_there, act == Act::Edit, "{act:?}, {count}");
    }
}

/// Whichever of them it is, and wherever the session is: a double press on Discard takes the one it is on.
#[test]
fn a_double_press_on_discard_takes_one_message_which_can_be_put_back() {
    for (width, is_gone) in [
        (1280.0, false),
        (390.0, false),
        (1280.0, true),
        (390.0, true),
    ] {
        for of in 0..3 + usize::from(is_gone) {
            keeps(&Held::default());
            let mut window = at(width);
            window.resize((width, 2000.0));
            refuse(&mut window, 3);
            if is_gone {
                let feed = window.app_mut().app.feed_mut();
                feed.answer = gone;
                feed.state.run(Command::Reload).unwrap();
                rest(&mut window);
            }
            window.rest();
            let ids: Vec<_> = window
                .app()
                .app
                .state()
                .unsent()
                .map(|it| it.id())
                .collect();
            let discard = |of: usize| Id::View(InView::Unsent(ids[of], Act::Discard));
            let at = support::whole(&window, &discard(of)).center();
            window.click(at);
            rest(&mut window);
            window.click(at);
            rest(&mut window);
            let left = (0..ids.len()).filter(|it| window.app().whole(&discard(*it)).is_some());
            assert_eq!(left.count(), ids.len() - 1, "{width}, {is_gone}, {of}");
            let said = support::declared(&window, Region::Unsent(ids[of])).unwrap();
            assert!(said.ends_with(&format!("\n{DISCARDED}")), "{said}");
            assert!(painted(&window, DISCARDED).is_some());
            let back = Id::View(InView::Unsent(ids[of], Act::PutBack));
            let back = support::whole(&window, &back);
            assert!(!back.contains(at), "{back:?} is under {at:?}");
            // Pressed twice, that sends nothing either.
            window.click(back.center());
            rest(&mut window);
            window.click(back.center());
            rest(&mut window);
            let state = window.app().app.state();
            assert!(state.unsent().all(|it| !it.is_discarded()));
            assert_eq!(state.unsent().count(), ids.len());
            assert_eq!(state.listens().iter().filter(|it| is_post(it)).count(), 0);
        }
    }
}

/// However many weren't sent, the field shows whole as they come and as a person types in it, and wherever the focus is if
/// it does without them. They scroll by themselves, and the last that came shows.
#[test]
fn the_message_being_written_stays_in_view_whatever_was_not_sent() {
    let message = Id::View(InView::Message);
    for (width, height, size) in [
        (390.0, 500.0, TextSize::Largest),
        (390.0, 720.0, TextSize::default()),
        (1280.0, 720.0, TextSize::default()),
    ] {
        for is_typing in [true, false] {
            keeps(&Held::default());
            let mut from = on_session();
            from.left.settings = Settings::default().with(Setting::TextSize(size));
            let mut window = open(from, service, width);
            window.resize((width, height));
            rest(&mut window);
            if is_typing {
                go_to(&mut window, &message);
                window.text("half a");
                rest(&mut window);
            }
            let line = support::extent(&window, &message);
            if line.top > height {
                // So low and at that text it doesn't show with none of them either, until the focus goes to it.
                assert_eq!((height, is_typing), (500.0, false));
                continue;
            }
            for count in 1..=5 {
                refuse(&mut window, 1);
                window.rest();
                let view = support::whole(&window, &Id::Region(Region::View));
                let field = window.app().extent(&message);
                assert!(
                    window.app().whole(&message).is_some(),
                    "{width} by {height}, {is_typing}, {count}: {field:?} in {view:?}"
                );
                let ids = window.app().app.state().unsent().map(|it| it.id());
                let last = Id::View(InView::Unsent(ids.last().unwrap(), Act::Discard));
                let shows = window.app().whole(&last).is_some();
                assert!(height < 600.0 || shows, "{width}, {count}: it is cut");
                if is_typing {
                    window.text("x");
                    rest(&mut window);
                    assert_eq!(window.app().focus(), Some(&message));
                }
            }
        }
    }
}

/// How the focus came to the message, as an answer ends with a draft written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// It was on Stop, which goes with the answer.
    Fell,
    /// So it was, and the person changes the draft since.
    FellAndTyped,
    /// It was there already.
    WasThere,
    /// The person took it there from Stop.
    Went,
}

/// The time goes by in which nothing is sent that a person can't have seen yet.
fn pause(window: &mut Shown) -> usize {
    let state = &mut window.app_mut().app.feed_mut().state;
    let waits = state.waits_for().into_iter();
    let pauses: Vec<_> = waits
        .filter(|it| matches!(it.request, Request::Pause(_)))
        .collect();
    for wait in &pauses {
        state.answer(wait, Answer::Paused);
    }
    rest(window);
    pauses.len()
}

/// The answer ends as a person goes to stop it, and the message being written has the focus then. An Enter for Stop isn't to
/// send that, whether a frame has shown it or not. Whoever writes on, or went there, sends at once.
#[test]
fn a_key_for_stop_never_sends_the_draft_as_the_answer_ends() {
    for came in [Came::Fell, Came::FellAndTyped, Came::WasThere, Came::Went] {
        for key in [ENTER, URGENT] {
            for frames in [0, 1, 3] {
                let case = format!("{came:?}, {key:?}, {frames} frames");
                keeps(&Held::default());
                let mut window = at(1280.0);
                let post = send(&mut window, "Before?");
                hear(&mut window, &post, [Heard::Started, takes("Before?")]);
                go_to(&mut window, &Id::View(InView::Message));
                window.text("Later");
                rest(&mut window);
                if came != Came::WasThere {
                    window.tab(false);
                    rest(&mut window);
                    assert_eq!(window.app().focus(), Some(&Id::View(InView::Stop)));
                }
                if came == Came::Went {
                    window.tab(true);
                    rest(&mut window);
                }
                let state = &mut window.app_mut().app.feed_mut().state;
                for heard in [
                    says("So."),
                    commits(),
                    Heard::Update(Update::Ended(Ending::Done)),
                ] {
                    state.hear(&post, heard);
                }
                for _ in 0..frames {
                    window.frame();
                }
                if came == Came::FellAndTyped {
                    window.text("!");
                    window.frame();
                }
                window.press(key.0, key.1);
                rest(&mut window);
                assert_eq!(window.app().focus(), Some(&Id::View(InView::Message)));
                let words = match came {
                    Came::FellAndTyped => "Later!",
                    _ => "Later",
                };
                if came == Came::Fell {
                    assert_eq!(sending(&window), [], "{case}");
                    assert_eq!(window.app().app.state().draft(), words, "{case}");
                    assert_eq!(pause(&mut window), 1, "{case}");
                    window.press(key.0, key.1);
                    rest(&mut window);
                }
                assert_eq!(sending(&window), [(words.to_owned(), false)], "{case}");
            }
        }
    }
}

/// It holds the message's own keys alone: a click on what sends, or on what is done with another message, is for that.
#[test]
fn a_click_within_the_time_that_the_keys_are_held_does_what_it_is_on() {
    for by_send in [true, false] {
        keeps(&Held::default());
        let mut window = at(1280.0);
        refuse(&mut window, 1);
        pause(&mut window);
        let post = send(&mut window, "Before?");
        hear(&mut window, &post, [Heard::Started, takes("Before?")]);
        go_to(&mut window, &Id::View(InView::Message));
        window.text("Later");
        rest(&mut window);
        window.tab(false);
        rest(&mut window);
        let ended = Heard::Update(Update::Ended(Ending::Done));
        hear(&mut window, &post, [says("So."), commits(), ended]);
        let unsent = state(&window).unsent().next().unwrap().id();
        let on = match by_send {
            true => InView::Send,
            false => InView::Unsent(unsent, Act::Discard),
        };
        // Past the time after Stop has gone in which a press on Send is for nothing.
        for _ in 0..8 {
            window.frame();
        }
        let place = support::whole(&window, &Id::View(on));
        window.click(place.center());
        rest(&mut window);
        if by_send {
            assert_eq!(sending(&window), [("Later".to_owned(), false)]);
        } else {
            assert!(state(&window).unsent().next().unwrap().is_discarded());
        }
        assert_eq!(pause(&mut window), 1, "the time goes on");
    }
}

/// Has the answer end as the person goes to stop it, and an Enter for that refused.
fn refused_as_it_ends(window: &mut Shown) {
    let post = send(window, "Before?");
    hear(window, &post, [Heard::Started, takes("Before?")]);
    go_to(window, &Id::View(InView::Message));
    window.text("Later");
    rest(window);
    window.tab(false);
    rest(window);
    assert_eq!(window.app().focus(), Some(&Id::View(InView::Stop)));
    let ended = Heard::Update(Update::Ended(Ending::Done));
    hear(window, &post, [says("So."), commits(), ended]);
    press(window, Key::Enter);
}

fn told_why(window: &Shown) -> Option<Rect> {
    let mut places = window.app().places();
    let own = places.find(|it| matches!(it.0, Id::Refused(_)));
    own.map(|it| it.1)
}

/// Clicks a control as why the last key did nothing is told, and has turned the wheel to it where it was out of view.
/// The control is on top as the button goes down, and that ends what is told, which has stood for a while.
fn click_as_told(window: &mut Shown, on: &Id, case: &str) {
    let case = format!("{on:?} at {case}");
    for _ in 0..20 {
        window.frame();
    }
    let told = told_why(window).unwrap();
    for (id, place, _) in window.app().places() {
        let both = place.cut(&told);
        let is_next = matches!(
            id,
            Id::View(InView::Message | InView::Send | InView::Stop | InView::Unsent(..))
        );
        let is_clear = !is_next || both.width() <= 0.0 || both.height() <= 0.0;
        assert!(is_clear, "{told:?} is over {id:?} at {place:?}, {case}");
    }
    for points in [-24.0, 24.0] {
        for _ in 0..40 {
            if window.app().whole(on).is_none() {
                let list = support::shows(window, &Id::Region(Region::Beside));
                window.point(list.center());
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                rest(window);
            }
        }
    }
    let at = support::whole(window, on).center();
    let under = window.app().places().filter(|it| it.1.contains(at));
    let is_on_top = under.last().is_some_and(|it| it.0 == on);
    assert!(is_on_top, "something is over {case}");
    window.click(at);
    rest(window);
    assert_eq!(told_why(window), None, "{case}");
}

/// Why a key did nothing is told over the page, and what a person clicks next is where they look: at the message to send, or
/// at one beside it that wasn't sent. What is told lies over none of these, or it would take the click.
#[test]
fn a_click_after_a_refused_enter_reaches_what_it_is_on() {
    for (width, high) in [(320.0, 568.0), (390.0, 720.0), (1280.0, 720.0)] {
        for text in [TextSize::default(), TextSize::Largest] {
            let open = |unsent| {
                keeps(&Held::default());
                let mut from = on_session();
                from.left.settings = Settings::default().with(Setting::TextSize(text));
                let mut window = support::open_at(from, service as Answers, (width, high));
                refuse(&mut window, unsent);
                pause(&mut window);
                window
            };
            let case = format!("{width} by {high}, {text:?}");
            for act in [
                None,
                Some(Act::Discard),
                Some(Act::Again),
                Some(Act::Edit),
                Some(Act::Copy),
            ] {
                for unsent in [1, 2] {
                    let mut window = open(unsent);
                    refused_as_it_ends(&mut window);
                    let last = state(&window).unsent().last().unwrap();
                    let (last, text) = (last.id(), last.text().to_owned());
                    let on = act.map_or(InView::Send, |act| InView::Unsent(last, act));
                    click_as_told(&mut window, &Id::View(on), &case);
                    let sent = sending(&window);
                    let now = state(&window);
                    let is_done = match act {
                        None => sent == [("Later".to_owned(), false)],
                        Some(Act::Again) => sent == [(text, false)],
                        Some(Act::Edit) => now.draft().contains(&text),
                        Some(Act::Copy) => window.copied() == Some(text),
                        _ => now.unsent().any(|it| it.id() == last && it.is_discarded()),
                    };
                    assert!(is_done, "{act:?} with {unsent}, {case}");
                }
            }
            for unsent in [0, 1] {
                let mut window = open(unsent);
                send(&mut window, "Before?");
                go_to(&mut window, &Id::View(InView::Message));
                window.text("Now");
                rest(&mut window);
                press(&mut window, Key::Enter);
                click_as_told(&mut window, &Id::View(InView::Stop), &case);
                assert_eq!(sending(&window), [], "{case}");
            }
        }
    }
}

/// Under a dialog no message can be sent, and what is told doesn't go up from there over the dialog's own buttons.
#[test]
fn what_is_refused_in_a_dialog_is_told_where_it_is_without_unsent_messages() {
    for width in [320.0, 1280.0] {
        let told = [0, 1].map(|unsent| {
            keeps(&Held::default());
            let mut window = at(width);
            refuse(&mut window, unsent);
            pause(&mut window);
            let screen = &mut window.app_mut().app;
            screen.ask(Command::ShowSettings);
            assert!(screen.state().dialog().is_some());
            screen.ask(Command::Forward);
            rest(&mut window);
            told_why(&window).unwrap()
        });
        assert_eq!(told[0], told[1], "{width}");
    }
}

/// What becomes of the message before as a person sends the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Before {
    /// Its answer begins, and Send is in Stop's place.
    Begins,
    /// Its answer ends, and Stop was in Send's place.
    Ends,
    /// It isn't sent, and Send can be used again.
    Fails,
}

/// To send, to queue and to interrupt are one thing that a person means, so Enter sends the message whichever it is by then.
/// A click is for nothing where Stop has come to Send's place, or gone from it, before a frame showed that and within 120 ms
/// after, whichever of the two it is on by then: it was likely for the other (Jaime, 2026-12-25). And it is lost where Send
/// moves from under the pointer with the button down, as it does where the message before fails: Stop goes from beside it.
#[test]
fn what_sends_a_message_does_as_the_answer_before_begins_or_ends() {
    for before in [Before::Begins, Before::Ends, Before::Fails] {
        for (is_key, is_begun, frames) in [
            (true, false, 0),
            (true, false, 1),
            (false, false, 0),
            (false, false, 1),
            // A frame takes a sixtieth of a second.
            (false, false, 7),
            (false, false, 8),
            (false, true, 0),
            (false, true, 1),
        ] {
            let case = format!("{before:?}, key: {is_key}, begun: {is_begun}, {frames} frames");
            keeps(&Held::default());
            let mut window = at(1280.0);
            let post = send(&mut window, "Before?");
            let begins = [Heard::Started, takes("Before?")];
            if before == Before::Ends {
                hear(&mut window, &post, begins.clone());
            }
            go_to(&mut window, &Id::View(InView::Message));
            window.text("Later");
            rest(&mut window);
            let (was, is) = match before {
                Before::Begins => (InView::Send, InView::Stop),
                Before::Ends => (InView::Stop, InView::Send),
                Before::Fails => (InView::Send, InView::Send),
            };
            let place = support::whole(&window, &Id::View(was.clone())).center();
            window.point(place);
            if is_begun {
                window.button(place, false, true);
                window.frame();
            }
            let heard = match before {
                Before::Begins => begins.to_vec(),
                Before::Ends => {
                    let ended = Heard::Update(Update::Ended(Ending::Done));
                    vec![says("So."), commits(), ended]
                }
                Before::Fails => vec![Heard::Refused(Trouble::Failed(refused_by_the_service()))],
            };
            for heard in heard {
                window.app_mut().app.feed_mut().state.hear(&post, heard);
            }
            for _ in 0..frames {
                window.frame();
            }
            if is_key {
                window.press(ENTER.0, ENTER.1);
            } else {
                let place = match is_begun || frames == 0 {
                    true => place,
                    false => support::whole(&window, &Id::View(is.clone())).center(),
                };
                window.point(place);
                if !is_begun {
                    window.button(place, false, true);
                }
                window.button(place, false, false);
            }
            rest(&mut window);
            let later = ("Later".to_owned(), false);
            let is_settled = !is_begun && frames == 8;
            let is_sent = is_key || was == is && frames == 0 || is == InView::Send && is_settled;
            let count = sending(&window).iter().filter(|it| **it == later).count();
            assert_eq!(count, usize::from(is_sent), "{case}");
            let is_stopped = before == Before::Begins && is_settled;
            let goes_on = sending(&window).iter().any(|it| it.0 == "Before?");
            assert_eq!(goes_on, before == Before::Begins && !is_stopped, "{case}");
        }
    }
}

/// A person who double-clicks Stop has what they wrote stay, though Send is there by the second press, and though the answer
/// ended before the first. The click after that sends it.
#[test]
fn a_double_click_on_stop_sends_no_draft() {
    for has_ended in [false, true] {
        keeps(&Held::default());
        let mut window = at(1280.0);
        let post = send(&mut window, "Before?");
        hear(&mut window, &post, [Heard::Started, takes("Before?")]);
        go_to(&mut window, &Id::View(InView::Message));
        window.text("Later");
        for _ in 0..20 {
            window.frame();
        }
        let place = support::whole(&window, &Id::View(InView::Stop)).center();
        if has_ended {
            let ended = Heard::Update(Update::Ended(Ending::Done));
            for heard in [says("So."), commits(), ended] {
                window.app_mut().app.feed_mut().state.hear(&post, heard);
            }
        }
        for (frames, is_sent) in [(0, false), (12, false), (1, true)] {
            for _ in 0..frames {
                window.frame();
            }
            if frames > 0 {
                let on = support::whole(&window, &Id::View(InView::Send));
                assert!(on.contains(place), "{on:?} isn't where Stop was");
            }
            window.point(place);
            window.button(place, false, true);
            window.button(place, false, false);
            window.frame();
            let later = sending(&window).iter().any(|it| it.0 == "Later");
            assert_eq!(later, is_sent, "ended: {has_ended}, after {frames} frames");
        }
    }
}

/// A list and a session say that they are tried again where the button stands, which stays with the focus and all beneath it.
#[test]
fn what_reads_a_list_or_a_session_again_stays_as_it_is_while_it_tries() {
    let largest = *TextSize::ALL.last().unwrap();
    let again = Id::View(InView::Reload);
    let list = Location::read(&format!("/contexts/{SHARE}"));
    let whole: Answers = |request| match request {
        Request::Session(..) => service(request),
        _ => crate::items::many(request),
    };
    let away: Answers = |request| {
        let is_own = matches!(request, Request::Session(..) | Request::Covered(..));
        is_own.then(|| request.failed(Error::Service(ServiceError::Timeout)))
    };
    keeps(&Held {
        turns: vec![fixture::turn(1, &[asked("go"), answered("done")])],
        ..Held::default()
    });
    for (width, text) in [(1280.0, TextSize::default()), (390.0, largest)] {
        for (location, name) in [
            (list.clone(), "Try again"),
            (on_session().location, "Read the session again"),
        ] {
            let mut window = open(start(location, text), whole, width);
            window.resize((width, 900.0));
            window.app_mut().app.feed_mut().answer = away;
            window.app_mut().app.ask(Command::Reload);
            rest(&mut window);
            support::tries_again(&window, &again, name, false);
            go_to(&mut window, &again);
            let places = |window: &Shown| -> Vec<(Id, Rect)> {
                let all = window.app().places().map(|it| (it.0.clone(), it.1));
                all.collect()
            };
            let before = places(&window);
            for (service, tries) in [(silent as Answers, true), (away, false)] {
                window.app_mut().app.feed_mut().answer = service;
                if tries {
                    press(&mut window, Key::Enter);
                }
                rest(&mut window);
                support::tries_again(&window, &again, name, tries);
                assert_eq!(window.app().focus(), Some(&again), "{name} at {width}");
                assert_eq!(places(&window), before, "{name} at {width}");
            }
        }
    }
}
