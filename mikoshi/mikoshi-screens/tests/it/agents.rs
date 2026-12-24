//! The sub-agents of a session on the screen: the choice of whose side shows, where a person comes to on each, what the main
//! agent is told of them, and what is said where one takes no message.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{Bare, open, overlaps};
use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::id::{ContextId, SubagentId};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::{self, ROOT, SHARE, context, occurrence};
use mikoshi_fixture::chat::{
    self as fixture, AGENT, Held, SESSION, answered, asked, called, child, child_transcript,
    launched, numbered, reported, returned,
};
use mikoshi_screens::Screen;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Command};
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source};
use mikoshi_state::settings::{Setting, Settings, TextSize};
use mikoshi_state::state::Start;
use native_own::Window;
use native_toolkit::contract::{Driver, Mark};
use native_toolkit::controls::aria::Action;
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{App, Rect, Wheel, node_id};
use std::cell::{Cell, RefCell};

type Shown = Window<Screen<Bare>>;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000011";
const START: &str = r#"{"target":"share","instruction":"survey","name":"Survey"}"#;
const MESSAGE: Id = Id::View(InView::Message);
const AGENTS: Id = Id::View(InView::Agent);

thread_local! {
    /// The session as it is read.
    static KEPT: RefCell<String> = const { RefCell::new(String::new()) };
    /// How many turns each sub-agent has, or none where they aren't answered.
    static TURNS: Cell<Option<u32>> = const { Cell::new(Some(1)) };
    /// How each stands, as its own side is read.
    static STANDS: Cell<&'static str> = const { Cell::new("running") };
    /// Whether each saved an analysis.
    static SAVES: Cell<bool> = const { Cell::new(false) };
}

fn keeps(held: &Held) {
    KEPT.with_borrow_mut(|kept| *kept = fixture::transcript(SESSION, held));
}

/// Turns of a question and an answer, each with whose it is.
fn turns(of: &str, count: u32) -> Vec<String> {
    let turns = (1..=count).map(|seq| {
        let said = [
            asked(&format!("Question {seq} of {of}?")),
            answered(&format!("Answer {seq} of {of}.")),
        ];
        fixture::turn(seq, &said)
    });
    turns.collect()
}

fn service(request: &Request) -> Option<Answer> {
    Some(match request {
        Request::Session(..) => {
            let read = KEPT.with_borrow(|kept| serde_json::from_str(kept).unwrap());
            Answer::Session(Box::new(Ok(read)))
        }
        Request::Subagent(_, _, agent) => {
            let id = agent.to_string();
            let turns = turns(&id, TURNS.get()?);
            let mut own = child(&id, &format!("call-{id}"), SHARE, STANDS.get());
            if SAVES.get() {
                own = own.replace(r#""item_id":null"#, &format!(r#""item_id":"{ITEM}""#));
            }
            let read = serde_json::from_str(&child_transcript(&own, &turns)).unwrap();
            Answer::Subagent(Box::new(Ok(read)))
        }
        Request::Path(_) => {
            let way = [answers::root(), context(SHARE, ROOT, "share")];
            let way = way.map(|it| serde_json::from_str(&it).unwrap());
            Answer::Path(Ok(Path::try_from(way.to_vec()).unwrap()))
        }
        _ => return None,
    })
}

fn side(agent: Option<&str>) -> Location {
    Location::Session {
        context: SHARE.parse().unwrap(),
        session: SESSION.parse().unwrap(),
        agent: agent.map(|it| it.parse().unwrap()),
    }
}

fn at(location: Location, width: f32) -> Shown {
    sized(location, width, TextSize::default())
}

fn sized(location: Location, width: f32, text: TextSize) -> Shown {
    let mut start = Start {
        location,
        is_wide: width > 700.0,
        ..Start::in_zone(Zone::UTC)
    };
    start.left.settings = Settings::default().with(Setting::TextSize(text));
    let mut window = open(start, service, width);
    rest(&mut window);
    window
}

/// Has it come to rest, which it doesn't while an answer comes: its indicator moves.
fn rest(window: &mut Shown) {
    window.frame();
    window.frame();
    let state = window.app().app.state();
    let chat = state.shown_chat().map(|it| state.standing(it.id()));
    if chat != Some(Standing::Answering) && chat != Some(Standing::Sending) {
        window.rest();
    }
}

fn told(window: &Shown, region: Region) -> Option<String> {
    let page = window.app().page();
    page.find(&Id::Region(region)).map(|it| it.name)
}

/// What is painted in the conversation, each with its place.
fn picture(window: &Shown) -> Vec<(String, Rect)> {
    let mut places = window.app().places();
    let talk = Id::Region(Region::Conversation);
    let place = places.find(|(id, ..)| **id == talk).unwrap().1;
    let words = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Text(text) if place.contains(text.rect.center()) => {
            Some((text.text.clone(), text.rect))
        }
        _ => None,
    });
    words.collect()
}

