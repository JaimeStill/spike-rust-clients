//! The strip of a viewer's own controls, which stands beneath the content of every kind of file that has any.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, rest};
use crate::{film, pdf, sound};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::InView;
use mikoshi_state::settings::TextSize;
use native_components::InPlayer;
use native_contract::Driver;
use native_surface::{Point, Wheel};
use std::collections::HashMap;

const LISTED: Id = Id::Region(Region::Listed);
const NAME: Id = Id::View(InView::Top);

/// In a low window it has the head scroll away with the content.
#[test]
fn the_wheel_over_the_strip_turns_what_is_over_it() {
    let mut window = sound::unasked((390.0, 360.0), TextSize::default());
    let play = support::whole(&window, &Id::View(InView::Play));
    let before = support::extent(&window, &NAME).top;
    window.point(play.center().moved(100.0, 0.0));
    window.wheel(Wheel {
        points: -20.0,
        ..Wheel::default()
    });
    rest(&mut window);
    assert_eq!(support::extent(&window, &NAME).top, before - 20.0);
    assert_eq!(support::whole(&window, &Id::View(InView::Play)), play);
}

/// A person never has one scroll bar beside another: where the head leaves the content too little room, it scrolls with that from the
/// first point on, and where there is room it stays.
#[test]
fn the_head_scrolls_with_the_content_or_stays() {
    let largest = *TextSize::ALL.last().unwrap();
    for (high, text, scrolls) in [
        (720.0, largest, true),
        (360.0, TextSize::default(), true),
        (844.0, TextSize::default(), false),
    ] {
        for (kind, mut window) in [
            ("a PDF", pdf::nine((390.0, high), text)),
            ("a sound", sound::unasked((390.0, high), text)),
        ] {
            let case = format!("{kind} at {high}, {text:?}");
            let before = support::extent(&window, &NAME).top;
            let at = support::shows(&window, &LISTED).center();
            window.point(at);
            window.wheel(Wheel {
                points: -20.0,
                ..Wheel::default()
            });
            rest(&mut window);
            let by = before - support::extent(&window, &NAME).top;
            let expected = if scrolls { 20.0 } else { 0.0 };
            assert!((by - expected).abs() < 0.1, "{case}: {by}");
        }
    }
}

/// Nor does the page scroll by a few points beside the content, at whichever height the one becomes the other.
#[test]
fn at_no_height_does_the_page_scroll_beside_the_content() {
    let largest = *TextSize::ALL.last().unwrap();
    let sound = sound::unasked((390.0, 640.0), TextSize::default());
    // On the way down and up again, for whether the head scrolls goes by how the frame before was laid out.
    for (mut window, highs) in [
        (sound, 360_u16..=640),
        (pdf::nine((390.0, 960.0), largest), 480..=960),
    ] {
        let step = 8;
        let mut rooms = HashMap::new();
        let down = highs.clone().rev().step_by(step);
        for high in down.chain(highs.step_by(step)) {
            window.resize((390.0, f32::from(high)));
            rest(&mut window);
            let own = support::extent(&window, &LISTED);
            let room = *rooms.entry(high).or_insert(own.height());
            assert_eq!(own.height(), room, "at {high}, as on the way down");
            // Over the name, where nothing but the page has a use for the wheel.
            window.point(support::shows(&window, &NAME).center());
            for points in [-5000.0, 5000.0] {
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                rest(&mut window);
                assert_eq!(support::extent(&window, &LISTED).top, own.top, "at {high}");
            }
        }
    }
}

/// As the wheel does, a finger that draws the content to its end draws the page from there on, without being lifted.
#[test]
fn a_finger_goes_on_from_the_end_of_the_content_to_the_page() {
    let mut window = sound::unasked((390.0, 420.0), *TextSize::ALL.last().unwrap());
    let turn = |window: &mut support::Shown, points: f32| {
        window.wheel(Wheel {
            points,
            ..Wheel::default()
        });
        rest(window);
    };
    // The page by its head, until enough of the content shows.
    let head = support::extent(&window, &Id::Region(Region::View)).top + 20.0;
    window.point(Point::new(195.0, head));
    let by = support::extent(&window, &LISTED).top - 260.0;
    turn(&mut window, -by);
    // The content to its end, and back by a little.
    window.point(support::shows(&window, &LISTED).center());
    turn(&mut window, -5000.0);
    turn(&mut window, 40.0);
    let before = support::extent(&window, &LISTED).top;
    let at = support::shows(&window, &LISTED).center();
    window.finger(at, true);
    window.frame();
    for step in 1_u8..=12 {
        window.point(at.moved(0.0, -10.0 * f32::from(step)));
        window.frame();
    }
    window.finger(at.moved(0.0, -120.0), false);
    rest(&mut window);
    let by = before - support::extent(&window, &LISTED).top;
    assert!((40.0..=80.5).contains(&by), "the page went by {by}");
}

/// For each kind of file its own controls stand at the content's lower edge, cover none of it, stay in view in a low window, and
/// have none of the file's own actions among them.
#[test]
fn a_viewers_controls_stand_on_one_strip_beneath_the_content() {
    let largest = *TextSize::ALL.last().unwrap();
    let sizes = [
        (1280.0, 720.0),
        (390.0, 844.0),
        (1280.0, 420.0),
        (390.0, 420.0),
    ];
    for size in sizes {
        for text in [TextSize::default(), largest] {
            let play = Id::View(InView::Play);
            let kinds = [
                ("a PDF", pdf::nine(size, text), Id::PageNumber),
                ("a sound", sound::unasked(size, text), play.clone()),
                ("a video", film::unasked(size, text), play),
                (
                    "a video that plays",
                    film::played(size, text, film::film((320, 180))).0,
                    Id::Player(InPlayer::Bar),
                ),
            ];
            for (what, mut window, control) in kinds {
                let case = format!("{what} at {size:?}, {text:?}");
                let view = support::extent(&window, &Id::Region(Region::View));
                // In a low window the head is over what there is room for, and is scrolled away.
                window.point(Point::new(view.center().x, view.top + 30.0));
                // Once for the content, if that is what is under the pointer, and once for all of it.
                for _ in 0..2 {
                    window.wheel(Wheel {
                        points: -5000.0,
                        ..Wheel::default()
                    });
                    // One that plays asks for frames for as long as it does.
                    (0..90).for_each(|_| window.frame());
                }
                let own = support::whole(&window, &control);
                let content = support::extent(&window, &LISTED);
                assert!(content.bottom <= own.top, "{case}: {content:?}, {own:?}");
                assert!(
                    own.top - content.bottom < 60.0,
                    "{case}: {content:?}, {own:?}"
                );
                assert!(own.bottom <= view.bottom, "{case}: {own:?} in {view:?}");
                assert!(content.height() >= 20.0, "{case}: {content:?}");
                let actions = [
                    InView::Save,
                    InView::Details,
                    InView::OpenCopy,
                    InView::Delete,
                ];
                for action in actions {
                    let at = window.app().extent(&Id::View(action.clone()));
                    let is_on = at.is_some_and(|it| it.bottom > content.bottom);
                    assert!(!is_on, "{case}: {action:?} is among them");
                }
                support::apart(&window, &case);
            }
        }
    }
}
