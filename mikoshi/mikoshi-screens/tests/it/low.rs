//! What a person finds by the keyboard in a low window, at the largest text, under a banner that is as high as half of it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{Bare, open};
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{SHARE, item};
use mikoshi_fixture::chat::{numbered as chat, session};
use mikoshi_screens::Screen;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Request};
use mikoshi_state::settings::{Setting, Settings, TextSize};
use mikoshi_state::state::Start;
use native_core::page::Page;
use native_own::Window;
use native_toolkit::contract::{Driver, Ink};
use native_toolkit::{Rect, Wheel};

type Shown = Window<Screen<Bare>>;

fn numbered(number: usize) -> String {
    format!("01a28f30-0000-7000-8000-{number:012}")
}

/// Twelve items, the first of them alone, and six sessions.
fn service(request: &Request) -> Option<Answer> {
    fn page<T>(items: Vec<T>) -> Page<T> {
        Page {
            size: 20,
            more: false,
            next: None,
            page: Some(1),
            total: Some(items.len() as u64),
            items,
        }
    }
    let own = |it: usize| item(&numbered(it), &format!("file-{it}.pdf"));
    Some(match request {
        Request::Covered(..) => {
            let items = (1..=12).map(|it| Ok(serde_json::from_str(&own(it)).unwrap()));
            Answer::Covered(Ok(Covered {
                below: vec![None; 12],
                page: page(items.collect()),
            }))
        }
        Request::Item(_) => {
            let detail: ItemDetail = serde_json::from_str(&own(1)).unwrap();
            Answer::Item(Box::new(Ok(detail)))
        }
        Request::Sessions(..) => {
            let rows = (1..=6).map(|it| Ok(serde_json::from_str(&session(&chat(it))).unwrap()));
            Answer::Sessions(Ok(page(rows.collect())))
        }
        _ => return None,
    })
}

fn at(path: &str, height: f32) -> Shown {
    opened(path, height, true)
}

fn opened(path: &str, height: f32, is_read_only: bool) -> Shown {
    let mut start = Start {
        location: Location::read(path),
        is_wide: false,
        is_read_only,
        downloads: Some("/downloads".into()),
        ..Start::default()
    };
    start.left.settings = Settings::default().with(Setting::TextSize(TextSize::Largest));
    let mut window = open(start, service, 390.0);
    window.resize((390.0, height));
    window.frame();
    window.rest();
    window
}

fn place(window: &Shown, id: &Id) -> Rect {
    let mut places = window.app().places();
    let place = places.find(|(own, ..)| *own == id);
    place.map_or(Rect::default(), |(_, it, _)| it)
}

/// Each control of the main view has the focus in turn, and each is as high then as it is in a window with room for all:
/// a control is told of only as much as shows.
#[test]
fn each_control_that_the_focus_comes_to_shows_whole() {
    for (path, least) in [
        (format!("/contexts/{SHARE}"), 16),
        (format!("/contexts/{SHARE}/items/{}", numbered(1)), 5),
        (format!("/contexts/{SHARE}/chat"), 9),
    ] {
        let whole = at(&path, 3000.0);
        for height in [676.0, 620.0, 500.0, 440.0] {
            let mut window = at(&path, height);
            let mut seen = Vec::new();
            for _ in 0..60 {
                window.tab(false);
                window.frame();
                window.rest();
                let Some(id) = window.app().focus().cloned() else {
                    continue;
                };
                let Id::View(control) = id.clone() else {
                    continue;
                };
                let (shown, all) = (place(&window, &id), place(&whole, &id));
                let is_whole = (shown.height() - all.height()).abs() < 1.0;
                assert!(
                    is_whole && shown.bottom <= height,
                    "{path} at {height}: {control:?} is at {shown:?}, and {} high of itself",
                    all.height()
                );
                if seen.contains(&control) {
                    break;
                }
                seen.push(control);
            }
            assert!(seen.len() >= least, "{path} at {height}: only {seen:?}");
        }
    }
}

#[test]
fn a_banner_stays_unless_it_would_take_more_than_half_of_the_room() {
    let banner = Id::Region(Region::ReadOnly);
    for (height, stays) in [(844.0, true), (500.0, false)] {
        let mut window = at(&format!("/contexts/{SHARE}"), height);
        let before = place(&window, &banner);
        assert!(before.height() > 100.0, "{height}: it says so at first");
        for _ in 0..60 {
            window.tab(false);
            window.frame();
            if window.app().focus() == Some(&Id::View(InView::PageNumber)) {
                break;
            }
        }
        window.rest();
        let after = place(&window, &banner);
        assert_eq!(before == after, stays, "{height}: {before:?} {after:?}");
    }
}

/// A message scrolled away from comes back with its caret as a person types on, whether or not the field grows by it, and by
/// the wheel alone it doesn't.
#[test]
fn what_is_typed_brings_the_field_into_view_and_the_wheel_alone_does_not() {
    let message = Id::View(InView::Message);
    let path = format!("/contexts/{SHARE}/chat");
    let whole = opened(&path, 3000.0, false);
    let line = place(&whole, &message).height();
    for typed in ["x", &format!("{}x", "words\n".repeat(12))] {
        for height in [500.0, 440.0] {
            let mut window = opened(&path, height, false);
            for _ in 0..60 {
                if window.app().focus() == Some(&message) {
                    break;
                }
                window.tab(false);
                window.frame();
                window.rest();
            }
            assert_eq!(window.app().focus(), Some(&message));
            window.text("one ");
            window.frame();
            window.rest();
            let view = place(&window, &Id::Region(Region::View));
            window.point(view.center());
            window.frame();
            for points in [2000.0, -2000.0] {
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                window.frame();
                window.rest();
                if place(&window, &message).height() < line - 1.0 {
                    break;
                }
            }
            let away = place(&window, &message);
            assert!(away.height() < line - 1.0, "at {height} it shows: {away:?}");
            window.text(typed);
            window.frame();
            window.rest();
            let field = place(&window, &message);
            assert!(field.height() > line - 1.0, "at {height}: {field:?}");
            assert!(field.bottom <= height, "at {height}: {field:?}");
            // The caret shows in it, whole.
            let screen = window.screen();
            let mut carets = screen.iter().filter_map(|out| match out.what {
                Ink::Fill(at, _) if at.width() < 4.0 && at.height() > 10.0 => {
                    Some(at.cut(&out.clip))
                }
                _ => None,
            });
            let caret = carets.find(|at| field.contains(at.center()));
            let caret = caret.unwrap_or_else(|| panic!("at {height}: no caret in {field:?}"));
            assert!(
                caret.height() > 15.0 && caret.bottom <= field.bottom,
                "{caret:?}"
            );
        }
    }
}
