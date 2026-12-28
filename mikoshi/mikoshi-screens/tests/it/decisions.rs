//! The calls that wait for a person: that each shows whole before it can be approved, that no press but one meant for it
//! approves anything, and that nothing goes without a press that said it would send all of this, once.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod joining;
mod pressed;
mod whole;

use crate::allocated::large_ones;
use crate::support::{self, Shown, in_view, open, press, rest, says, start, tab_to, text_with};
use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::{Decided, Decision, SubagentTranscript};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::events;
use mikoshi_domain::id::{ContextId, InteractionId};
use mikoshi_domain::rules::{Rule, RuleSet};
use mikoshi_fixture::answers::{self, ROOT, SHARE, context};
use mikoshi_fixture::chat::{
    self as fixture, Held, SESSION, TOOLS, answered, asked, called, child, numbered, pending,
};
use mikoshi_screens::screen::{AskedPart, Id, Region};
use mikoshi_state::command::{Command, Field, NoticeKey, Refusal};
use mikoshi_state::focus::{Focus, InNotices, InView};
use mikoshi_state::location::Location;
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble};
use mikoshi_state::rules::Ruled;
use mikoshi_state::settings::{self, SetName, Setting, Settings, TextSize};
use mikoshi_state::view::View;
use native_contract::{Driver, Mark};
use native_frame::App;
use native_interface::aria::{Action, NodeId};
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Point, Rect, Wheel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// A long call: its last clause is far below the view that its first is in.
const CLAUSES: usize = 60;

thread_local! {
    /// The session as it is read, which nothing answers while it is empty.
    static KEPT: RefCell<String> = const { RefCell::new(String::new()) };
    /// Whether the rules are answered yet.
    static HAS_RULES: Cell<bool> = const { Cell::new(true) };
    /// What a rule of the context's own does with each call of `extract`, where there is one.
    static OWN_RULE: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// The argument that a rule on `extract` goes by, where the service has one for it.
    static FIRST_KEY: Cell<Option<&'static str>> = const { Cell::new(None) };
}

fn own_rule(effect: &str) -> Rule {
    let rule = serde_json::json!({
        "id": numbered(501),
        "context_id": SHARE,
        "tool": "extract",
        "argument": null,
        "values": [],
        "effect": effect,
        "created_at": "2026-12-20T09:00:00Z",
    });
    serde_json::from_value(rule).unwrap()
}

/// The main agent's calls that wait stand in its last turn, as they do in the service's.
fn keeps(held: &Held) {
    #[derive(serde::Deserialize)]
    struct Named {
        call_id: String,
        name: String,
    }
    let calls = held.pending.iter().map(|it| {
        let own: Named = serde_json::from_str(it).unwrap();
        (own.call_id, own.name)
    });
    let own = calls.filter(|(id, _)| !id.contains('/'));
    let own: Vec<String> = own.map(|(id, name)| called(&id, &name, "{}")).collect();
    let mut turns = held.turns.clone();
    if !own.is_empty() {
        turns.push(fixture::turn(u32::try_from(turns.len()).unwrap() + 1, &own));
    }
    let held = Held {
        turns,
        pending: held.pending.clone(),
        children: held.children.clone(),
        queued: held.queued.clone(),
    };
    KEPT.with_borrow_mut(|kept| *kept = fixture::transcript(SESSION, &held));
}

/// The same once some of these calls wait no more, while they stand in the turn as before: the service takes none out of that.
fn keeps_without(held: &Held, gone: impl Fn(&str) -> bool) {
    keeps(held);
    let mut kept: serde_json::Value = KEPT.with_borrow(|it| serde_json::from_str(it).unwrap());
    let pending = kept["pending"].as_array_mut().unwrap();
    pending.retain(|it| !gone(it["call_id"].as_str().unwrap()));
    KEPT.with_borrow_mut(|it| *it = kept.to_string());
}

/// What the sub-agent of the session did until its call.
fn survey() -> SubagentTranscript {
    let agent = child(&numbered(20), "c0", SHARE, "paused");
    let turn = fixture::turn(1, &[asked("Survey."), called("c1", "list", "{}")]);
    serde_json::from_str(&fixture::child_transcript(&agent, &[turn])).unwrap()
}