fn is_painted(window: &Shown, words: &str) -> bool {
    let mut texts = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Text(text) => Some(text.text.replace('\n', " ")),
        _ => None,
    });
    texts.any(|it| it.contains(words))
}

fn go_to(window: &mut Shown, id: &Id) {
    for _ in 0..80 {
        if window.app().focus() == Some(id) {
            return;
        }
        window.tab(false);
        rest(window);
    }
    panic!("Tab doesn't come to {id:?}");
}

/// Opens the list of agents, goes this many on, or back, from the one whose side shows, and chooses that one.
fn choose(window: &mut Shown, by: i32) {
    go_to(window, &AGENTS);
    window.press(Key::Enter, Modifiers::NONE);
    rest(window);
    let key = if by < 0 { Key::Up } else { Key::Down };
    for _ in 0..by.abs() {
        window.press(key, Modifiers::NONE);
        rest(window);
    }
    window.press(Key::Enter, Modifiers::NONE);
    rest(window);
}

/// What the closed select of agents shows: each text that is painted within it, with its place.
fn chosen(window: &Shown) -> Vec<(String, Rect)> {
    let place = window.app().whole(&AGENTS).unwrap();
    let marks = window.app().marks().iter();
    let own = marks.filter_map(|mark| match mark {
        Mark::Text(text) if place.contains(text.rect.center()) => {
            assert!(place.left <= text.rect.left && text.rect.right <= place.right);
            assert!(place.top <= text.rect.top && text.rect.bottom <= place.bottom);
            Some((text.text.clone(), text.rect))
        }
        _ => None,
    });
    own.collect()
}

fn scroll(window: &mut Shown, points: f32) {
    let mut places = window.app().places();
    let talk = Id::Region(Region::Conversation);
    let place = places.find(|(id, ..)| **id == talk).unwrap().1;
    drop(places);
    window.point(place.center());
    window.wheel(Wheel {
        points,
        ..Wheel::default()
    });
    rest(window);
}

fn hear(window: &mut Shown, post: &Listen, heard: impl IntoIterator<Item = Update>) {
    for update in heard {
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(post, Heard::Update(update));
    }
    rest(window);
}

/// Sends a message, and has its answer start.
fn send(window: &mut Shown, words: &str) -> Listen {
    go_to(window, &MESSAGE);
    window.text(words);
    window.press(Key::Enter, Modifiers::NONE);
    rest(window);
    let state = &mut window.app_mut().app.feed_mut().state;
    let mut posts = state.listens().into_iter();
    let post = posts
        .find(|it| matches!(it.source, Source::Message(..)))
        .unwrap();
    state.hear(&post, Heard::Started);
    post
}

fn agent() -> SubagentId {
    AGENT.parse().unwrap()
}

fn commits(agent: Option<SubagentId>) -> Update {
    Update::Committed {
        agent,
        citations: Vec::new(),
    }
}

fn says(agent: Option<SubagentId>, words: &str) -> Update {
    Update::Text {
        agent,
        delta: words.to_owned(),
    }
}

