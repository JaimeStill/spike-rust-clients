//! The sessions of a context as a person finds them, and the places that a session cites.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Announced, Answers, Shown, go_to, open, painted, rest, start};
use mikoshi_domain::error::Error;
use mikoshi_fixture::answers::{PDF, SHARE, occurrence, problem};
use mikoshi_fixture::chat::{Held, answered, asked, numbered, session, transcript, turn};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Names, Request, Source, Trouble};
use mikoshi_state::settings::TextSize;
use native_contract::{Driver, Mark};
use native_core::error::Error as ServiceError;
use native_core::page::{At, Page};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Key, Modifiers, node_id};
use native_surface::Wheel;

fn at(path: &str, service: Answers, width: f32) -> Shown {
    let place = Location::read(path);
    open(start(place, TextSize::default()), service, width)
}

/// Where the sessions of a context are read, at this width.
fn list_at(service: Answers, width: f32) -> Shown {
    at(&format!("/contexts/{SHARE}/chat"), service, width)
}

fn list(service: Answers) -> Shown {
    list_at(service, 1280.0)
}

fn silence() -> Error {
    Error::Service(ServiceError::Timeout)
}

/// A page with these rows, and whether more follow.
fn page(rows: &[String], has_more: bool) -> Answer {
    let items = rows
        .iter()
        .map(|row| Ok(serde_json::from_str(row).unwrap()));
    Answer::Sessions(Ok(Page {
        items: items.collect(),
        size: 2,
        more: has_more,
        next: has_more.then(|| "after".to_owned()),
        page: None,
        total: None,
    }))
}