fn service(request: &Request) -> Option<Answer> {
    let read = || KEPT.with_borrow(|kept| serde_json::from_str(kept).unwrap());
    Some(match request {
        Request::Session(..) if KEPT.with_borrow(|it| !it.is_empty()) => {
            Answer::Session(Box::new(Ok(read())))
        }
        Request::Subagent(..) => Answer::Subagent(Box::new(Ok(survey()))),
        Request::Rules(_) if HAS_RULES.get() => {
            let named = r#""name":"extract","#;
            let key = FIRST_KEY.get();
            let keyed = key.map_or(named.to_owned(), |key| format!(r#"{named}"key":"{key}","#));
            let tools = TOOLS.replace(named, &keyed);
            let mut tools: HashMap<String, Vec<_>> = serde_json::from_str(&tools).unwrap();
            Answer::Rules(Box::new(Ok(Ruled {
                rules: RuleSet {
                    own: OWN_RULE.get().map(own_rule).map(Ok).into_iter().collect(),
                    inherited: Vec::new(),
                },
                tools: tools.remove("tools").unwrap().into_iter().map(Ok).collect(),
                paths: Vec::new(),
            })))
        }
        Request::Path(id) if *id == context_of(GONE) => {
            Answer::Path(Err(Error::Service(native_core::error::Error::Timeout)))
        }
        Request::Path(id) if *id == context_of(SLOW) => return None,
        Request::Path(id) if *id == context_of(DEEP.0) => {
            let ids = (0..DEEP.1).map(|at| numbered(700 + at));
            let ids: Vec<String> = ids.chain([numbered(DEEP.0)]).collect();
            let below = ids.windows(2).map(|it| {
                let name = "a-context-with-a-rather-long-name-in-the-midst-of-others";
                context(&it[1], &it[0], name)
            });
            let way = [answers::root(), context(&ids[0], ROOT, "deep")];
            let way = way.into_iter().chain(below);
            let way: Vec<_> = way.map(|it| serde_json::from_str(&it).unwrap()).collect();
            Answer::Path(Ok(Path::try_from(way).unwrap()))
        }
        Request::Path(id) => {
            let way = if *id == context_of(ALIKE) {
                context(&numbered(ALIKE), ROOT, "shared")
            } else {
                context(SHARE, ROOT, "share")
            };
            let way = [answers::root(), way];
            let way = way.map(|it| serde_json::from_str(&it).unwrap());
            Answer::Path(Ok(Path::try_from(way.to_vec()).unwrap()))
        }
        _ => return None,
    })
}

/// A context whose name can't be read, and one whose name isn't answered.
const GONE: u32 = 8;
const SLOW: u32 = 7;
/// One beside the session's context, whose name begins as that one's.
const ALIKE: u32 = 9;
/// One whose path is longer than a window, and how many are over it.
const DEEP: (u32, u32) = (6, 60);

fn context_of(number: u32) -> ContextId {
    numbered(number).parse().unwrap()
}

fn ask(number: u32) -> InteractionId {
    numbered(number).parse().unwrap()
}

/// Which call one is of all that the client has seen, by its id. Where two have that, it is the first, of those on the side
/// that shows if there is one.
fn call(window: &Shown, number: u32) -> CallNumber {
    let state = window.app().app.state();
    let chat = state.shown_chat().unwrap();
    let agent = match state.view() {
        View::Session(view) => view.agent,
        _ => None,
    };
    let calls = [chat.asks(agent), chat.asks_later(agent)].concat();
    let calls = calls.into_iter().chain(chat.waits_with(ask(number)));
    let mut own = calls.filter(|it| it.id == ask(number));
    chat.number(own.next().unwrap()).unwrap()
}

/// The buttons that decide a call.
fn approve(window: &Shown, number: u32) -> Id {
    Id::View(InView::Approve(call(window, number)))
}

fn deny(window: &Shown, number: u32) -> Id {
    Id::View(InView::Deny(call(window, number)))
}

fn go_to_approve(window: &mut Shown, number: u32) {
    let approve = approve(window, number);
    go_to(window, &approve);
}

/// What a control is called.
fn label(window: &Shown, id: &Id) -> String {
    window.app().page().find(id).unwrap().name.to_string()
}

/// What stands above the buttons of a call.
fn line(window: &Shown, number: u32) -> Option<String> {
    support::declared(
        window,
        Region::AskedPart(call(window, number), AskedPart::Line),
    )
}

/// The same as the other tests', and has what comes into view by that stand: a press right after would be for what stood there.
#[track_caller]
fn go_to(window: &mut Shown, id: &Id) {
    support::go_to(window, id);
    window.stand();
}

fn long() -> String {
    let clauses = (0..CLAUSES).map(|at| format!(r#""clause_{at}":"word for word""#));
    format!("{{{}}}", clauses.collect::<Vec<_>>().join(","))
}

/// A long call and a short one.
fn two() -> Held {
    Held {
        turns: vec![fixture::turn(1, &[asked("Go on."), answered("So.")])],
        pending: vec![
            pending(&numbered(31), "c1", "extract", &long()),
            pending(&numbered(32), "c2", "search", r#"{"query":"ghost"}"#),
        ],
        ..Held::default()
    }
}

fn session() -> Location {
    Location::Session {
        context: SHARE.parse().unwrap(),
        session: SESSION.parse().unwrap(),
        agent: None,
    }
}

fn at(width: f32) -> Shown {
    let start = start(session(), TextSize::default());
    let mut window = open(start, service, width);
    window.stand();
    window
}

/// Where the conversation scrolls: what shows of its words, and of the calls under them.
fn view(window: &Shown) -> Rect {
    let parts = [Region::Conversation, Region::Decisions].map(Id::Region);
    let parts = parts.iter().filter(|it| is_there(window, it));
    let shown = parts.filter(|it| !support::is_away(window, it));
    let shown = shown.map(|it| support::shows(window, it));
    shown.reduce(|all, it| all.join(it)).unwrap()
}

fn is_there(window: &Shown, id: &Id) -> bool {
    window.app().page().find(id).is_some()
}

fn chosen(window: &Shown, number: u32) -> Option<bool> {
    let state = window.app().app.state();
    let chat = state.shown_chat().unwrap();
    let own = chat.waits_with(ask(number))?;
    chat.chosen(chat.number(own).unwrap()).approves
}

/// What was sent, and by what it is heard.
fn posts(window: &Shown) -> Vec<(Listen, Vec<Decided>)> {
    let listens = window.app().app.state().listens().into_iter();
    let posts = listens.filter_map(|it| match &it.source {
        Source::Decisions(.., decided) => Some((it.clone(), decided.clone())),
        Source::Message(..) => panic!("a message was sent"),
        _ => None,
    });
    posts.collect()
}

/// Presses the button that decides it, which sends them all where it is the last.
fn choose(window: &mut Shown, number: u32, is_approved: bool) {
    let screen = &mut window.app_mut().app;
    let state = screen.state();
    let chat = state.shown_chat().unwrap();
    let call = chat.waits_with(ask(number)).unwrap();
    let decides = state.decides(chat.id(), call, is_approved).unwrap();
    screen.ask(decides);
    rest(window);
}

/// Makes room for the reason of a denial.
fn add_note(window: &mut Shown, number: u32) -> Id {
    let call = call(window, number);
    window.app_mut().app.ask(Command::AddNote(call));
    rest(window);
    Id::View(InView::Note(call))
}

fn reload(window: &mut Shown) {
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
    rest(window);
}

#[test]
fn a_call_shows_whole_and_can_be_read_to_its_end() {
    for width in [1280.0, 390.0] {
        keeps(&two());
        let mut window = at(width);
        let whole = mikoshi_domain::legible::json(&long()).unwrap();
        assert_eq!(whole.matches("clause_").count(), CLAUSES);
        assert_eq!(
            support::declared(&window, Region::Asked(call(&window, 31))).unwrap(),
            whole
        );
        assert_eq!(
            support::declared(&window, Region::Ask(call(&window, 31))).unwrap(),
            "extract, The main agent"
        );
        let shown = text_with(&window, "clause_0").unwrap();
        let (said, rect) = (shown.text.clone(), shown.rect);
        assert_eq!(said, whole);
        // From the first of it a person comes to the last by what scrolls, and to what decides it after that.
        let view = view(&window);
        assert!(
            rect.top >= view.top && rect.bottom > view.bottom,
            "{rect:?}"
        );
        go_to_approve(&mut window, 31);
        window.rest();
        let rect = text_with(&window, "clause_0").unwrap().rect;
        let choice = support::shows(&window, &approve(&window, 31));
        assert!(choice.height() > 20.0 && rect.bottom <= choice.top);
        assert!(rect.bottom > view.top, "its end is over the choice");
    }
}

#[test]
fn what_a_call_hides_shows_and_what_nobody_knows_is_said() {
    let given = "drop \u{202E}lla\u{202C}\nnow";
    keeps(&Held {
        pending: vec![
            pending(&numbered(31), "c1", "ti\u{200B}dy\u{202F}up", given),
            pending(&numbered(32), "c2", "search", "{\"q\":\"a\u{202E}b\"}"),
            pending(&numbered(33), "c3", "search", " "),
            pending(&numbered(34), "gone/c1", "search", "{}"),
            pending(&numbered(35), "c5", "search", r#"{"q":1,"q":2}"#),
        ],
        ..Held::default()
    });
    let mut window = at(1280.0);
    let said = [31, 32, 33, 34]
        .map(|it| support::declared(&window, Region::Asked(call(&window, it))).unwrap());
    assert_eq!(
        said[0],
        "The service lists no tool called ti\u{FFFD}dy\u{FFFD}up: what it does isn't known.\n\
         Its arguments can't be read as JSON. They show as they were written.\n\
         drop \\u202ella\\u202c\nnow"
    );
    assert_eq!(said[1], "{\n  \"q\": \"a\\u202eb\"\n}");
    assert_eq!(said[2], "No arguments.");
    for line in said[0].split_inclusive('\n').take(2).chain(["\\u202ella"]) {
        assert!(says(&window, line.trim_end()), "{line}");
    }
    let twice =
        "\u{201c}q\u{201d} stands twice in its arguments. Which of the two counts isn't known.";
    let said = support::declared(&window, Region::Asked(call(&window, 35))).unwrap();
    assert_eq!(said, format!("{twice}\n{{\n  \"q\": 1,\n  \"q\": 2\n}}"));
    // What is out of view isn't painted, so a person comes to it first.
    go_to_approve(&mut window, 35);
    window.rest();
    assert!(says(&window, twice));
    let named = |it| support::declared(&window, Region::Ask(call(&window, it))).unwrap();
    assert_eq!(named(31), "ti\u{FFFD}dy\u{FFFD}up, The main agent");
    assert_eq!(named(34), "search, It can't be told which agent asks");
}

#[test]
fn nothing_is_chosen_for_a_person_and_the_last_press_sends_it_all_once() {
    keeps(&two());
    let mut window = at(1280.0);
    window.text("");
    assert_eq!([31, 32].map(|it| chosen(&window, it)), [None; 2]);
    assert_eq!(
        support::declared(&window, Region::Count).unwrap(),
        "0 of 2 chosen"
    );
    // Tab goes through the calls and chooses nothing.
    for number in [31, 32] {
        for id in [approve(&window, number), deny(&window, number)] {
            go_to(&mut window, &id);
        }
    }
    assert_eq!([31, 32].map(|it| chosen(&window, it)), [None; 2]);
    // Nothing is sent by a press on the first, however often.
    go_to_approve(&mut window, 31);
    for _ in 0..3 {
        press(&mut window, Key::Enter);
    }
    assert_eq!([31, 32].map(|it| chosen(&window, it)), [Some(true), None]);
    assert_eq!(posts(&window), []);
    // The reason is written where the button was that makes room for it.
    let add = Id::View(InView::AddNote(call(&window, 32)));
    let note = Id::View(InView::Note(call(&window, 32)));
    go_to(&mut window, &add);
    press(&mut window, Key::Enter);
    assert_eq!(window.app().focus(), Some(&note));
    window.text("not");
    window.press(Key::Enter, Modifiers::NONE);
    window.text("now");
    // A message half written isn't sent with them, nor by the presses that follow.
    let draft = Command::Write(Field::Message, "half a".to_owned());
    window.app_mut().app.ask(draft);
    rest(&mut window);
    assert_eq!(posts(&window), []);
    let last = deny(&window, 32);
    tab_to(&mut window, &last);
    window.stand();
    for _ in 0..3 {
        press(&mut window, Key::Enter);
    }
    let sent = posts(&window);
    let [(post, decided)] = &sent[..] else {
        panic!("{sent:?}");
    };
    let decisions: Vec<_> = decided.iter().map(|it| it.decision.clone()).collect();
    assert_eq!(
        decisions,
        [
            Decision::Approve { always: false },
            Decision::Deny {
                note: "not\nnow".to_owned()
            }
        ]
    );
    assert_eq!(
        support::declared(&window, Region::Count).unwrap(),
        "2 of 2 chosen: 1 approved, 1 denied"
    );
    // They are taken, and the calls go from under the focus: that lands where Enter does nothing.
    keeps(&Held {
        pending: Vec::new(),
        ..two()
    });
    let done = Update::Ended(Ending::Done);
    for heard in [Heard::Started, Heard::Update(done)] {
        window.app_mut().app.feed_mut().state.hear(post, heard);
    }
    window.rest();
    assert!(!is_there(&window, &last));
    assert_eq!(
        window.app().focus(),
        Some(&Id::Region(Region::Conversation))
    );
    press(&mut window, Key::Enter);
    assert_eq!(posts(&window), []);
    assert_eq!(window.app().app.state().draft(), "half a");
}

/// A press that began on one call chooses nothing on another that came to its place, as the next answer's call of the same
/// name and arguments does.
#[test]
fn a_press_on_a_choice_chooses_on_no_call_that_took_the_place_of_its_own() {
    let mut other = two();
    other.pending[0] = pending(&numbered(33), "c1", "extract", &long());
    keeps(&two());
    let mut window = at(1280.0);
    go_to_approve(&mut window, 31);
    window.rest();
    let on = support::shows(&window, &approve(&window, 31)).center();
    window.point(on);
    window.button(on, false, true);
    window.frame();
    keeps(&other);
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
    window.frame();
    window.frame();
    // The other waits for the end of it.
    assert!(!is_there(&window, &approve(&window, 33)));
    window.button(on, false, false);
    window.frame();
    let now = |window: &Shown| [31, 32, 33].map(|it| chosen(window, it));
    assert_eq!(now(&window), [None; 3]);
    // It stands beneath the call that showed with it, which has the place of the first. A press that begins on it does.
    window.rest();
    go_to_approve(&mut window, 33);
    let own = support::shows(&window, &approve(&window, 33));
    window.click(own.center());
    window.frame();
    assert_eq!(now(&window), [None, None, Some(true)]);
}

/// What a person does to a control, begun and ended around something else.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Key(Key),
    /// The button goes down before, and up after.
    Click,
    /// A tool presses the node that it had heard of.
    Tool,
}

/// Has the service give other calls, as a screen that shows finds them, with this many frames shown since.
fn becomes(window: &mut Shown, pending: &[String], frames: usize) {
    keeps(&Held {
        pending: pending.to_vec(),
        ..two()
    });
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
    for _ in 0..frames {
        window.frame();
    }
}

/// How the calls that wait may change so that another is by the id of the first: it is replaced, it goes and another that had
/// its id stays, or the two change places.
fn changes() -> [(&'static str, Vec<String>, Vec<String>); 3] {
    let seen = pending(&numbered(31), "c1", "search", r#"{"query":"ghost"}"#);
    let other = |call| pending(&numbered(31), call, "extract", r#"{"keep":"none"}"#);
    let both = vec![seen.clone(), other("c2")];
    [
        ("replaced", vec![seen.clone()], vec![other("c1")]),
        ("the first gone", both.clone(), vec![other("c2")]),
        ("changed places", both, vec![other("c2"), seen]),
    ]
}

/// What was chosen on any call that waits.
fn all_chosen(window: &Shown) -> Vec<Option<bool>> {
    let chat = window.app().app.state().shown_chat().unwrap();
    let asks = chat.asks(None).into_iter();
    asks.map(|it| chat.chosen(chat.number(it).unwrap()).approves)
        .collect()
}

/// An approval acts for the person, so what they began on a call that they saw chooses nothing on one that they didn't, by
/// whatever they press and however late, though the service gives that the same id.
///
/// "Always" and the note have no cases here, since neither can come to the other call: both go by the number of their call,
/// which no other has, a choice carries the whole call that was seen and is refused where another waits, and what was chosen
/// is looked for by the whole call. The choice itself may stay a while after the other call is read, as while a message is on
/// its way.
#[test]
fn nothing_that_was_meant_for_a_call_chooses_on_another_by_its_id() {
    // All of them, so that one fault shows by which presses it is met.
    let mut wrong = Vec::new();
    for (what, before, after) in changes() {
        for by in [
            By::Key(Key::Space),
            By::Key(Key::Enter),
            By::Click,
            By::Tool,
        ] {
            for frames in [0, 1, 3] {
                let case = format!("{what}, {by:?}, {frames} frames");
                keeps(&Held {
                    pending: before.clone(),
                    ..two()
                });
                let mut window = at(1280.0);
                let own = approve(&window, 31);
                go_to(&mut window, &own);
                window.rest();
                let on = support::shows(&window, &own).center();
                if by == By::Click {
                    window.point(on);
                    window.button(on, false, true);
                    window.frame();
                }
                becomes(&mut window, &after, frames);
                match by {
                    By::Key(key) => window.press(key, Modifiers::NONE),
                    By::Click => window.button(on, false, false),
                    By::Tool => window.ask(Action::Click, node_id(&own)),
                }
                rest(&mut window);
                let none = vec![None; after.len()];
                if all_chosen(&window) != none {
                    wrong.push(format!("{case}: chosen"));
                    continue;
                }
                // The calls as a whole have the focus, on which no key chooses.
                let decisions = Id::Region(Region::Decisions);
                if window.app().focus() != Some(&decisions) {
                    wrong.push(format!("{case}: the focus stays"));
                    continue;
                }
                for key in [Key::Space, Key::Enter, Key::Right, Key::Down] {
                    press(&mut window, key);
                }
                assert_eq!(all_chosen(&window), none, "{case}");
                assert_eq!(posts(&window), [], "{case}");
                // One that begins on what shows now does choose.
                let now = approve(&window, 31);
                go_to(&mut window, &now);
                window.rest();
                window.click(support::shows(&window, &now).center());
                rest(&mut window);
                assert_eq!(all_chosen(&window)[0], Some(true), "{case}");
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// The press that was to send them all sends nothing for a call that nobody chose on, nor for the rest.
#[test]
fn the_last_press_sends_nothing_for_a_call_that_took_the_id_of_its_own() {
    let beside = pending(&numbered(32), "c3", "list", "{}");
    for (what, mut before, mut after) in changes() {
        // Only where each id is one call's can anything be sent at all.
        let is_sent = before.len() == 1;
        for calls in [&mut before, &mut after] {
            calls.push(beside.clone());
        }
        for by in [
            By::Key(Key::Enter),
            By::Key(Key::Space),
            By::Click,
            By::Tool,
        ] {
            for frames in [0, 1, 3] {
                let case = format!("{what}, {by:?}, {frames} frames");
                keeps(&Held {
                    pending: before.clone(),
                    ..two()
                });
                let mut window = at(1280.0);
                choose(&mut window, 32, true);
                let last = approve(&window, 31);
                let sends = label(&window, &last) == "Approve and send all";
                assert_eq!(sends, is_sent, "{case}");
                go_to(&mut window, &last);
                window.rest();
                let send = support::shows(&window, &last).center();
                if by == By::Click {
                    window.point(send);
                    window.button(send, false, true);
                    window.frame();
                }
                becomes(&mut window, &after, frames);
                match by {
                    By::Key(key) => window.press(key, Modifiers::NONE),
                    By::Click => window.button(send, false, false),
                    By::Tool => window.ask(Action::Click, node_id(&last)),
                }
                rest(&mut window);
                press(&mut window, Key::Enter);
                press(&mut window, Key::Space);
                assert_eq!(posts(&window), [], "{case}");
                let seen = after.iter().map(|it| it == &beside || before.contains(it));
                let chosen = all_chosen(&window).into_iter().zip(seen);
                for (chosen, was_seen) in chosen {
                    assert!(was_seen || chosen.is_none(), "{case}");
                }
            }
        }
    }
}

/// What a person began on a call that stays is theirs still, with the focus in it, whatever comes of the call beside it.
#[test]
fn what_is_half_chosen_on_a_call_stays_as_the_one_beside_it_goes_or_they_change_places() {
    let [beside, own] = [&two().pending[1], &two().pending[0]].map(Clone::clone);
    let other = pending(&numbered(32), "c2", "search", r#"{"query":"else"}"#);
    for after in [
        vec![own.clone()],
        vec![own.clone(), beside.clone()],
        vec![other, own.clone()],
    ] {
        for approves in [true, false] {
            for frames in [0, 1, 3] {
                keeps(&Held {
                    pending: vec![beside.clone(), own.clone()],
                    ..two()
                });
                let mut window = at(1280.0);
                choose(&mut window, 31, approves);
                let call_now = call(&window, 31);
                let part = match approves {
                    true => Id::View(InView::Always(call_now)),
                    false => add_note(&mut window, 31),
                };
                go_to(&mut window, &part);
                match approves {
                    true => press(&mut window, Key::Space),
                    false => window.text("not n"),
                }
                becomes(&mut window, &after, frames);
                if !approves {
                    window.text("ow");
                }
                rest(&mut window);
                assert_eq!(window.app().focus(), Some(&part));
                let chat = window.app().app.state().shown_chat().unwrap();
                let chosen = chat.chosen(call(&window, 31));
                // The last that is left is asked again, and all that belongs to its decision stays.
                let is_alone = after.len() == 1;
                assert_eq!(chosen.approves, Some(approves).filter(|_| !is_alone));
                assert_eq!(chosen.always, approves);
                assert_eq!(chosen.note, if approves { "" } else { "not now" });
            }
        }
    }
}

/// Nothing goes without a press that said it would send all of this: a call comes, goes, or changes while the button is down that
/// was to send them, and that press is for none of it.
#[test]
fn a_press_that_was_to_send_them_all_sends_nothing_once_the_calls_changed() {
    let gone = Held {
        pending: two().pending[1..].to_vec(),
        ..two()
    };
    let mut other = two();
    other.pending[0] = pending(&numbered(31), "c1", "extract", "{}");
    let mut more = two();
    let third = pending(&numbered(33), "c3", "extract", "{}");
    more.pending.push(third);
    for (what, changed) in [("gone", gone), ("other", other), ("more", more)] {
        for by_key in [false, true] {
            let case = format!("{what}, by a key: {by_key}");
            keeps(&two());
            let mut window = at(1280.0);
            choose(&mut window, 32, true);
            let last = approve(&window, 31);
            go_to(&mut window, &last);
            window.rest();
            assert_eq!(label(&window, &last), "Approve and send all");
            let at = support::shows(&window, &last).center();
            if !by_key {
                window.point(at);
                window.button(at, false, true);
                window.frame();
            }
            keeps(&changed);
            let feed = window.app_mut().app.feed_mut();
            feed.state.run(Command::Reload).unwrap();
            if by_key {
                window.press(Key::Enter, Modifiers::NONE);
            } else {
                window.button(at, false, false);
            }
            rest(&mut window);
            assert_eq!(posts(&window), [], "{case}");
            assert_eq!(chosen(&window, 31), None, "{case}");
            window.click(at);
            rest(&mut window);
            assert_eq!(posts(&window), [], "{case}: nor the next");
            // The one that is left is asked again, and says why.
            let left = (what != "gone").then_some(true);
            assert_eq!(chosen(&window, 32), left, "{case}");
            if left.is_none() {
                let why = "The other call went away, so please decide this one again.";
                assert_eq!(line(&window, 32).as_deref(), Some(why), "{case}");
                assert_eq!(label(&window, &approve(&window, 32)), "Approve", "{case}");
            }
        }
    }
}

/// What a press does and what was chosen has its room before, so that nothing comes to lie under a second press, and what the
/// rules say as they are read moves nothing either.
#[test]
fn a_choice_moves_nothing_that_can_be_pressed() {
    for width in [1280.0, 390.0] {
        keeps(&two());
        HAS_RULES.set(false);
        let mut window = at(width);
        window.resize((width, 3000.0));
        rest(&mut window);
        window.rest();
        let ids = [31, 32].map(|it| [approve(&window, it), deny(&window, it)]);
        let ids = ids.concat();
        let places = |window: &Shown| {
            ids.iter()
                .map(|id| support::extent(window, id))
                .collect::<Vec<_>>()
        };
        let before = places(&window);
        for is_approved in [true, false, true] {
            choose(&mut window, 31, is_approved);
            assert_eq!(places(&window), before, "{width}, {is_approved}");
        }
        HAS_RULES.set(true);
        reload(&mut window);
        window.app_mut().app.feed_mut().state.settle_with(service);
        window.rest();
        let adds = "Adds a rule to share and everything below it.";
        let always = Id::View(InView::Always(call(&window, 31)));
        let about = window.app().page().find(&always).unwrap().about;
        assert_eq!(about.as_deref(), Some(adds));
        assert!(says(&window, adds), "it shows with the box");
        assert_eq!(places(&window), before, "{width}, as the rules came");
        // Each ends before the next begins.
        let always = support::extent(&window, &always);
        assert!(always.bottom <= before[0].top && before[1].bottom <= before[2].top);
        let said = text_with(&window, "Adds a rule").unwrap().rect;
        assert!(
            said.bottom <= always.top,
            "it is read on the way to the box: {said:?}, {always:?}"
        );
    }
}

/// What makes room for the reason stands over the buttons: what a person points at stays, and Approve and Deny go down, away
/// from them, where they take no press before they have stood there.
#[test]
fn the_reason_opens_away_from_the_pointer_and_no_press_after_that_decides() {
    for width in [1280.0, 390.0] {
        keeps(&Held {
            pending: two().pending[1..].to_vec(),
            ..two()
        });
        let mut window = at(width);
        let add = Id::View(InView::AddNote(call(&window, 32)));
        let note = Id::View(InView::Note(call(&window, 32)));
        go_to(&mut window, &add);
        window.rest();
        let over = Id::View(InView::Always(call(&window, 32)));
        let (stood, was) = (
            support::extent(&window, &over),
            support::extent(&window, &approve(&window, 32)),
        );
        let on = support::shows(&window, &add).center();
        for _ in 0..4 {
            window.click(on);
            window.frame();
        }
        assert_eq!(window.app().focus(), Some(&note), "{width}");
        for id in [approve(&window, 32), deny(&window, 32)] {
            let now = support::extent(&window, &id);
            assert!(!now.contains(on), "{width}: {now:?} came under {on:?}");
        }
        let now = support::extent(&window, &approve(&window, 32));
        let by = now.top - was.top;
        let moved = support::extent(&window, &over).top - stood.top;
        assert!(by - moved > 20.0, "{width}: {was:?} to {now:?}, by {moved}");
        assert_eq!(posts(&window), [], "{width}");
        let own = approve(&window, 32);
        if !support::is_away(&window, &own) {
            window.click(support::shows(&window, &own).center());
            window.frame();
            assert_eq!(posts(&window), [], "{width}: it just came there");
        }
        window.stand();
        go_to(&mut window, &own);
        window.stand();
        window.click(support::shows(&window, &approve(&window, 32)).center());
        rest(&mut window);
        assert_eq!(posts(&window).len(), 1, "{width}: it stood");
    }
}

#[test]
fn enter_in_a_note_begins_a_line_and_sends_nothing() {
    keeps(&two());
    let mut window = at(1280.0);
    choose(&mut window, 32, true);
    let note = add_note(&mut window, 31);
    go_to(&mut window, &note);
    window.text("not");
    window.press(Key::Enter, Modifiers::NONE);
    window.text("now");
    rest(&mut window);
    assert_eq!(posts(&window), []);
    assert_eq!(window.app().focus(), Some(&note));
    let chat = window.app().app.state().shown_chat().unwrap();
    assert_eq!(&*chat.chosen(call(&window, 31)).note, "not\nnow");
    // The call goes while a person writes: what they type then sends nothing and chooses nothing.
    keeps(&Held {
        pending: two().pending[1..].to_vec(),
        ..two()
    });
    reload(&mut window);
    let all = Id::Region(Region::Decisions);
    assert_eq!(window.app().focus(), Some(&all));
    assert!(support::has_ring(&window, &all));
    window.press(Key::Enter, Modifiers::NONE);
    press(&mut window, Key::Space);
    assert_eq!(posts(&window), []);
    assert_eq!(chosen(&window, 32), None, "it is asked again");
}

/// A person who reads at the end sees the first call from its top as it comes; one who reads above stays there.
#[test]
fn the_first_call_comes_into_view_from_its_top_where_a_person_reads_on() {
    let turns: Vec<_> = (1..20)
        .map(|seq| fixture::turn(seq, &[asked("And?"), answered("So.")]))
        .collect();
    for is_above in [false, true] {
        keeps(&Held {
            turns: turns.clone(),
            ..Held::default()
        });
        let mut window = at(1280.0);
        window.rest();
        if is_above {
            go_to(&mut window, &Id::Region(Region::Conversation));
            window.press(Key::Home, Modifiers::NONE);
            window.rest();
        }
        let view = view(&window);
        keeps(&Held {
            turns: turns.clone(),
            ..two()
        });
        reload(&mut window);
        window.rest();
        let card = support::extent(&window, &Id::Region(Region::Ask(call(&window, 31))));
        if is_above {
            assert!(card.top >= view.bottom, "{card:?} in {view:?}");
        } else {
            assert!(view.contains(card.corner()), "{card:?} in {view:?}");
        }
    }
}

/// A finger rests on the conversation as the first call comes.
#[test]
fn the_first_call_comes_into_view_once_a_finger_lifts() {
    let turns: Vec<_> = (1..20)
        .map(|seq| fixture::turn(seq, &[asked("And?"), answered("So.")]))
        .collect();
    keeps(&Held {
        turns: turns.clone(),
        ..Held::default()
    });
    let mut window = at(1280.0);
    window.rest();
    let view = view(&window);
    // Higher than the card, whose end is what a conversation goes on to.
    window.resize((1280.0, 420.0));
    rest(&mut window);
    window.rest();
    let within = self::view(&window);
    assert!(within.height() < view.height());
    window.finger(within.center(), true);
    window.frame();
    keeps(&Held { turns, ..two() });
    reload(&mut window);
    for _ in 0..5 {
        window.frame();
    }
    let card = Id::Region(Region::Ask(call(&window, 31)));
    assert!(!is_there(&window, &card), "it waits for them");
    window.finger(within.center(), false);
    rest(&mut window);
    let top = support::extent(&window, &card).top;
    assert!(
        (within.top..within.bottom).contains(&top),
        "{top} in {within:?}"
    );
}

/// On the smallest window and at the largest text every control comes whole into view as Tab goes to it, and the message
/// to send stays there wherever it was.
#[test]
fn each_control_comes_into_view_by_tab_on_the_smallest_window() {
    for (width, height, size) in [
        (390.0, 500.0, TextSize::Largest),
        (390.0, 720.0, TextSize::default()),
        (390.0, 720.0, TextSize::Largest),
        (1280.0, 720.0, TextSize::Largest),
    ] {
        // What an approval for always adds is at its longest where another rule decides all the same.
        OWN_RULE.set(Some("ask"));
        keeps(&Held {
            queued: vec![fixture::queued(&numbered(61), "And then?")],
            ..two()
        });
        let mut window = open(start(session(), size), service, width);
        window.resize((width, height));
        choose(&mut window, 31, true);
        let note = add_note(&mut window, 32);
        let ids = [
            Id::View(InView::Always(call(&window, 31))),
            Id::View(InView::AddNote(call(&window, 31))),
            approve(&window, 31),
            deny(&window, 31),
            note,
            approve(&window, 32),
            deny(&window, 32),
            Id::View(InView::Message),
        ];
        for id in ids {
            tab_to(&mut window, &id);
            window.rest();
            in_view(&window, &id);
            if id == Id::View(InView::Always(call(&window, 31))) {
                // All of it where there is room for it over the box, and as much of its end as there is otherwise.
                let adds = text_with(&window, "Adds a rule").unwrap().rect;
                let (view, own) = (view(&window), support::extent(&window, &id));
                let is_whole = adds.top >= view.top;
                assert!(
                    is_whole || size == TextSize::Largest,
                    "{adds:?} in {view:?}"
                );
                assert!(view.top + 24.0 < adds.bottom && adds.bottom <= own.top);
            }
        }
    }
}

/// The box names the rule that it adds, and that shows from its start as Tab comes to it, however long the argument is that
/// the rule goes by.
#[test]
fn the_box_that_allows_always_names_its_rule_from_the_start_however_long_that_is() {
    for (width, height, size) in [
        (1280.0, 720.0, TextSize::default()),
        (390.0, 720.0, TextSize::default()),
        (390.0, 500.0, TextSize::Largest),
    ] {
        for number in [SHARE.to_owned(), numbered(DEEP.0)] {
            let target = format!(r#"{{"target":"{number}"}}"#);
            keeps(&Held {
                pending: vec![pending(&numbered(31), "c1", "start_subagent", &target)],
                ..two()
            });
            let mut window = open(start(session(), size), service, width);
            window.resize((width, height));
            rest(&mut window);
            let always = Id::View(InView::Always(call(&window, 31)));
            go_to(&mut window, &always);
            window.rest();
            let view = view(&window);
            let shown = text_with(&window, "Always allow").unwrap();
            let (name, at) = (shown.text.clone(), shown.rect);
            assert!(name.starts_with("Always allow \u{201c}start_subagent when target is "));
            let line = 20.0;
            let is_seen = at.top >= view.top && at.top + line <= view.bottom;
            assert!(is_seen, "{width} by {height}: {at:?} in {view:?}");
            assert_eq!(at.height() > view.height(), number != SHARE);
            in_view(&window, &always);
        }
    }
}

/// A call with the focus, under a conversation that another agent goes on with.
fn growing() -> (Shown, impl FnMut(&mut Shown)) {
    let waits = pending(&numbered(31), "c1", "search", r#"{"query":"ghost"}"#);
    let mut turns: Vec<_> = (1..20)
        .map(|seq| fixture::turn(seq, &[asked("And?"), answered("So.")]))
        .collect();
    let held = move |turns: &Vec<String>| Held {
        turns: turns.clone(),
        pending: vec![waits.clone()],
        ..Held::default()
    };
    keeps(&held(&turns));
    let mut window = at(1280.0);
    go_to_approve(&mut window, 31);
    window.rest();
    in_view(&window, &approve(&window, 31));
    let middle = view(&window).center();
    window.point(middle);
    window.frame();
    let grow = move |window: &mut Shown| {
        let seq = u32::try_from(turns.len()).unwrap() + 1;
        turns.push(fixture::turn(seq, &[answered("It goes on.")]));
        keeps(&held(&turns));
        let feed = window.app_mut().app.feed_mut();
        feed.state.run(Command::Reload).unwrap();
    };
    (window, grow)
}

#[test]
fn a_person_reads_on_away_from_a_call_while_the_conversation_grows() {
    // A wheel's turn, a slow hand on a touchpad, whose turns leave out the frames in which what grew is seen, and a finger.
    for (by, every, grows) in [(Some(400.0), 60, 1), (Some(3.0), 2, 6), (None, 1, 1)] {
        let (mut window, mut grow) = growing();
        let from = view(&window).center();
        let was = support::extent(&window, &approve(&window, 31)).top;
        if by.is_none() {
            window.finger(from, true);
        }
        for at in 0..60_u16 {
            if (at + 1) % grows == 0 {
                grow(&mut window);
            }
            match by {
                Some(points) if at % every == every - 1 => {
                    window.wheel(native_surface::Wheel { points, lines: 0.0 });
                }
                Some(_) => {}
                None => window.point(from.moved(0.0, 3.0 * f32::from(at))),
            }
            window.frame();
            if by == Some(400.0) && at + 1 == every {
                // The conversation had grown before, and a turn is worth what it is all the same.
                assert!(
                    support::is_away(&window, &approve(&window, 31)),
                    "it is held"
                );
            }
        }
        if by.is_none() {
            window.finger(from.moved(0.0, 180.0), false);
        }
        for _ in 0..5 {
            grow(&mut window);
            window.frame();
        }
        window.rest();
        // While it shows, what grows over it doesn't move it: only their hand does.
        let hand = match by {
            Some(3.0) => 90.0,
            Some(_) => {
                assert!(support::is_away(&window, &approve(&window, 31)));
                continue;
            }
            None => 177.0,
        };
        let now = support::extent(&window, &approve(&window, 31)).top;
        assert!((now - was - hand).abs() < 4.0, "{by:?}: {now}, from {was}");
    }
}

#[test]
fn a_call_with_the_focus_stays_in_view_while_the_conversation_grows() {
    let (mut window, mut grow) = growing();
    for _ in 0..20 {
        grow(&mut window);
        window.frame();
    }
    // Its place is known by the frame before, so it comes back a frame after what moved it.
    window.frame();
    in_view(&window, &approve(&window, 31));
    // What the person goes to shows, however they turn the wheel in that frame.
    window.wheel(native_surface::Wheel {
        points: 3000.0,
        lines: 0.0,
    });
    window.frame();
    grow(&mut window);
    window.tab(false);
    window.wheel(native_surface::Wheel {
        points: 300.0,
        lines: 0.0,
    });
    window.frame();
    window.frame();
    let now = window.app().focus().cloned().unwrap();
    assert_ne!(now, approve(&window, 31));
    in_view(&window, &now);
}

/// What decides for the person isn't pressed unseen: Space first brings back what was scrolled away.
#[test]
fn a_key_changes_no_decision_that_was_scrolled_out_of_view() {
    let on_it = |window: &Shown| {
        let state = window.app().app.state();
        state.shown_chat().unwrap().chosen(call(window, 31))
    };
    for (control, key) in [
        (InView::Always as fn(_) -> _, Key::Space),
        (InView::Deny, Key::Space),
    ] {
        keeps(&two());
        let mut window = at(1280.0);
        choose(&mut window, 31, true);
        let id = Id::View(control(call(&window, 31)));
        go_to(&mut window, &id);
        window.rest();
        let before = on_it(&window);
        let middle = view(&window).center();
        window.point(middle);
        window.frame();
        window.wheel(native_surface::Wheel {
            points: 3000.0,
            lines: 0.0,
        });
        rest(&mut window);
        assert!(support::is_away(&window, &id), "{id:?} is out of view");
        window.press(key, Modifiers::NONE);
        window.rest();
        assert_eq!(on_it(&window), before, "{key:?} on {id:?}");
        in_view(&window, &id);
        window.press(key, Modifiers::NONE);
        window.rest();
        assert_ne!(on_it(&window), before, "{key:?} on {id:?}");
    }
}

/// Who thinks that they are in the message types on where the focus is: no single letter decides, nor does an arrow.
#[test]
fn no_letter_and_no_arrow_decides() {
    keeps(&two());
    let letters = ('!'..='~').map(Key::Char);
    let arrows = [
        Key::Down,
        Key::Up,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
    ];
    for key in letters.chain(arrows) {
        for at_deny in [false, true] {
            let mut window = at(1280.0);
            choose(&mut window, 32, true);
            let id = match at_deny {
                true => deny(&window, 31),
                false => approve(&window, 31),
            };
            go_to(&mut window, &id);
            assert!(label(&window, &id).ends_with("and send all"));
            window.press(key, Modifiers::NONE);
            for _ in 0..3 {
                window.frame();
            }
            assert_eq!(posts(&window), [], "{key:?}");
            let state = window.app().app.state();
            if let Some(chat) = state.shown_chat() {
                let own = chat.waits_with(ask(31)).unwrap();
                let own = chat.chosen(chat.number(own).unwrap());
                assert_eq!(own.approves, None, "{key:?}");
            }
        }
    }
}

/// A key that is held as the focus comes to a button, or as a call takes its place, decides nothing by staying down.
#[test]
fn a_held_key_decides_nothing_more() {
    for key in [Key::Enter, Key::Space] {
        keeps(&two());
        let mut window = at(1280.0);
        go_to_approve(&mut window, 32);
        window.key(key, Modifiers::NONE, true);
        window.frame();
        assert_eq!([31, 32].map(|it| chosen(&window, it)), [None, Some(true)]);
        let other = approve(&window, 31);
        support::go_to(&mut window, &other);
        for _ in 0..80 {
            window.key(key, Modifiers::NONE, true);
            window.frame();
        }
        assert_eq!(posts(&window), [], "{key:?}");
        assert_eq!(chosen(&window, 31), None, "{key:?}");
        window.key(key, Modifiers::NONE, false);
        window.frame();
        press(&mut window, key);
        assert_eq!(posts(&window).len(), 1, "{key:?}: a press does");
    }
}

#[test]
fn a_sub_agent_s_calls_are_led_to_and_name_it() {
    let agent = numbered(20);
    keeps(&Held {
        pending: vec![
            pending(&numbered(31), "c1", "search", "{}"),
            pending(&numbered(32), "c0/c1", "list", "{}"),
        ],
        children: vec![child(&agent, "c0", SHARE, "paused")],
        ..Held::default()
    });
    let mut window = at(1280.0);
    choose(&mut window, 31, true);
    assert_eq!(
        support::declared(&window, Region::Count).unwrap(),
        "1 of 2 chosen"
    );
    assert!(
        !is_there(&window, &approve(&window, 32)),
        "it is on its own side"
    );
    go_to(&mut window, &Id::View(InView::Undecided));
    press(&mut window, Key::Enter);
    assert_eq!(
        support::declared(&window, Region::Ask(call(&window, 32))).unwrap(),
        "list, Sub-agent \u{201c}Survey\u{201d}"
    );
    // It sends the other's too, which this side doesn't show, and says so before it is pressed.
    let last = approve(&window, 32);
    assert_eq!(label(&window, &last), "Approve and send all");
    let all = "This sends all 2: 1 approved, and this one. 1 is out of view.";
    assert_eq!(line(&window, 32).as_deref(), Some(all));
    let about = window.app().page().find(&last).unwrap().about;
    assert_eq!(about.as_deref(), Some(all));
    go_to(&mut window, &last);
    press(&mut window, Key::Enter);
    assert_eq!(posts(&window)[0].1.len(), 2, "with what was chosen beside");
}

/// A lost answer is said where the person sends the next message, nothing goes out again by itself, and what was chosen can
/// be sent again once it is known that it wasn't taken.
#[test]
fn a_lost_answer_is_said_beside_the_message_and_sends_nothing_again() {
    keeps(&two());
    let mut window = at(390.0);
    choose(&mut window, 31, true);
    let last = deny(&window, 32);
    go_to(&mut window, &last);
    press(&mut window, Key::Enter);
    let post = posts(&window).remove(0).0;
    let lost = Trouble::Failed(Error::Service(native_core::error::Error::Timeout));
    // The session can't be read yet, so nothing says what became of them.
    KEPT.with_borrow_mut(String::clear);
    let feed = window.app_mut().app.feed_mut();
    feed.state.hear(&post, Heard::Refused(lost));
    window.frame();
    let failure = support::declared(&window, Region::Failure).unwrap();
    let said = "No answer came to your decisions, so they may have arrived";
    assert!(failure.starts_with(said), "{failure}");
    assert!(says(&window, said), "it shows");
    press(&mut window, Key::Enter);
    assert_eq!(posts(&window), []);
    // It can be read again, and the calls still wait.
    keeps(&two());
    for _ in 0..4 {
        reload(&mut window);
    }
    let failure = support::declared(&window, Region::Failure).unwrap();
    let said = "The calls still waited each time the session was read, so your decisions don't seem to have arrived.";
    assert!(failure.starts_with(said), "{failure}");
    assert_eq!([31, 32].map(|it| chosen(&window, it)), [Some(true), None]);
    let again = "No answer came to this, so please decide it again. 1 is out of view.";
    assert_eq!(line(&window, 32).as_deref(), Some(again));
    assert_eq!(posts(&window), []);
}

#[test]
fn a_call_that_waits_with_an_answer_under_way_is_shown_whole_and_can_t_be_decided_yet() {
    let agent = numbered(20);
    keeps(&Held {
        turns: two().turns,
        children: vec![child(&agent, "c0", SHARE, "running")],
        ..Held::default()
    });
    let mut from = start(session(), TextSize::default());
    if let Location::Session { agent: side, .. } = &mut from.location {
        *side = Some(agent.parse().unwrap());
    }
    let mut window = open(from, service, 1280.0);
    go_to(&mut window, &Id::View(InView::Message));
    window.text("Go on.");
    press(&mut window, Key::Enter);
    let state = &mut window.app_mut().app.feed_mut().state;
    let listens = state.listens().into_iter();
    let mut answers = listens.filter(|it| matches!(it.source, Source::Message(..)));
    let post = answers.next().unwrap();
    let later = serde_json::from_str(&pending(&numbered(33), "c0/c1", "list", "{}")).unwrap();
    let paused = Update::Paused {
        agent: agent.parse().unwrap(),
        calls: vec![Ok(later)],
    };
    for heard in [Heard::Started, Heard::Update(paused)] {
        state.hear(&post, heard);
    }
    rest(&mut window);
    let said = support::declared(&window, Region::Asked(call(&window, 33))).unwrap();
    assert_eq!(said, "{}\nDecidable once the answer stops.");
    assert!(says(&window, "Decidable once the answer stops."));
    assert!(!is_there(&window, &approve(&window, 33)));
}

/// A notice of the calls is a link to the side that asks.
#[test]
fn the_notice_of_a_sub_agent_s_call_leads_to_its_side_by_keyboard() {
    let agent = numbered(20);
    keeps(&Held {
        pending: vec![pending(&numbered(32), "c0/c1", "list", "{}")],
        children: vec![child(&agent, "c0", SHARE, "paused")],
        ..Held::default()
    });
    let mut window = at(1280.0);
    assert!(
        !is_there(&window, &approve(&window, 32)),
        "it is on its own side"
    );
    window.press(Key::Char('n'), Modifiers::NONE);
    window.rest();
    let link = Id::Notice(InNotices::Follow(NoticeKey::Waits(
        SESSION.parse().unwrap(),
    )));
    assert_eq!(window.app().focus(), Some(&link));
    let notice = window.app().page().find(&link).unwrap().name;
    assert_eq!(
        notice,
        "list (sub-agent \u{201c}Survey\u{201d}) waits for a decision, in a chat session"
    );
    press(&mut window, Key::Enter);
    assert!(is_there(&window, &approve(&window, 32)));
    assert_eq!(chosen(&window, 32), None);
}

/// Each button says whether its press is only kept or sends, and with what: in the words on it, in the line above, and to a tool.
#[test]
fn a_button_says_what_its_press_does() {
    for width in [1280.0, 390.0] {
        keeps(&two());
        let mut window = at(width);
        let buttons = |window: &Shown, number| {
            let page = window.app().page();
            [approve(window, number), deny(window, number)].map(|id| {
                let own = page.find(&id).unwrap();
                (own.name.to_string(), own.is_pressed, own.about.unwrap())
            })
        };
        let button =
            |name: &str, is_pressed, about: &str| (name.to_owned(), is_pressed, about.to_owned());
        let open = "Nothing is sent until all 2 are decided.";
        for number in [31, 32] {
            let expected = [
                button("Approve this one", Some(false), open),
                button("Deny this one", Some(false), open),
            ];
            assert_eq!(buttons(&window, number), expected);
        }
        let check = |window: &mut Shown, chosen: [bool; 2], others: &str| {
            let [approves, _] = chosen;
            let kept = match approves {
                true => "Approved. You can change it until all are decided.",
                false => "Denied. You can change it until all are decided.",
            };
            let expected = [
                button("Approve this one", Some(approves), kept),
                button("Deny this one", Some(!approves), kept),
            ];
            assert_eq!(buttons(window, 31), expected);
            let sends = format!("This sends all 2: {others}, and this one.");
            for (button, name) in buttons(window, 32).iter().zip(["Approve", "Deny"]) {
                assert_eq!(button.0, format!("{name} and send all"));
                assert_eq!(button.1, Some(false));
                let own = button.2.strip_suffix(" 1 is out of view.");
                assert_eq!(own.unwrap_or(&button.2), sends);
            }
            assert_eq!(
                support::declared(window, Region::Count).unwrap(),
                "1 of 2 chosen"
            );
            go_to_approve(window, 32);
            window.rest();
            let shown = text_with(window, "This sends all 2").unwrap().rect;
            let view = view(window);
            assert!(shown.top >= view.top && shown.bottom <= view.bottom);
        };
        choose(&mut window, 31, true);
        check(&mut window, [true, false], "1 approved");
        let session = SESSION.parse().unwrap();
        let chat = window.app().app.state().shown_chat().unwrap();
        let always = Command::Choose(
            session,
            chat.waits_with(ask(31)).unwrap().clone(),
            mikoshi_state::command::Choice::Always(true),
        );
        window.app_mut().app.ask(always);
        rest(&mut window);
        check(&mut window, [true, false], "1 allowed always");
        choose(&mut window, 31, false);
        check(&mut window, [false, true], "1 denied");
        // One that waits alone goes by the press, and is never one that stays pressed.
        keeps(&Held {
            pending: two().pending[1..].to_vec(),
            ..two()
        });
        let mut window = at(width);
        window.rest();
        let alone = "Nothing runs until you decide.";
        let expected = ["Approve", "Deny"].map(|it| button(it, None, alone));
        assert_eq!(buttons(&window, 32), expected);
        assert!(says(&window, alone));
        assert_eq!(support::declared(&window, Region::Count), None);
    }
}

/// Neither is larger, moves, or loses a word by what it says, at any size of the text.
#[test]
fn a_button_holds_its_words_and_stays_as_large_whatever_it_says() {
    for width in [1280.0, 390.0] {
        for size in [TextSize::default(), TextSize::Largest] {
            keeps(&two());
            let mut window = open(start(session(), size), service, width);
            window.resize((width, 6000.0));
            rest(&mut window);
            let ids = [approve(&window, 32), deny(&window, 32)];
            let mut stood = None;
            for (says, others) in [("this one", None), ("and send all", Some(true))] {
                if let Some(others) = others {
                    choose(&mut window, 31, others);
                }
                window.rest();
                // Nothing of the card reaches out of it, and the line stands right above the buttons.
                let own = call(&window, 32);
                let card = support::extent(&window, &Id::Region(Region::Ask(own)));
                for id in [InView::Always(own), InView::AddNote(own)] {
                    let place = support::extent(&window, &Id::View(id));
                    assert_eq!(card.cut(&place), place, "{width}, {size:?}");
                }
                let texts = support::texts(&window).filter(|it| it.rect.top > card.top);
                for text in texts.filter(|it| it.rect.bottom < card.bottom) {
                    let is_in = text.rect.right <= card.right;
                    assert!(is_in, "{width}, {size:?}: {}", text.text);
                }
                let line = Region::AskedPart(own, AskedPart::Line);
                let line = support::extent(&window, &Id::Region(line));
                let gap = support::extent(&window, &ids[0]).top - line.bottom;
                assert!((0.0..12.0).contains(&gap), "{width}, {size:?}: {gap}");
                let places = ids.each_ref().map(|id| support::extent(&window, id));
                assert_eq!(*stood.get_or_insert(places), places, "{width}, {size:?}");
                assert!(
                    places[0].cut(&places[1]).width() <= 0.0 || places[0].bottom <= places[1].top
                );
                for (id, place) in ids.iter().zip(places) {
                    let words = label(&window, id);
                    assert!(words.ends_with(says));
                    let mut texts = support::texts(&window).filter(|it| it.text == words);
                    let is_in = |it: Rect| place.cut(&it) == it;
                    assert!(texts.any(|it| is_in(it.rect)), "{width}, {size:?}: {words}");
                }
            }
        }
    }
}

/// The arguments stay as the model wrote them, and what the client knows of an id stands apart: also that it lies outside the
/// context of the session, or that this isn't known.
#[test]
fn a_target_is_said_by_its_name_and_where_it_lies_beside_the_id_that_the_model_wrote() {
    let (other, outside) = ([GONE, SLOW].map(numbered), numbered(ALIKE));
    for (id, said) in [
        (SHARE, "target: share"),
        (&*outside, "target: shared, outside share"),
        (
            &*other[0],
            "target: a context that is gone, or whose name can't be read. Whether it is outside share isn't known.",
        ),
        (
            &*other[1],
            "target: a context whose name is being read. Whether it is outside share isn't known.",
        ),
        (
            "share/psyops",
            "target: what it names is no context's id. Whether it is outside share isn't known.",
        ),
    ] {
        let given = format!(r#"{{"target":"{id}"}}"#);
        keeps(&Held {
            pending: vec![pending(&numbered(31), "c1", "start_subagent", &given)],
            ..Held::default()
        });
        let window = at(1280.0);
        let all = support::declared(&window, Region::Asked(call(&window, 31))).unwrap();
        let whole = mikoshi_domain::legible::json(&given).unwrap();
        assert_eq!(all, format!("{said}\n{whole}"));
        assert!(says(&window, said));
        assert_eq!(text_with(&window, id).unwrap().text, whole);
        // Who comes to the buttons alone is told it too.
        let about = window
            .app()
            .page()
            .find(&approve(&window, 31))
            .unwrap()
            .about;
        assert!(about.unwrap().starts_with(said));
    }
}

/// What a call was given is kept from frame to frame, by the ask's id. It is never that of another.
#[test]
fn a_call_that_changed_shows_what_it_is_given_now_in_the_width_there_is_now() {
    let held = |given: &str| Held {
        pending: vec![pending(&numbered(31), "c1", "extract", given)],
        ..Held::default()
    };
    keeps(&held(r#"{"keep":"all"}"#));
    let mut window = at(1280.0);
    assert!(says(&window, "\"all\""));
    let given = format!(r#"{{"keep":"none {}"}}"#, "at all ".repeat(40));
    keeps(&held(&given));
    let first = call(&window, 31);
    reload(&mut window);
    // The one that was read keeps its room while it shows, with what it was given.
    let gone = Region::AskedPart(first, AskedPart::Gone);
    assert!(support::declared(&window, gone).is_some());
    press(&mut window, Key::Left);
    window.stand();
    let before = support::declared(&window, Region::Asked(first)).unwrap();
    assert!(before.contains("\"all\""), "{before}");
    let whole = mikoshi_domain::legible::json(&given).unwrap();
    assert_eq!(
        support::declared(&window, Region::Asked(call(&window, 31))).unwrap(),
        whole
    );
    let shown = text_with(&window, "at all").unwrap();
    let (words, wide) = (shown.text.clone(), shown.rect);
    assert_eq!(words, whole);
    window.resize((390.0, 720.0));
    rest(&mut window);
    let always = Id::View(InView::Always(call(&window, 31)));
    go_to(&mut window, &always);
    window.rest();
    let narrow = text_with(&window, "at all").unwrap().rect;
    assert!(
        narrow.width() < 390.0 && narrow.height() > wide.height(),
        "{narrow:?} after {wide:?}"
    );
}

/// What a card is laid out by, beside the calls.
#[derive(Clone, Copy, Debug)]
struct Under {
    width: f32,
    /// Whether the contexts are beside the view, which has less room then.
    has_contexts: bool,
    size: TextSize,
    chosen: Option<bool>,
    /// A person's palette, whose ink alone is another.
    palette: Option<&'static str>,
    /// The argument that a rule on the first call would go by.
    key: Option<&'static str>,
    has_other_fonts: bool,
}

/// A card is kept from frame to frame as it was laid out. Whatever it was laid out by may change under it: the width, the size
/// of the text, what is chosen, the colors, the rule that an approval for always would add, and the fonts.
#[test]
fn a_card_that_is_kept_shows_as_one_that_is_laid_out_anew() {
    let folder = support::folder("kept-cards");
    let inky = "format = 1\nextends = \"zen\"\n[light]\nink = \"#102030\"\n";
    std::fs::write(folder.join("inky.toml"), inky).unwrap();
    // Where everything on the cards is, and each text on them with its inks.
    let cards = |window: &Shown| {
        let ids = [31, 32].map(|number| {
            let views = [
                InView::Always,
                InView::AddNote,
                InView::Approve,
                InView::Deny,
            ];
            let views = views.map(|it| Id::View(it(call(window, number))));
            let regions =
                [Region::Ask, Region::Asked].map(|it| Id::Region(it(call(window, number))));
            views.into_iter().chain(regions)
        });
        let ids: Vec<Id> = ids.into_iter().flatten().collect();
        let all = support::extent(window, &Id::Region(Region::Decisions));
        let whole = |it: Rect| {
            let it = it.moved(-all.left, -all.top);
            [it.left, it.top, it.right, it.bottom].map(f32::round)
        };
        let places = ids.iter().map(|id| window.app().extent(id).map(whole));
        let texts = window.app().marks().iter().filter_map(|mark| match mark {
            Mark::Text(it) if all.contains(it.rect.corner()) => {
                Some((it.text.clone(), whole(it.rect), it.inks().collect()))
            }
            _ => None,
        });
        (
            places.collect::<Vec<_>>(),
            texts.collect::<Vec<(_, _, Vec<_>)>>(),
        )
    };
    let look = |under: Under| {
        let palette = under
            .palette
            .map_or_else(SetName::default_set, SetName::new);
        [
            Setting::TextSize(under.size),
            Setting::Palette(palette),
            Setting::Contexts(under.has_contexts),
        ]
    };
    let anew = |under: Under| {
        let mut start = start(session(), under.size);
        start.left.settings = look(under)
            .into_iter()
            .fold(Settings::default(), Settings::with);
        support::open_with(
            start,
            service,
            under.width,
            support::themes_in(folder.clone()),
        )
    };
    // So high that all of it shows, and from its top: the window that was opened at one height and made higher keeps the call
    // that it was scrolled to at its place, with room under it.
    let come_to = |window: &mut Shown, under: Under| {
        window.resize((under.width, 6000.0));
        if let Some(is_approved) = under.chosen {
            choose(window, 31, is_approved);
        }
        for _ in 0..4 {
            rest(window);
        }
        window.point(view(window).center());
        window.wheel(Wheel {
            points: 1.0e6,
            lines: 0.0,
        });
        rest(window);
        assert!(
            support::says(window, "Go on."),
            "{under:?}: it isn't at its top"
        );
    };
    keeps(&two());
    let first = Under {
        width: 1280.0,
        has_contexts: true,
        size: TextSize::default(),
        chosen: None,
        palette: None,
        key: None,
        has_other_fonts: false,
    };
    let mut kept = anew(first);
    come_to(&mut kept, first);
    let mut last = cards(&kept);
    let mut under = first;
    // Each step changes one thing more. The spaces grow no more from 1280 on, so that nothing of the declaration changes with
    // the first two, nor with the last three.
    // The theme knows the window's width, and the second changes the card's alone.
    let steps: [fn(&mut Under); 9] = [
        |it| it.width = 1600.0,
        |it| it.has_contexts = false,
        |it| it.width = 390.0,
        |it| it.size = TextSize::Largest,
        |it| it.chosen = Some(false),
        |it| it.chosen = Some(true),
        |it| it.palette = Some("inky"),
        |it| it.key = Some("clause_0"),
        |it| it.has_other_fonts = true,
    ];
    for step in steps {
        let was = under;
        step(&mut under);
        FIRST_KEY.set(under.key);
        for setting in look(under) {
            let command = Command::Settings(settings::Command::Set(setting));
            kept.app_mut().app.ask(command);
        }
        if was.key != under.key {
            // The rules are read again once events may have been missed.
            let feed = kept.app_mut().app.feed_mut();
            let mut listens = feed.state.listens().into_iter();
            let events = listens.find(|it| it.source == Source::Events).unwrap();
            let missed = events::Heard::Connected { missed: true };
            feed.state.hear(&events, Heard::Events(missed));
            feed.state.settle_with(service);
        }
        let mut anew = anew(under);
        if under.has_other_fonts {
            kept.change_fonts();
            anew.change_fonts();
        }
        come_to(&mut kept, under);
        come_to(&mut anew, under);
        let now = cards(&kept);
        assert!(
            now == cards(&anew),
            "{under:?}: {now:?}, and anew {:?}",
            cards(&anew)
        );
        assert_ne!(
            now, last,
            "{under:?}: nothing changed, so this tells nothing"
        );
        last = now;
    }
}

/// A decision goes by the name that the model gave the call. Where two that wait have one, or one id of the service's, a
/// choice is on the first, and the other says that it can't be decided: on another agent's side, or beside it.
#[test]
fn a_call_with_the_name_of_another_shows_whole_and_says_why_nothing_can_be_sent() {
    let why = "The model gave this call the name of another that waits, so no decision can be sent. \
               Sending a message ends the wait, and denies every call.";
    for (other, name) in [(31, "c0/c1"), (31, "c2"), (32, "c1")] {
        let said =
            |window: &Shown| support::declared(window, Region::Asked(call(window, other))).unwrap();
        keeps(&Held {
            pending: vec![
                pending(&numbered(31), "c1", "search", r#"{"query":"ghost"}"#),
                pending(&numbered(other), name, "list", r#"{"of":"the other"}"#),
            ],
            children: vec![child(&numbered(20), "c0", SHARE, "paused")],
            ..Held::default()
        });
        let mut window = at(1280.0);
        window.resize((1280.0, 2000.0));
        rest(&mut window);
        assert!(
            is_there(&window, &approve(&window, 31)),
            "{name}: the first's"
        );
        native_contract::names_are_one(&window.app().page());
        let first = support::declared(&window, Region::Asked(call(&window, 31))).unwrap();
        assert!(!first.contains(why), "{name}: {first}");
        let ids = window.app().page().ids().into_iter();
        let own = ids.filter(|(_, id)| *id == approve(&window, 31));
        assert_eq!(own.count(), 1, "{name}: there is one to choose on");
        let order = window.app().app.state().controls();
        let own = order
            .iter()
            .filter(|it| **it == Focus::View(InView::Approve(call(&window, 31))));
        assert_eq!(own.count(), 1, "{name}: and one in the state's order");
        // A tool hears the one that can be decided, and never another's words beside its choice.
        let node = support::heard(&window, &Id::Region(Region::Asked(call(&window, 31)))).unwrap();
        assert!(node.value.unwrap().contains("ghost"), "{name}");
        choose(&mut window, 31, true);
        assert_eq!(chosen(&window, 31), Some(true));
        if name == "c0/c1" {
            go_to(&mut window, &Id::View(InView::Undecided));
            press(&mut window, Key::Enter);
            assert!(said(&window).contains(why), "{}", said(&window));
            assert!(!is_there(&window, &approve(&window, 31)));
        }
        assert!(says(&window, "the other"), "{name}");
        assert!(says(&window, why), "{name}");
        // Nothing goes out while one can't be decided.
        let count = support::declared(&window, Region::Count).unwrap();
        let shared = "1 of 2 chosen. Two calls have one name, so nothing can be sent.";
        assert_eq!(count, shared, "{name}");
        assert!(says(&window, shared), "{name}");
        let places = window.app().marks().iter();
        let choices =
            places.filter(|it| matches!(it, Mark::Text(it) if it.text == "Approve this one"));
        assert_eq!(choices.count(), usize::from(name != "c0/c1"), "{name}");
    }
}

/// What a person chose on a call is in force again once the other of its name has gone. They see that before it can be sent: a
/// press that was on its way on the last one as the other went, or began before that, sends nothing.
#[test]
fn a_choice_that_comes_back_as_the_other_of_its_name_goes_is_seen_before_it_can_be_sent() {
    let [first, own, last] = [
        (31, "c1", "list"),
        (32, "c1", "extract"),
        (33, "c3", "search"),
    ]
    .map(|(id, call, tool)| pending(&numbered(id), call, tool, "{}"));
    for is_approved in [true, false] {
        for by in [By::Key(Key::Enter), By::Click, By::Tool] {
            for frames in [0, 1, 3] {
                let case = format!("approved {is_approved}, {by:?}, {frames} frames");
                keeps(&Held {
                    pending: vec![own.clone(), last.clone()],
                    ..two()
                });
                let mut window = at(1280.0);
                choose(&mut window, 32, is_approved);
                let its = approve(&window, 32);
                becomes(&mut window, &[first.clone(), own.clone(), last.clone()], 1);
                rest(&mut window);
                // The other way round, so that whichever is sent tells whose it is.
                choose(&mut window, 31, !is_approved);
                assert!(!is_there(&window, &its), "{case}: it takes no choice");
                let sends = approve(&window, 33);
                assert_eq!(label(&window, &sends), "Approve this one", "{case}");
                go_to(&mut window, &sends);
                window.rest();
                let on = support::shows(&window, &sends).center();
                if by == By::Click {
                    window.point(on);
                    window.button(on, false, true);
                    window.frame();
                }
                becomes(&mut window, &[own.clone(), last.clone()], frames);
                // A tool may press what it has been told of: no pointer slips from it.
                let is_told = window.told(|heard| {
                    let own = heard.nodes.get(&node_id(&sends));
                    own.and_then(|it| it.label.clone())
                        .is_some_and(|it| it.ends_with("and send all"))
                });
                match by {
                    By::Key(key) => window.press(key, Modifiers::NONE),
                    By::Click => window.button(on, false, false),
                    By::Tool => window.ask(Action::Click, node_id(&sends)),
                }
                rest(&mut window);
                let may_send = by == By::Tool && is_told;
                assert!(may_send || posts(&window).is_empty(), "{case}: unseen");
                if posts(&window).is_empty() {
                    window.stand();
                    let what = if is_approved { "approved" } else { "denied" };
                    let said = line(&window, 33).unwrap();
                    let all = format!("This sends all 2: 1 {what}, and this one.");
                    assert!(said.starts_with(&all), "{case}: {said}");
                    go_to(&mut window, &sends);
                    press(&mut window, Key::Enter);
                }
                let sent = posts(&window);
                let [(_, decided)] = &sent[..] else {
                    panic!("{case}: {sent:?}");
                };
                let asks: Vec<_> = decided.iter().map(|it| it.ask).collect();
                assert_eq!(asks, [ask(32), ask(33)], "{case}");
                let approves = matches!(decided[0].decision, Decision::Approve { always: false });
                assert_eq!(approves, is_approved, "{case}");
            }
        }
    }
}

/// A person who follows the notice of a call comes to the call from its top, wherever they had left the session, in a window
/// that shows only a strip of the conversation.
#[test]
fn a_notice_leads_to_the_call_from_its_top_where_the_session_was_left_elsewhere() {
    keeps(&two());
    for is_low in [true, false] {
        for height in [500.0, 3000.0] {
            let mut window = open(start(session(), TextSize::Largest), service, 390.0);
            window.resize((390.0, height));
            rest(&mut window);
            let id = match is_low {
                true => deny(&window, 32),
                false => Id::Region(Region::Conversation),
            };
            go_to(&mut window, &id);
            window.rest();
            let elsewhere = Location::Context(SHARE.parse().unwrap());
            window.app_mut().app.ask(Command::Open(elsewhere));
            window.resize((390.0, 500.0));
            rest(&mut window);
            window.rest();
            window.press(Key::Char('n'), Modifiers::NONE);
            window.rest();
            let link = Id::Notice(InNotices::Follow(NoticeKey::Waits(
                SESSION.parse().unwrap(),
            )));
            assert_eq!(window.app().focus(), Some(&link));
            press(&mut window, Key::Enter);
            window.rest();
            let card = support::extent(&window, &Id::Region(Region::Ask(call(&window, 31))));
            let view = view(&window);
            assert!(view.contains(card.corner()), "{id:?}: {card:?} in {view:?}");
        }
    }
}

/// The live nodes with words that hold `part`, by what an accessibility tool knows them by. A new one is told.
fn live(window: &Shown, part: &str) -> Vec<(NodeId, String)> {
    window.told(|heard| {
        let nodes = heard.nodes.iter().filter(|(_, it)| it.live.is_some());
        let words = nodes.filter_map(|(id, it)| Some((*id, it.label.as_deref()?.to_owned())));
        words.filter(|(_, it)| it.contains(part)).collect()
    })
}

/// Trouble with decisions is told by the place that shows it and by nothing else, and under a dialog all the same.
#[test]
fn trouble_with_decisions_is_told_once() {
    for has_dialog in [false, true] {
        keeps(&two());
        let mut window = at(1280.0);
        choose(&mut window, 31, true);
        choose(&mut window, 32, false);
        if has_dialog {
            window.app_mut().app.ask(Command::ShowHelp);
            rest(&mut window);
        }
        let post = posts(&window).remove(0).0;
        let said = "No answer came to your decisions";
        assert_eq!(live(&window, said), []);
        KEPT.with_borrow_mut(String::clear);
        let lost = Trouble::Failed(Error::Service(native_core::error::Error::Timeout));
        let feed = window.app_mut().app.feed_mut();
        feed.state.hear(&post, Heard::Refused(lost));
        rest(&mut window);
        let is_said = window.app().app.said().is_some_and(|it| it.contains(said));
        assert_eq!(is_said, has_dialog);
        if !has_dialog {
            let told = live(&window, said);
            assert_eq!(told.len(), 1, "{told:?}");
        }
        assert!(
            support::declared(&window, Region::Failure)
                .unwrap()
                .starts_with(said)
        );
    }
}

/// The name of a note lies within its card at the largest text too: it breaks where it has no room on one line, and pushes the
/// field down by what it takes.
#[test]
fn the_name_of_a_note_shows_whole_above_it_at_the_largest_text() {
    keeps(&two());
    let mut window = open(start(session(), TextSize::Largest), service, 390.0);
    let note = add_note(&mut window, 32);
    go_to(&mut window, &note);
    window.rest();
    let (own, card) = (
        support::extent(&window, &note),
        support::extent(&window, &Id::Region(Region::Ask(call(&window, 32)))),
    );
    in_view(&window, &note);
    let marks = window.app().marks().iter();
    let mut names = marks.filter_map(|mark| match mark {
        Mark::Text(text) if text.text == mikoshi_state::focus::NOTE => Some(text),
        _ => None,
    });
    let name = names.next_back().unwrap();
    assert!(name.rect.right <= own.right && own.right <= card.right);
    assert!(name.lines.len() > 1, "it has no room on one line here");
    let is_over = name.rect.bottom <= own.top && own.top - name.rect.bottom < 24.0;
    assert!(is_over, "{:?} over {own:?}", name.rect);
    // Both lines of the field have their room.
    let line = name.rect.height() / name.lines.len() as f32;
    assert!(own.height() > 2.0 * line, "{own:?}");
}

/// A page is asked for several times in a frame, and what it says is told to a tool and kept, and none of that copies what a
/// call was given. Only while its card moves is it copied: AccessKit's node owns its words, so our adapter makes one copy in such
/// a frame. The test's own window, which reads the nodes back for the test, makes three more.
#[test]
fn a_frame_copies_nothing_of_what_a_large_call_was_given() {
    const LONG: usize = 1024 * 1024;
    let text = "word ".repeat(LONG / 5);
    let given = format!(r#"{{"query":"{text}"}}"#);
    keeps(&Held {
        pending: vec![pending(&numbered(31), "c1", "search", &given)],
        ..Held::default()
    });
    let mut window = at(1280.0);
    rest(&mut window);
    let shown = support::declared(&window, Region::Asked(call(&window, 31))).unwrap();
    assert!(shown.len() > LONG);
    let mut copies = |points: f32| {
        window.point(view(&window).center());
        window.wheel(Wheel {
            points,
            ..Wheel::default()
        });
        let ((), large) = large_ones(LONG, || window.frame());
        large
    };
    assert_eq!(copies(0.0), 0, "at rest");
    let moving = copies(-40.0);
    assert!((1..=4).contains(&moving), "{moving} while it moves");
    copies(0.0);
    assert_eq!(copies(0.0), 0, "at rest again");
}

/// The button that was pressed says at once that the calls are read again, by a mark, and in words once that has lasted: most reads are
/// over before a word could be read.
#[test]
fn a_press_that_waits_for_the_calls_is_marked_at_once_and_said_once_it_lasts() {
    for width in [1280.0, 390.0] {
        waits_for_the_calls(width);
    }
}

/// It has a line of its own, and what a person is about to press stands where it stood.
fn waits_for_the_calls(width: f32) {
    keeps(&two());
    let mut window = at(width);
    window.text("");
    choose(&mut window, 31, true);
    let last = deny(&window, 32);
    go_to(&mut window, &last);
    let button = support::whole(&window, &last);
    let is_marked = |window: &Shown| {
        let marks = window.app().marks().iter();
        let mut dots = marks.filter_map(|mark| match mark {
            Mark::Fill(rect, _) => Some(*rect),
            _ => None,
        });
        dots.any(|it| {
            let is_small = it.width() < button.height() / 2.0;
            is_small && button.contains(it.corner()) && it.right < button.right
        })
    };
    let said = |window: &Shown| support::declared(window, Region::Standing).unwrap_or_default();
    assert!(!is_marked(&window));
    // Nothing is answered from here on.
    KEPT.set(String::new());
    // It asks for frames for as long as it waits, so it never rests.
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    let refused = Refusal::Checking.to_string();
    assert!(is_marked(&window));
    assert_eq!(support::whole(&window, &last), button, "nothing moves");
    // A tool that asks is told why from the start, and nobody is told unasked.
    let page = window.app().page();
    let why = page.find(&last).and_then(|it| it.refused.clone());
    drop(page);
    assert_eq!(why.as_deref(), Some(&*refused));
    let again = "Reading the calls again\u{2026}";
    assert_ne!(said(&window), again);
    for (seconds, is_said) in [("00.9", false), ("01", true)] {
        let now = format!("2026-12-19T16:03:{seconds}Z");
        window.app_mut().app.feed_mut().now = now.parse().unwrap();
        window.frame();
        window.frame();
        assert_eq!(support::whole(&window, &last), button, "{width} wide");
        assert_eq!(said(&window) == again, is_said, "{seconds}");
    }
    assert_eq!(posts(&window), []);
}
