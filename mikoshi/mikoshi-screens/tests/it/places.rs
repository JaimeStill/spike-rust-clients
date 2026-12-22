//! Going back and forward: a view comes back as it was left, with what a person has written there.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{Bare, open};
use mikoshi_fixture::answers::{SHARE, item, occurrence};
use mikoshi_fixture::chat::{self as fixture, Held, SESSION, answered, asked, numbered};
use mikoshi_screens::Screen;
use mikoshi_screens::screen::Id;
use mikoshi_state::command::{Command, Field};
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::state::Start;
use native_own::Window;
use native_toolkit::Wheel;
use native_toolkit::contract::{Driver, Mark};
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{Point, Rect};

type Shown = Window<Screen<Bare>>;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000011";

/// Two sessions of forty turns, each of which cites an item.
fn service(request: &Request) -> Option<Answer> {
    Some(match request {
        Request::Session(_, session) => {
            let id = session.to_string();
            let turns = (1..=40)
                .map(|seq| {
                    let cites = format!(
                        r#""citations":[{{"handle":"h1","occurrences":[{}]}}]"#,
                        occurrence(ITEM, "output")
                    );
                    let said = [
                        asked(&format!("Question {seq} of {id}?")),
                        answered(&format!("Answer {seq}, as the source has it [h1].")),
                    ];
                    fixture::turn(seq, &said).replace(r#""citations":[]"#, &cites)
                })
                .collect();
            let held = Held {
                turns,
                ..Held::default()
            };
            let read = fixture::transcript(&id, &held);
            Answer::Session(Box::new(Ok(serde_json::from_str(&read).unwrap())))
        }
        Request::Item(_) => {
            let read = item(ITEM, "atp.pdf");
            Answer::Item(Box::new(Ok(serde_json::from_str(&read).unwrap())))
        }
        _ => return None,
    })
}

fn session(id: &str) -> Location {
    Location::Session {
        context: SHARE.parse().unwrap(),
        session: id.parse().unwrap(),
        agent: None,
    }
}

fn at(location: Location, width: f32) -> Shown {
    let start = Start {
        location,
        is_wide: width > 700.0,
        ..Start::default()
    };
    open(start, service, width)
}

fn rest(window: &mut Shown) {
    window.frame();
    window.rest();
}

fn run(window: &mut Shown, command: Command) {
    window.app_mut().app.ask(command);
    rest(window);
}

/// The words painted right of the side pane, each with its place.
fn picture(window: &Shown) -> Vec<(String, Rect)> {
    let marks = window.app().marks().iter();
    let words = marks.filter_map(|mark| match mark {
        Mark::Text(text) if text.rect.left > 330.0 && text.rect.top > 60.0 => {
            Some((text.text.clone(), text.rect))
        }
        _ => None,
    });
    words.collect()
}

#[test]
fn a_session_comes_back_as_it_was_left_with_what_is_written_there() {
    for through_another in [false, true] {
        let mut window = at(session(SESSION), 1280.0);
        run(
            &mut window,
            Command::Write(Field::Message, "half a thought".to_owned()),
        );
        window.point(Point::new(800.0, 400.0));
        rest(&mut window);
        window.wheel(Wheel {
            points: 900.0,
            ..Wheel::default()
        });
        rest(&mut window);
        // A link of the conversation has the focus.
        for _ in 0..60 {
            window.tab(false);
            rest(&mut window);
            if matches!(window.app().focus(), Some(Id::Link(_))) {
                break;
            }
        }
        // Halfway: neither the first question nor the last answer shows.
        let words: String = picture(&window)
            .into_iter()
            .map(|(words, _)| words)
            .collect();
        assert!(
            !words.contains("Question 1 of") && !words.contains("Answer 40,"),
            "{words}"
        );
        let (left, had) = (picture(&window), window.app().focus().cloned());
        assert!(matches!(had, Some(Id::Link(_))), "{had:?}");
        window.press(Key::Enter, Modifiers::NONE);
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&Id::View(InView::Top)));
        let mut backs = 1;
        if through_another {
            run(&mut window, Command::Open(session(&numbered(9))));
            backs += 1;
        }
        for _ in 0..backs {
            window.travel(true, true);
            window.frame();
            rest(&mut window);
        }
        let state = window.app().app.state();
        assert_eq!(state.location(), session(SESSION));
        assert_eq!(state.draft(), "half a thought");
        assert_eq!(picture(&window), left, "through another: {through_another}");
        assert_eq!(window.app().focus(), had.as_ref());
    }
}