/// Each message of the conversation: its title and all that it says, folded or not.
fn said(window: &Shown) -> Vec<(String, String)> {
    let transcript = window.app().app.transcript();
    let messages = transcript.conversation().messages().iter();
    let messages = messages.map(|message| {
        let title = message.title().map(|title| title.words());
        let texts = message.blocks().iter().flat_map(|block| block.texts());
        let texts: Vec<String> = texts.map(|text| text.as_str().to_owned()).collect();
        (title.unwrap_or_default(), texts.join("\n"))
    });
    messages.collect()
}

/// Opens or folds a step, as a tool asks for it.
fn turn_over(window: &mut Shown, title: &str) {
    let messages = said(window).into_iter();
    let titles: Vec<String> = messages.map(|(title, _)| title).collect();
    let message = titles.iter().position(|it| it.starts_with(title)).unwrap();
    let transcript = window.app().app.transcript();
    let key = transcript.conversation().messages()[message].key;
    window.ask(Action::Click, native_toolkit::node_id(&Id::Fold(key)));
    rest(window);
}

/// It comes once, in the turn that has it, with the way to what it saved, and stays open as the session is read again. What
/// it cites is of its own side.
#[test]
fn a_sub_agent_s_answer_is_the_same_line_live_and_after_a_read() {
    let answer = "All quiet [h1].";
    let first = fixture::turn(1, &[asked("Before"), answered("So [h1].")]);
    let cites = format!(
        r#""citations":[{{"handle":"h1","occurrences":[{}]}}]"#,
        occurrence(ITEM, "output")
    );
    let first = first.replace(r#""citations":[]"#, &cites);
    keeps(&Held {
        turns: vec![first.clone()],
        ..Held::default()
    });
    let mut window = at(side(None), 1280.0);
    let post = send(&mut window, "Look.");
    let call = serde_json::from_str(&called("call-1", "start_subagent", START)).unwrap();
    let steps = [
        Update::Took {
            agent: None,
            message: numbered(61).parse().unwrap(),
            text: "Look.".to_owned(),
        },
        Update::Called { agent: None, call },
        Update::Started {
            agent: agent(),
            call: serde_json::from_str("\"call-1\"").unwrap(),
            target: SHARE.parse().unwrap(),
            name: Some("Survey".to_owned()),
        },
        Update::Returned {
            agent: None,
            call: serde_json::from_str("\"call-1\"").unwrap(),
            output: launched(AGENT, SHARE),
        },
        commits(None),
        says(Some(agent()), answer),
        commits(Some(agent())),
        Update::Finished {
            agent: agent(),
            status: serde_json::from_str("\"finished\"").unwrap(),
            item: Some(ITEM.parse().unwrap()),
        },
        says(None, "Done."),
    ];
    hear(&mut window, &post, steps);
    let title = "Sub-agent \u{201c}Survey\u{201d} finished";
    let own = |window: &Shown| {
        let all = said(window).into_iter();
        let own = all.filter(|(it, _)| it.starts_with("Sub-agent"));
        own.collect::<Vec<_>>()
    };
    let line = (title.to_owned(), format!("Saved analysis\n{answer}"));
    assert_eq!(own(&window), [(title.to_owned(), String::new())], "folded");
    turn_over(&mut window, title);
    assert_eq!(own(&window), [line]);
    assert!(is_painted(&window, answer));
    hear(&mut window, &post, [commits(None)]);
    let live = said(&window);
    let after = [
        first,
        fixture::turn(
            2,
            &[
                asked("Look."),
                called("call-1", "start_subagent", START),
                returned("call-1", &launched(AGENT, SHARE)),
            ],
        ),
        fixture::turn(
            3,
            &[reported(AGENT, SHARE, ITEM, answer), answered("Done.")],
        ),
    ];
    keeps(&Held {
        turns: after.to_vec(),
        children: vec![child(AGENT, "call-1", SHARE, "finished")],
        ..Held::default()
    });
    hear(&mut window, &post, [Update::Ended(Ending::Done)]);
    assert_eq!(said(&window), live, "after the read");
    assert!(is_painted(&window, answer), "it stays open");
    let mut fresh = at(side(None), 1280.0);
    turn_over(&mut fresh, title);
    assert_eq!(said(&fresh), live, "in another run");

    // Its links: to the analysis, and none by the main agent's handle.
    let ids = window.app().page().ids().into_iter();
    let links = ids.filter(|(_, id)| matches!(id, Id::Link(_))).count();
    assert_eq!(links, 2, "the main agent's citation, and the analysis");
    go_to(&mut window, &Id::Region(Region::Conversation));
    let mut to = None;
    for _ in 0..2 {
        while !matches!(window.app().focus(), Some(Id::Link(_)))
            || window.app().focus() == to.as_ref()
        {
            window.tab(false);
            rest(&mut window);
        }
        to = window.app().focus().cloned();
    }
    window.press(Key::Enter, Modifiers::NONE);
    rest(&mut window);
    let place = Location::Item {
        context: SHARE.parse().unwrap(),
        item: ITEM.parse().unwrap(),
    };
    assert_eq!(window.app().app.state().location(), place);
}

/// Why it ended without an answer is the service's to say, and comes with the read.
#[test]
fn a_sub_agent_that_failed_says_why_once_that_is_known_and_never_that_it_had_no_answer() {
    keeps(&Held {
        children: vec![child(AGENT, "call-1", SHARE, "running")],
        ..Held::default()
    });
    let mut window = at(side(None), 390.0);
    let post = send(&mut window, "Go on.");
    let failed = Update::Finished {
        agent: agent(),
        status: serde_json::from_str("\"failed\"").unwrap(),
        item: None,
    };
    hear(&mut window, &post, [failed, commits(None)]);
    turn_over(&mut window, "Sub-agent \u{201c}Survey\u{201d} failed");
    let last = |window: &Shown| said(window).pop().unwrap();
    let title = "Sub-agent \u{201c}Survey\u{201d} failed".to_owned();
    let untold = "Why is told once the session is read again.".to_owned();
    assert_eq!(last(&window), (title.clone(), untold));
    let why = "the sub-agent failed: *no* room";
    let report = reported(AGENT, SHARE, ITEM, "");
    let report = report
        .replace(r#""status":"finished""#, r#""status":"failed""#)
        .replace(r#""content":"""#, &format!(r#""error":"{why}""#));
    keeps(&Held {
        turns: vec![fixture::turn(1, &[report])],
        children: vec![child(AGENT, "call-1", SHARE, "failed")],
        ..Held::default()
    });
    hear(&mut window, &post, [Update::Ended(Ending::Done)]);
    assert_eq!(last(&window), (title, why.to_owned()));
}

/// More agents than the steps that a history keeps whole.
const MANY: u32 = 8;

/// Who goes through the agents stays at the choice of them, and comes to each where they left it: its place in what was
/// said, and what they were writing to it.
#[test]
fn each_agent_s_side_is_found_as_it_was_left() {
    TURNS.set(Some(40));
    let children = (1..=MANY).map(|it| {
        let id = numbered(it);
        child(&id, &format!("call-{id}"), SHARE, "running")
    });
    keeps(&Held {
        turns: turns("main", 40),
        children: children.collect(),
        ..Held::default()
    });
    for width in [1280.0, 390.0] {
        let mut window = at(side(None), width);
        let mut left = Vec::new();
        for of in 0..=MANY {
            if of > 0 {
                choose(&mut window, 1);
                assert_eq!(window.app().focus(), Some(&AGENTS), "{width}, {of}");
            }
            let at_the_end = picture(&window);
            scroll(&mut window, 300.0 * (of + 1) as f32);
            go_to(&mut window, &MESSAGE);
            window.text(&format!("to {of}"));
            rest(&mut window);
            let whose = match of {
                0 => "main".to_owned(),
                of => numbered(of),
            };
            let shows = picture(&window);
            assert!(shows.iter().any(|(it, _)| it.contains(&whose)), "{shows:?}");
            assert_ne!(shows, at_the_end, "it has scrolled");
            left.push(shows);
        }
        for of in (0..MANY).rev() {
            choose(&mut window, -1);
            let was = &left[of as usize];
            assert_eq!(&picture(&window), was, "{width}, {of}");
            let draft = window.app().app.state().draft().to_owned();
            assert_eq!(draft, format!("to {of}"), "{width}");
        }
        // By Back the same, and the focus is what it was at that step.
        window.travel(true, true);
        window.frame();
        rest(&mut window);
        assert_eq!(picture(&window), left[1], "{width}");
        assert_eq!(window.app().focus(), Some(&AGENTS));
    }
}

/// However many agents there are, and whichever was chosen, the choice is one line that says who it is and how it stands,
/// also in a window as low as a phone's with its keyboard up, at the largest text.
#[test]
fn the_choice_of_agent_is_one_line_with_who_it_is_and_how_it_stands() {
    let children = (1..=12).map(|it| {
        let id = numbered(it);
        child(&id, &format!("call-{id}"), SHARE, "running")
    });
    keeps(&Held {
        turns: turns("main", 40),
        children: children.collect(),
        ..Held::default()
    });
    let mut heights = Vec::new();
    for text in [TextSize::default(), TextSize::Largest] {
        for size in [(1280.0, 720.0), (390.0, 720.0), (390.0, 500.0)] {
            for agent in [None, Some(10)] {
                let of = format!("{text:?}, {size:?}, {agent:?}");
                let agent = agent.map(numbered);
                let mut window = sized(side(agent.as_deref()), size.0, text);
                window.resize(size);
                rest(&mut window);
                let [(shown, place)] = &chosen(&window)[..] else {
                    panic!("{of}: {:?}", chosen(&window));
                };
                let ends = if agent.is_some() {
                    " \u{b7} running"
                } else {
                    "Main agent"
                };
                assert!(shown.ends_with(ends), "{of}: {shown}");
                // The name ends early there, and its beginning stays.
                let starts = if agent.is_some() { "Sub" } else { "Main" };
                assert!(shown.starts_with(starts), "{of}: {shown}");
                // One line of it.
                assert!(
                    !shown.contains('\n') && place.height() < 40.0,
                    "{of}: {place:?}"
                );
                let is_low = size.1 < 720.0 && text == TextSize::Largest;
                // There the window has no room for all of it, and scrolls.
                assert!(is_low || window.app().whole(&MESSAGE).is_some(), "{of}");
                heights.push((text, window.app().whole(&AGENTS).unwrap().height()));
            }
        }
    }
    for text in [TextSize::default(), TextSize::Largest] {
        let mut own = heights.iter().filter(|it| it.0 == text).map(|it| it.1);
        let first = own.next().unwrap();
        // But for how its edges fall on pixels.
        assert!(own.all(|it| (it - first).abs() < 1.5), "{heights:?}");
    }
}

/// However little room there is, each part of a session has a place of its own, the link to what the sub-agent saved among them.
#[test]
fn no_part_of_a_session_is_drawn_over_another() {
    SAVES.set(true);
    let children = (1..=8).map(|it| {
        let id = numbered(it);
        child(&id, &format!("call-{id}"), SHARE, "running")
    });
    keeps(&Held {
        turns: turns("main", 40),
        children: children.collect(),
        ..Held::default()
    });
    let analysis = Id::View(InView::Analysis);
    for text in [TextSize::default(), TextSize::Largest] {
        for agent in [None, Some(numbered(5))] {
            for (width, heights) in [
                (1280.0, [720.0, 500.0, 320.0]),
                (390.0, [720.0, 500.0, 420.0]),
            ] {
                let mut window = sized(side(agent.as_deref()), width, text);
                for height in heights {
                    window.resize((width, height));
                    rest(&mut window);
                    let of = format!("{text:?}, {agent:?}, {width} by {height}");
                    assert_eq!(overlaps(&window), [""; 0], "{of}");
                    let there = window.app().extent(&analysis).is_some();
                    assert_eq!(there, agent.is_some(), "{of}");
                }
            }
        }
    }
}

/// Keys that a person has pressed at one agent's message aren't the next agent's, though the list is opened in the same
/// frame.
#[test]
fn what_is_typed_as_another_agent_is_chosen_stays_with_the_one_it_was_typed_to() {
    let other = child(AGENT, "call-1", SHARE, "running");
    keeps(&Held {
        children: vec![other],
        ..Held::default()
    });
    let mut window = at(side(None), 1280.0);
    go_to(&mut window, &MESSAGE);
    window.text("mine");
    rest(&mut window);
    window.text(" too");
    let closed = window.app().whole(&AGENTS).unwrap().center();
    window.button(closed, false, true);
    window.button(closed, false, false);
    rest(&mut window);
    // The list has the letters now, and the message none of them.
    window.text("s");
    rest(&mut window);
    let mut places = window.app().places().filter(|(id, ..)| **id == AGENTS);
    // After the select itself, the list, and the main agent.
    let second = places.nth(3).unwrap().1.center();
    drop(places);
    window.click(second);
    rest(&mut window);
    let state = window.app().app.state();
    assert_eq!(state.location(), side(Some(AGENT)));
    assert_eq!(state.draft(), "");
    window.app_mut().app.ask(Command::Open(side(None)));
    rest(&mut window);
    assert_eq!(window.app().app.state().draft(), "mine too");
}

/// The words stay in the field, to be copied, and the reason stands in view over it.
#[test]
fn a_sub_agent_that_has_ended_says_so_over_words_that_stay() {
    for width in [1280.0, 390.0] {
        keeps(&Held {
            children: vec![child(AGENT, "call-1", SHARE, "running")],
            ..Held::default()
        });
        let mut window = at(side(None), width);
        let post = send(&mut window, "Go on.");
        window.app_mut().app.ask(Command::Open(side(Some(AGENT))));
        rest(&mut window);
        go_to(&mut window, &MESSAGE);
        window.text("One more thing");
        rest(&mut window);
        let ended = Update::Finished {
            agent: agent(),
            status: serde_json::from_str("\"finished\"").unwrap(),
            item: None,
        };
        STANDS.set("finished");
        hear(&mut window, &post, [ended]);
        window.text("!");
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&MESSAGE));
        window.press(Key::Enter, Modifiers::NONE);
        rest(&mut window);
        let state = window.app().app.state();
        assert_eq!(state.draft(), "One more thing");
        assert_eq!(
            state.sent_to(Address::Session(
                SHARE.parse().unwrap(),
                SESSION.parse().unwrap(),
            )),
            None
        );
        let why = "This sub-agent has ended, so it takes no more messages";
        let ended = told(&window, Region::EndedSide).unwrap();
        assert!(ended.contains(why), "{ended}");
        // It is told once: what else is said beside it changes as the answer goes on, and as that ends.
        let lives = |window: &Shown| {
            window.told(|heard| {
                let nodes = heard.nodes.iter().filter(|(_, it)| it.live.is_some());
                let words = nodes.filter_map(|(id, it)| Some((*id, it.label.clone()?)));
                let own = words.filter(|(_, it)| it.contains(why));
                own.collect::<Vec<_>>()
            })
        };
        let first = lives(&window);
        let own = node_id(&Id::Region(Region::EndedSide));
        assert!(first.iter().any(|(id, _)| *id == own), "{first:?}");
        let before = told(&window, Region::Standing);
        keeps(&Held {
            children: vec![child(AGENT, "call-1", SHARE, "finished")],
            ..Held::default()
        });
        hear(&mut window, &post, [Update::Ended(Ending::Done)]);
        assert_ne!(told(&window, Region::Standing), before);
        let now = lives(&window);
        assert!(now.iter().any(|(id, _)| *id == own), "{now:?}");
        assert!(
            now.iter().all(|it| first.contains(it)),
            "{now:?}, {first:?}"
        );
        assert!(is_painted(&window, "it takes no more messages"), "{width}");
        assert!(window.app().whole(&MESSAGE).is_some());
        window.select_all();
        window.frame();
        assert_eq!(window.copy().as_deref(), Some("One more thing"));
        STANDS.set("running");
    }
}

#[test]
fn a_side_that_is_not_there_or_not_read_yet_does_not_pass_for_an_empty_one() {
    let own = child(AGENT, "call-1", SHARE, "running");
    keeps(&Held {
        turns: turns("main", 2),
        children: vec![own],
        ..Held::default()
    });
    for width in [1280.0, 390.0] {
        let mut window = at(side(Some(&numbered(99))), width);
        let why = "This session has no such sub-agent. Choose the main agent to go on.";
        assert_eq!(told(&window, Region::Empty).as_deref(), Some(why));
        assert!(is_painted(&window, "has no such sub-agent"), "{width}");
        let inside = picture(&window);
        assert_eq!(inside.len(), 1, "all of it is in the conversation's place");
        go_to(&mut window, &AGENTS);
        // Nothing is chosen, so the list opens at the first of them.
        window.press(Key::Enter, Modifiers::NONE);
        rest(&mut window);
        window.press(Key::Enter, Modifiers::NONE);
        rest(&mut window);
        assert_eq!(window.app().app.state().location(), side(None));
        assert_eq!(told(&window, Region::Empty), None);

        TURNS.set(None);
        let window = at(side(Some(AGENT)), width);
        assert_eq!(told(&window, Region::Empty), None, "nobody knows yet");
        let standing = told(&window, Region::ReadingSide);
        assert_eq!(standing.as_deref(), Some("Reading the sub-agent\u{2026}"));
        TURNS.set(Some(1));
    }
}

/// The main agent's side says whom a message was for that it took in another's place.
#[test]
fn a_message_that_the_main_agent_took_says_whom_it_was_for() {
    let message = asked("Look again.");
    let message = message.replace(
        r#""role":"user""#,
        &format!(r#""role":"user","to":"{AGENT}""#),
    );
    keeps(&Held {
        turns: vec![fixture::turn(1, &[message, answered("I do.")])],
        children: vec![child(AGENT, "call-1", SHARE, "finished")],
        ..Held::default()
    });
    let window = at(side(None), 390.0);
    let (title, words) = said(&window).remove(0);
    assert_eq!(
        title,
        "User to sub-agent \u{201c}Survey\u{201d}, which had ended"
    );
    assert_eq!(words, "Look again.");
}

#[test]
fn what_a_sub_agent_cites_is_found_under_the_context_it_works_over() {
    let over: ContextId = numbered(5).parse().unwrap();
    keeps(&Held {
        children: vec![child(AGENT, "call-1", &over.to_string(), "running")],
        ..Held::default()
    });
    let mut window = at(side(None), 1280.0);
    let post = send(&mut window, "Go on.");
    window.app_mut().app.ask(Command::Open(side(Some(AGENT))));
    rest(&mut window);
    let cites = format!(
        r#"{{"handle":"h1","occurrences":[{}]}}"#,
        occurrence(ITEM, "output")
    );
    let committed = Update::Committed {
        agent: Some(agent()),
        citations: vec![Ok(serde_json::from_str(&cites).unwrap())],
    };
    hear(
        &mut window,
        &post,
        [says(Some(agent()), "So [h1]."), committed],
    );
    for _ in 0..80 {
        if matches!(window.app().focus(), Some(Id::Link(_))) {
            break;
        }
        window.tab(false);
        rest(&mut window);
    }
    window.press(Key::Enter, Modifiers::NONE);
    rest(&mut window);
    let place = Location::Item {
        context: over,
        item: ITEM.parse().unwrap(),
    };
    assert_eq!(window.app().app.state().location(), place);
}