/// The first page, of a session with a name and one without, and no other yet.
fn two(request: &Request) -> Option<Answer> {
    let Request::Sessions(_, page_of) = request else {
        return None;
    };
    if page_of.at != At::First {
        return None;
    }
    let named =
        session(&numbered(1)).replace(r#""name":null"#, r#""name":"Carriers and their terms""#);
    Some(page(&[named, session(&numbered(2))], true))
}

fn row(number: u32) -> Id {
    Id::View(InView::Session(numbered(number).parse().unwrap()))
}

#[test]
fn each_session_says_what_it_is_called_and_when_it_was_used() {
    let window = list(two);
    let page = window.app().page();
    let said = |number| {
        let row = page.find(&row(number)).unwrap();
        (row.name, row.about.unwrap_or_default())
    };
    assert_eq!(&*said(1).0, "Carriers and their terms");
    let (name, about) = said(2);
    assert!(name.starts_with("Chat of Dec "), "{name}");
    assert!(
        name.ends_with("\u{a0}AM") || name.ends_with("\u{a0}PM"),
        "{name}"
    );
    assert_eq!(about, "active 4:03\u{a0}PM", "nothing else says when");
    let mut above = 0.0;
    let words: [&str; 4] = ["Chat", "Sessions", "Carriers and their terms", &name];
    for words in words {
        let place = painted(&window, words).unwrap();
        assert!(place.top > above, "{words} is in its order");
        above = place.top;
    }
    assert_eq!(support::icons_in(&window, &row(1)), 0);
    // The line that ends each goes to the window's edge, under the scroll bar.
    let rule = window.app().app.theme().rule;
    for number in [1, 2] {
        let bottom = support::whole(&window, &row(number)).bottom;
        let mut marks = window.app().marks().iter();
        let ends = marks.find_map(|mark| match mark {
            Mark::Fill(rect, color) if *color == rule && rect.bottom == bottom => Some(rect.right),
            _ => None,
        });
        assert_eq!(ends, Some(1280.0), "{number}");
    }
    assert_eq!(support::declared(&window, Region::Standing), None);
}

/// The time alone on the day itself and the date alone after it, drawn and told alike.
#[test]
fn a_chat_says_at_what_time_it_was_used_today_and_else_on_which_day() {
    let mut window = list(two);
    for (now, said) in [
        ("2026-12-19T23:59:00Z", "active 4:03\u{a0}PM"),
        ("2026-12-20T00:00:00Z", "active Dec 19, 2026"),
    ] {
        window.app_mut().app.feed_mut().now = now.parse().unwrap();
        window.frame();
        let told = window.app().page().find(&row(2)).unwrap().about;
        assert_eq!(told.as_deref(), Some(said));
        assert!(painted(&window, said).is_some(), "{said}");
    }
}

/// Beside the heading there is room for one line, and all of it is that line's hint.
#[test]
fn how_the_list_stands_is_a_hint_where_it_is_cut() {
    let largest = *TextSize::ALL.last().unwrap();
    let place = Location::read(&format!("/contexts/{SHARE}/chat"));
    let mut window = open(start(place, largest), two, 390.0);
    window.app_mut().app.feed_mut().answer = |_| None;
    window.app_mut().app.ask(Command::Reload);
    rest(&mut window);
    let standing = Id::Region(Region::Standing);
    let whole = support::declared(&window, Region::Standing).unwrap();
    assert!(support::whole(&window, &row(1)).height() > 0.0);
    assert_eq!(painted(&window, &whole), None, "it is cut");
    window.point(support::whole(&window, &standing).center());
    for _ in 0..200 {
        rest(&mut window);
    }
    assert!(painted(&window, &whole).is_some(), "the hint");
}

#[test]
fn what_there_is_to_say_of_the_list_is_said_under_its_heading() {
    type Service = fn(&Request) -> Option<Answer>;
    let cases: [(Service, &str); 3] = [
        (|_| None, "Reading the sessions\u{2026}"),
        (
            |request| matches!(request, Request::Sessions(..)).then(|| page(&[], false)),
            "No sessions yet: send a message to start one.",
        ),
        (
            |request| Some(request.failed(silence())),
            "The service took too long",
        ),
    ];
    for (service, says) in cases {
        let window = list(service);
        let region = if says.contains("too long") {
            Region::Unlisted
        } else {
            Region::Standing
        };
        let standing = support::declared(&window, region).unwrap();
        assert!(standing.contains(says), "{standing}, not {says}");
        let place = painted(&window, &standing).unwrap();
        let heading = painted(&window, "Sessions").unwrap();
        assert!(place.top >= heading.bottom, "{says}");
        let has_again = window.app().page().find(&Id::View(InView::Reload));
        assert_eq!(has_again.is_some(), says.contains("too long"), "{says}");
    }
}

#[test]
fn the_button_for_more_keeps_the_focus_while_they_are_read() {
    let mut window = list(two);
    let more = Id::View(InView::Older);
    go_to(&mut window, &more);
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    window.frame();
    assert_eq!(window.app().focus(), Some(&more));
    let control = window.app().page().find(&more).unwrap();
    assert_eq!(control.name, "More sessions");
    assert_eq!(control.refused.unwrap(), "More sessions are being read.");
    let screen = &window.app().app;
    let mut waits = screen.state().waits_for().into_iter();
    assert!(waits.any(|it| matches!(it.request, Request::Sessions(..))));
}

/// What a person wrote comes back with the reason under it, and the focus is where it was.
#[test]
fn a_first_message_that_is_refused_comes_back_with_the_reason() {
    let mut window = list(two);
    let message = Id::View(InView::Message);
    go_to(&mut window, &message);
    window.text("Who was there?");
    window.frame();
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    let listens = window.app().app.state().listens().into_iter();
    let mut posts = listens.filter(|it| matches!(it.source, Source::Message(..)));
    let post = posts.next().unwrap();
    assert!(posts.next().is_none(), "it is sent once");
    assert_eq!(window.app().app.state().draft(), "");
    let refused = Heard::Refused(Trouble::Failed(silence()));
    window.app_mut().app.feed_mut().state.hear(&post, refused);
    window.frame();
    window.frame();
    assert_eq!(window.app().app.state().draft(), "Who was there?");
    let why = support::declared(&window, Region::Failure).unwrap();
    let place = painted(&window, &why).unwrap();
    let title = painted(&window, "Chat").unwrap();
    let heading = painted(&window, "Sessions").unwrap();
    assert!(title.bottom <= place.top && place.bottom <= heading.top);
    support::shows(&window, &Id::Region(Region::Failure));
    assert_eq!(window.app().focus(), Some(&message));
}

/// The session that a first message makes takes the place of the list while a person types on. The message field that they
/// are in is there too, and has the focus: their letters stay text, and none is a shortcut. With the focus elsewhere it
/// goes to the heading. A tool tells once that the message is being sent, and that the session is open where the heading
/// doesn't.
#[test]
fn a_person_types_on_in_the_message_as_the_session_they_began_opens() {
    let message = Id::View(InView::Message);
    for is_typing in [true, false] {
        let mut window = list(two);
        go_to(&mut window, &message);
        window.text("Who was there?");
        window.frame();
        window.press(Key::Enter, Modifiers::NONE);
        window.frame();
        let mut heard = Announced::default();
        heard.hear(&window);
        window.text("half a ");
        window.frame();
        heard.hear(&window);
        if !is_typing {
            go_to(&mut window, &row(1));
        }
        let listens = window.app().app.state().listens().into_iter();
        let mut posts = listens.filter(|it| matches!(it.source, Source::Message(..)));
        let post = posts.next().unwrap();
        let made = serde_json::from_str(&session(&numbered(7))).unwrap();
        let feed = window.app_mut().app.feed_mut();
        feed.state.hear(&post, Heard::Made(made));
        // A letter that comes in the very frame that shows the session.
        window.text("f");
        for _ in 0..3 {
            window.frame();
            heard.hear(&window);
        }
        let said = &heard.said;
        assert_eq!(heard.times("Sending\u{2026}"), 1, "{is_typing}: {said:?}");
        let opened = usize::from(is_typing);
        assert_eq!(heard.times("The new session is open."), opened, "{said:?}");
        let location = window.app().app.state().location();
        if is_typing {
            assert!(matches!(location, Location::Session { .. }), "{location}");
            assert_eq!(window.app().focus(), Some(&message));
            window.text("ew");
            window.frame();
            assert_eq!(window.app().app.state().draft(), "half a few");
        } else {
            assert_ne!(window.app().focus(), Some(&message));
        }
    }
}

fn gone(request: &Request) -> Option<Answer> {
    let (_, body) = problem(404, "gone", "");
    let error = Error::Service(ServiceError::Refused(serde_json::from_str(&body).unwrap()));
    match request {
        Request::Path(_) => Some(Answer::Path(Err(error))),
        Request::Sessions(..) => Some(Answer::Sessions(Err(error))),
        _ => None,
    }
}

/// Another client deletes the context while a person writes there. Their words stay, with why they can't be sent, and the
/// focus is where it was.
#[test]
fn a_message_whose_context_is_gone_stays_and_says_why_it_cannot_be_sent() {
    let mut window = list(two);
    let message = Id::View(InView::Message);
    go_to(&mut window, &message);
    window.text("Who was there?");
    window.frame();
    let feed = window.app_mut().app.feed_mut();
    feed.answer = gone;
    feed.state.run(Command::Reload).unwrap();
    feed.state.settle_with(gone);
    rest(&mut window);
    assert_eq!(window.app().app.state().draft(), "Who was there?");
    let why = support::declared(&window, Region::Failure).unwrap();
    let said = "This context is gone, so nothing can be sent here. What you wrote stays, to copy.";
    assert_eq!(why, said);
    assert!(painted(&window, said).is_some());
    assert_eq!(window.app().focus(), Some(&message));
    let send = window.app().page().find(&Id::View(InView::Send)).unwrap();
    assert!(send.refused.unwrap().contains("is gone"));
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    let listens = window.app().app.state().listens().into_iter();
    let mut posts = listens.filter(|it| matches!(it.source, Source::Message(..)));
    assert!(posts.next().is_none());
    assert_eq!(window.app().app.state().draft(), "Who was there?");
}

/// What was refused or is gone doesn't show on, unmarked, beside why. What a person was writing does, and why it can't be
/// sent. Let in again, they find it all.
#[test]
fn a_session_that_is_refused_or_gone_shows_no_more_but_for_what_is_being_written() {
    let path = format!("/contexts/{SHARE}/chat/{}", numbered(1));
    let mut window = at(&path, cites, 390.0);
    let message = Id::View(InView::Message);
    go_to(&mut window, &message);
    window.text("Who was there?");
    window.frame();
    let shows = |window: &Shown| painted(window, "b").is_some();
    assert!(shows(&window));
    let mut read = |service: Answers| {
        let feed = window.app_mut().app.feed_mut();
        feed.answer = service;
        feed.state.run(Command::Reload).unwrap();
        feed.state.settle_with(service);
        rest(&mut window);
        let why = support::declared(&window, Region::Failure);
        let send = window.app().page().find(&Id::View(InView::Send)).unwrap();
        assert_eq!(window.app().app.state().draft(), "Who was there?");
        (shows(&window), why, send.refused)
    };
    let said = "The session couldn't be read, so nothing is sent to it.";
    let (is_there, why, send) = read(support::barred);
    let why = why.unwrap();
    assert!(!is_there && why.contains("this key may not read it") && why.ends_with("under Chat."));
    assert_eq!(send.as_deref(), Some(said));
    assert_eq!(read(cites), (true, None, None));

    let mut window = at(&path, cites, 390.0);
    assert!(shows(&window));
    let feed = window.app_mut().app.feed_mut();
    feed.state.run(Command::Reload).unwrap();
    feed.state.settle_with(support::deleted);
    rest(&mut window);
    assert!(!shows(&window));
    let why = support::declared(&window, Region::Failure).unwrap();
    assert_eq!(
        why,
        "This session is gone. The others of this context are under Chat."
    );
    support::shows(&window, &Id::Region(Region::Failure));
    assert_eq!(window.app().page().find(&Id::View(InView::Message)), None);
}

const LONG: &str =
    "a-very-long-name-of-a-file-that-goes-on-and-on-and-on-to-the-end-of-the-line.pdf";

/// A session that cites two places by one handle and one by another.
fn cites(request: &Request) -> Option<Answer> {
    Some(match request {
        Request::Session(..) => {
            let at = |item: &str| occurrence(item, "output");
            let other = numbered(9);
            let cited = format!(
                r#""citations":[{{"handle":"h1","occurrences":[{},{}]}},{{"handle":"h2","occurrences":[{}]}}]"#,
                at(PDF),
                at(&other),
                at(PDF),
            );
            let cites = turn(1, &[asked("a"), answered("b")]);
            let held = Held {
                turns: vec![cites.replace(r#""citations":[]"#, &cited)],
                ..Held::default()
            };
            let read = transcript(&numbered(1), &held);
            Answer::Session(Box::new(Ok(serde_json::from_str(&read).unwrap())))
        }
        Request::Cited(_) => Answer::Names(Names {
            contexts: Vec::new(),
            items: vec![(PDF.parse().unwrap(), LONG.to_owned())],
            ..Names::default()
        }),
        _ => return None,
    })
}

#[test]
fn the_citations_list_every_place_under_its_handle() {
    for width in [1280.0, 390.0] {
        let path = format!("/contexts/{SHARE}/chat/{}", numbered(1));
        let mut window = at(&path, cites, width);
        let open = Command::Begin(Task::Citations);
        window.app_mut().app.ask(open);
        window.frame();
        window.frame();
        let page = window.app().page();
        let state = window.app().app.state();
        let rows = state.controls().into_iter().filter_map(|it| match it {
            Focus::Dialog(row @ InDialog::Occurrence(_)) => page.find(&Id::Dialog(row)),
            _ => None,
        });
        let rows: Vec<_> = rows.map(|it| (it.name, it.about.unwrap())).collect();
        let names: Vec<_> = rows.iter().map(|(name, _)| name.as_str()).collect();
        let other = numbered(9);
        assert_eq!(names, [LONG, &other, LONG]);
        for ((_, about), handle) in rows.iter().zip(["h1", "h1", "h2"]) {
            let start = format!("{handle}, output, bytes ");
            assert!(about.starts_with(&start), "{about}");
        }
        let marks = window.app().marks().iter().filter_map(|mark| match mark {
            Mark::Text(text) => Some((text.text.as_str(), text.rect)),
            _ => None,
        });
        let marks: Vec<_> = marks.collect();
        let of = |words: &str| marks.iter().filter(|(text, _)| *text == words).count();
        assert_eq!([of("1."), of("h1"), of("2."), of("h2")], [1; 4], "{width}");
        assert_eq!([of(LONG), of(&other)], [2, 1]);
        for (text, rect) in &marks {
            assert!(rect.right <= width, "{text} is cut at {width}");
        }
    }
}

/// A session that cites one item in eight places. What it is called isn't known here.
fn cites_often(request: &Request) -> Option<Answer> {
    let Request::Session(..) = request else {
        return None;
    };
    let own = occurrence(PDF, "output");
    let places = (0..8).map(|at| own.replace(r#""start":0"#, &format!(r#""start":{at}"#)));
    let places = places.collect::<Vec<_>>().join(",");
    let cited = format!(r#""citations":[{{"handle":"h1","occurrences":[{places}]}}]"#);
    let cites = turn(1, &[asked("a"), answered("b")]);
    let held = Held {
        turns: vec![cites.replace(r#""citations":[]"#, &cited)],
        ..Held::default()
    };
    let read = transcript(&numbered(1), &held);
    Some(Answer::Session(Box::new(Ok(
        serde_json::from_str(&read).unwrap()
    ))))
}

/// The names of the items come once the last link of a dialog has the focus. Each is so long that where its place is goes
/// beneath it, so that all that is over the last link grows.
#[test]
fn a_link_in_a_dialog_stays_in_view_as_what_is_over_it_grows_and_one_scrolled_away_stays_away() {
    let opened = |height: f32| {
        let path = format!("/contexts/{SHARE}/chat/{}", numbered(1));
        let mut window = at(&path, cites_often, 640.0);
        window.resize((640.0, height));
        window.app_mut().app.ask(Command::Begin(Task::Citations));
        rest(&mut window);
        window
    };
    let name = |window: &mut Shown| {
        let feed = window.app_mut().app.feed_mut();
        feed.answer = cites;
        feed.state.settle_with(cites);
        rest(window);
    };
    let links = |window: &Shown| {
        let state = window.app().app.state();
        let rows = state.controls().into_iter().filter_map(|it| match it {
            Focus::Dialog(row @ InDialog::Occurrence(_)) => Some(Id::Dialog(row)),
            _ => None,
        });
        rows.collect::<Vec<_>>()
    };
    // Where there is room for all, before and after.
    let mut whole = opened(3000.0);
    let last = links(&whole).pop().unwrap();
    let first = links(&whole).remove(0);
    let far = |window: &Shown| {
        let [first, last] = [&first, &last].map(|id| support::whole(window, id));
        (last.top - first.top, last.height())
    };
    let before = far(&whole);
    name(&mut whole);
    let after = far(&whole);
    assert!(after.0 > before.0 + 100.0, "{before:?} {after:?}");
    for goes_away in [false, true] {
        let mut window = opened(300.0);
        go_to(&mut window, &last);
        window.rest();
        let is_shown = |window: &Shown| window.app().whole(&last).is_some();
        assert!(is_shown(&window));
        if goes_away {
            let body = support::whole(&window, &Id::Region(Region::Body));
            window.point(body.center());
            window.frame();
            window.wheel(Wheel {
                points: 2000.0,
                ..Wheel::default()
            });
            rest(&mut window);
            assert!(!is_shown(&window), "it isn't scrolled away");
        }
        name(&mut window);
        assert_eq!(window.app().page().find(&last).unwrap().name, LONG);
        assert_eq!(window.app().focus(), Some(&last));
        assert_eq!(
            is_shown(&window),
            !goes_away,
            "{:?}",
            support::extent(&window, &last)
        );
    }
}

/// Fifty sessions, and no more.
fn fifty(request: &Request) -> Option<Answer> {
    matches!(request, Request::Sessions(..)).then(|| {
        let rows: Vec<_> = (1..=50).map(|it| session(&numbered(it))).collect();
        page(&rows, false)
    })
}

/// The composer and the headings stay in reach, and the sessions go by beneath them, by wheel and by keyboard.
#[test]
fn the_sessions_scroll_beneath_a_head_that_stays() {
    for width in [1280.0, 390.0] {
        let mut window = list_at(fifty, width);
        let message = Id::View(InView::Message);
        let (first, last) = (row(1), row(50));
        let head = |window: &Shown| {
            let heading = painted(window, "Sessions").unwrap();
            (support::whole(window, &message), heading)
        };
        let before = head(&window);
        let shown = |window: &Shown, id: &Id| window.app().whole(id).is_some();
        assert!(shown(&window, &first) && !shown(&window, &last));
        if width > 700.0 {
            // As far apart as a context's items, with a name and a line under it.
            let tops = [1, 2, 3].map(|it| support::whole(&window, &row(it)).top);
            assert_eq!([tops[1] - tops[0], tops[2] - tops[1]], [63.0; 2]);
        }
        window.point(support::whole(&window, &first).center());
        window.wheel(Wheel {
            points: -9000.0,
            ..Wheel::default()
        });
        for _ in 0..3 {
            window.frame();
        }
        assert!(!shown(&window, &first) && shown(&window, &last), "{width}");
        assert_eq!(head(&window), before, "{width}");
        for _ in 0..80 {
            window.tab(false);
            window.frame();
            window.frame();
            let focus = window.app().focus().cloned();
            if let Some(id @ Id::View(InView::Session(_))) = &focus {
                assert!(shown(&window, id), "{id:?} is in view, at {width}");
            }
            assert_eq!(head(&window), before, "{focus:?}, at {width}");
        }
    }
}

/// A list that can't be read says why as an alert, and one that is being made says that it is.
#[test]
fn what_fails_of_the_list_is_an_alert_and_what_is_on_its_way_a_status() {
    fn fails(request: &Request) -> Option<Answer> {
        matches!(request, Request::Sessions(..)).then(|| request.failed(silence()))
    }
    let role = |window: &Shown, region| {
        let id = node_id(&Id::Region(region));
        window.told(|heard| heard.nodes.get(&id).map(|it| (it.role, it.label.clone())))
    };
    let mut window = list(fails);
    window.rest();
    let why = silence().to_string();
    let alert = Some((Role::Alert, Some(why.as_str().into())));
    assert_eq!(role(&window, Region::Unlisted), alert);
    assert!(painted(&window, &why).is_some());
    let mut window = list(two);
    let sending = "Sending\u{2026}";
    let heading = painted(&window, "Sessions");
    assert_eq!(painted(&window, sending), None);
    go_to(&mut window, &Id::View(InView::Message));
    window.text("Who was there?");
    window.frame();
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    window.frame();
    assert!(painted(&window, sending).is_some());
    let status = Some((Role::Status, Some(sending.into())));
    assert_eq!(role(&window, Region::Sending), status);
    assert_eq!(painted(&window, "Sessions"), heading, "nothing moves");
}

/// What comes back is in the field where that is empty, and the caret after it. Where anything is typed by then it stands
/// over the field, and the caret in what is typed stays where it was.
#[test]
fn a_person_types_on_after_what_came_back_and_where_they_were_in_what_they_had_typed_since() {
    for (since, left, due) in [
        ("", 0, "hello more"),
        ("ab", 0, "ab more"),
        ("ab", 1, "a moreb"),
    ] {
        let mut window = list(two);
        go_to(&mut window, &Id::View(InView::Message));
        window.text("hello");
        window.frame();
        window.press(Key::Enter, Modifiers::NONE);
        window.frame();
        window.text(since);
        window.frame();
        for _ in 0..left {
            window.press(Key::Left, Modifiers::NONE);
        }
        window.frame();
        let listens = window.app().app.state().listens().into_iter();
        let mut posts = listens.filter(|it| matches!(it.source, Source::Message(..)));
        let post = posts.next().unwrap();
        let refused = Heard::Refused(Trouble::Failed(silence()));
        window.app_mut().app.feed_mut().state.hear(&post, refused);
        window.frame();
        window.text(" more");
        window.frame();
        window.frame();
        let state = window.app().app.state();
        assert_eq!(state.draft(), due);
        let apart: Vec<_> = state.unsent().map(|it| it.text()).collect();
        let is_apart = !since.is_empty();
        assert_eq!(apart, ["hello"][..usize::from(is_apart)]);
        assert_eq!(painted(&window, "hello").is_some(), is_apart);
    }
}

/// What fits is no stop on Tab's way, wherever in the window rounding puts it.
#[test]
fn a_dialog_that_fits_does_not_scroll() {
    let mut window = list(two);
    for (command, size) in [
        (Command::ShowHelp, 722..732_u16),
        (Command::Begin(Task::CreateContext), 400..430),
    ] {
        window.app_mut().app.ask(command.clone());
        for (width, height) in size.map(|height| (f32::from(height) / 2.0 + 500.3, height)) {
            window.resize((width, f32::from(height)));
            window.frame();
            window.frame();
            for _ in 0..6 {
                window.tab(false);
                window.frame();
                let focus = window.app().focus();
                let body = Id::Region(Region::Body);
                assert_ne!(focus, Some(&body), "{command:?} at {width}, {height}");
            }
        }
        window.app_mut().app.ask(Command::Close);
        window.frame();
    }
}
