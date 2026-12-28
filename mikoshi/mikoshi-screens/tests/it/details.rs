//! The details of an item as a person meets them: beside its content where there is room for both, in a drawer over it where there
//! isn't, and over a whole phone; and the strip of the viewer's own controls, which stands beneath the content of every kind.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::item::{Numbered, line_at, top_of};
use crate::support::{self, Shown, press, rest, says, state, tab_to};
use crate::{film, pdf, sound};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::details::{Fit, Tab};
use mikoshi_state::focus::{InDetails, InView};
use mikoshi_state::settings::TextSize;
use native_contract::Driver;
use native_interface::Key;
use native_interface::aria::Role;
use native_surface::{Point, Rect, Wheel};

const BUTTON: Id = Id::View(InView::Details);
const TABS: Id = Id::Details(InDetails::Tabs);
const CLOSE: Id = Id::Details(InDetails::Close);
const DETAILS: Id = Id::Region(Region::Details);
const LISTED: Id = Id::Region(Region::Listed);
/// Wide enough for both, for a drawer, and for neither.
const WINDOWS: [((f32, f32), Fit); 4] = [
    ((1280.0, 720.0), Fit::Beside),
    ((1280.0, 300.0), Fit::Drawer),
    ((700.0, 800.0), Fit::Drawer),
    ((390.0, 844.0), Fit::Whole),
];

/// A text that is read from its middle on, with the line that stands there.
fn reading(size: (f32, f32)) -> (Shown, Numbered) {
    let mut window = crate::item::lines(size);
    let shown = support::shows(&window, &LISTED);
    window.point(shown.center());
    window.wheel(Wheel {
        points: -900.0,
        ..Wheel::default()
    });
    rest(&mut window);
    let shown = support::shows(&window, &LISTED);
    let line = line_at(&window, shown.top + 20.0).unwrap();
    (window, line)
}

fn stays(window: &Shown, line: &Numbered, case: &str) {
    let now = top_of(window, line);
    let is_there = now.is_some_and(|now| (now - line.2).abs() < 1.5);
    assert!(is_there, "{case}: {line:?} is at {now:?}");
}

/// They are closed until a person asks, and stand where there is room for them. What was read stays where it is, and the keyboard
/// comes back to the button that opened them.
#[test]
fn they_open_where_there_is_room_and_what_was_read_stays() {
    for (size, fit) in WINDOWS {
        for by in [CLOSE, BUTTON, DETAILS] {
            let case = format!("{size:?}, by {by:?}");
            let (mut window, line) = reading(size);
            assert!(!state(&window).shows_details(), "{case}: nobody asked");
            assert_eq!(state(&window).details_fit(), fit, "{case}");
            assert!(support::is_gone(&window, &DETAILS), "{case}");
            tab_to(&mut window, &BUTTON);
            press(&mut window, Key::Enter);
            assert!(state(&window).shows_details(), "{case}");
            let whole = Rect::sized(Point::ZERO, size.0, size.1);
            let own = support::extent(&window, &DETAILS);
            let content = support::extent(&window, &LISTED);
            match fit {
                Fit::Beside => {
                    assert!(content.right < own.left, "{case}: {content:?}, {own:?}");
                    assert_eq!(content.top, own.top, "{case}");
                    let bar = support::extent(&window, &BUTTON);
                    assert!(bar.bottom <= own.top, "{case}: they are over the bar");
                    assert_eq!(window.app().focus(), Some(&BUTTON), "{case}");
                }
                Fit::Drawer => {
                    assert_eq!((own.right, own.top), (whole.right, whole.top), "{case}");
                    let left = own.left / size.0;
                    assert!((0.1..0.8).contains(&left), "{case}: {own:?}");
                }
                Fit::Whole => {
                    assert_eq!(own, whole, "{case}");
                    let name = support::declared(&window, Region::DetailsOf);
                    assert!(says(&window, &name.unwrap()), "{case}: whose they are");
                }
            }
            support::apart(&window, &case);
            let says_kind = support::declared(&window, Region::Fact(0));
            assert_eq!(says_kind.as_deref(), Some("Kind: Markdown text"), "{case}");
            if fit != Fit::Beside {
                assert_eq!(window.app().focus(), Some(&TABS), "{case}");
            }

            if by == CLOSE {
                window.click(support::whole(&window, &CLOSE).center());
                rest(&mut window);
            } else if fit != Fit::Beside {
                // As from what lies over everything. The button is under them there, and its key isn't heard.
                press(&mut window, Key::Escape);
            } else {
                press(&mut window, Key::Char('i'));
            }
            assert!(!state(&window).shows_details(), "{case}");
            assert!(support::is_gone(&window, &DETAILS), "{case}");
            assert_eq!(window.app().focus(), Some(&BUTTON), "{case}");
            stays(&window, &line, &case);
        }
    }
}

/// The ground beside a drawer closes it, as the press on it ends. A press that begins on the drawer, or ends there, doesn't.
#[test]
fn a_press_beside_the_drawer_closes_it_and_does_nothing_else() {
    let (size, _) = WINDOWS[2];
    for (down_on_it, up_on_it) in [(true, true), (true, false), (false, true), (false, false)] {
        let (mut window, _) = reading(size);
        tab_to(&mut window, &BUTTON);
        press(&mut window, Key::Enter);
        let own = support::extent(&window, &DETAILS);
        // On the panel's ground, and on a button of the item's that it dims.
        let beside = Point::new(own.left / 2.0, own.center().y);
        let at = |is_on| if is_on { own.center() } else { beside };
        window.point(at(down_on_it));
        window.button(at(down_on_it), false, true);
        window.frame();
        assert!(state(&window).shows_details(), "the press isn't over");
        window.point(at(up_on_it));
        window.button(at(up_on_it), false, false);
        rest(&mut window);
        let closes = !down_on_it && !up_on_it;
        assert_eq!(
            !state(&window).shows_details(),
            closes,
            "{down_on_it}, {up_on_it}"
        );
    }
}

/// The arrows go from one tab to the next, and a tool hears a list of tabs and the panel of the one that shows.
#[test]
fn the_tabs_are_gone_through_by_the_arrows_and_heard_as_tabs() {
    for (size, _) in WINDOWS {
        let (mut window, _) = reading(size);
        press(&mut window, Key::Char('i'));
        assert!(state(&window).shows_details(), "{size:?}: by its key");
        tab_to(&mut window, &TABS);
        for (key, tab) in [(Key::Right, Tab::Events), (Key::Left, Tab::Metadata)] {
            press(&mut window, key);
            assert_eq!(state(&window).details_tab(), tab, "{size:?}");
            assert_eq!(window.app().focus(), Some(&TABS), "{size:?}");
            let list = support::heard(&window, &TABS).unwrap();
            assert_eq!(list.role, Role::TabList);
            let panel = support::heard(&window, &Id::Region(Region::Panel)).unwrap();
            assert_eq!(panel.role, Role::TabPanel);
            assert_eq!(panel.label.as_deref(), Some(tab.name()));
            let tabs = window.told(|heard| {
                let tabs = heard.nodes.values().filter(|it| it.role == Role::Tab);
                let tabs = tabs.map(|it| (it.label.clone().unwrap_or_default(), it.selected));
                tabs.collect::<Vec<_>>()
            });
            assert_eq!(tabs.len(), 2, "{tabs:?}");
            for (name, selected) in tabs {
                assert_eq!(selected, Some(name == tab.name()), "{name}");
            }
        }
    }
}

/// In a low window it has the head scroll away, where the content has nothing more to show.
#[test]
fn the_wheel_over_the_strip_turns_what_is_over_it() {
    let mut window = sound::unasked((390.0, 360.0), TextSize::default());
    let play = support::whole(&window, &Id::View(InView::Play));
    let before = support::extent(&window, &LISTED).top;
    window.point(play.center().moved(100.0, 0.0));
    window.wheel(Wheel {
        points: -20.0,
        ..Wheel::default()
    });
    rest(&mut window);
    assert_eq!(support::extent(&window, &LISTED).top, before - 20.0);
    assert_eq!(support::whole(&window, &Id::View(InView::Play)), play);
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
            ];
            for (what, mut window, control) in kinds {
                let case = format!("{what} at {size:?}, {text:?}");
                let view = support::extent(&window, &Id::Region(Region::View));
                // In a low window the head is over what there is room for, and is scrolled away.
                window.point(Point::new(view.center().x, view.top + 30.0));
                window.wheel(Wheel {
                    points: -5000.0,
                    ..Wheel::default()
                });
                rest(&mut window);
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
