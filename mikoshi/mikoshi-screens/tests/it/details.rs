//! The details of an item as a person meets them: beside its content where there is room for both, in a drawer over it where there
//! isn't, and over a whole phone.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::item::{Numbered, line_at, top_of};
use crate::support::{self, Shown, press, rest, says, state, tab_to};
use mikoshi_domain::content::Part;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::recording::State as Stands;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::Command;
use mikoshi_state::details::{Fit, Tab};
use mikoshi_state::focus::{InDetails, InView};
use mikoshi_state::settings::TextSize;
use native_contract::{Driver, Mark};
use native_interface::Key;
use native_interface::aria::Role;
use native_surface::{Point, Rect, Wheel};

const BUTTON: Id = Id::View(InView::Details);
const TABS: Id = Id::Details(InDetails::Tabs);
const CLOSE: Id = Id::Details(InDetails::Close);
const DETAILS: Id = Id::Region(Region::Details);
const LISTED: Id = Id::Region(Region::Listed);
/// Wide enough for both, for a drawer, and for neither. The first leaves an item as much room as a window of 1280 does with the ways to
/// the areas beside it.
const WINDOWS: [((f32, f32), Fit); 4] = [
    ((1200.0, 720.0), Fit::Beside),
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

/// What a tool hears of the button: whether it stays pressed. Its name is the same either way.
fn is_pressed(window: &Shown) -> Option<bool> {
    let own = support::heard(window, &BUTTON).unwrap();
    assert_eq!(own.label.as_deref(), Some("Details"));
    own.checked
}

/// They are closed until a person asks, and stand where there is room for them. What was read stays where it is, and the keyboard
/// comes back to the button that opened them.
#[test]
fn they_open_where_there_is_room_and_what_was_read_stays() {
    for (size, fit) in WINDOWS {
        for by in [CLOSE, BUTTON, DETAILS] {
            let case = format!("{size:?}, by {by:?}");
            let (mut window, _) = reading(size);
            assert!(!state(&window).shows_details(), "{case}: nobody asked");
            assert_eq!(state(&window).details_fit(), fit, "{case}");
            assert!(support::is_gone(&window, &DETAILS), "{case}");
            assert_eq!(is_pressed(&window), Some(false), "{case}");
            tab_to(&mut window, &BUTTON);
            // In a low window the bar scrolls with what is read, and coming to it has turned that.
            let shown = support::shows(&window, &LISTED);
            let line = line_at(&window, shown.bottom - 30.0).unwrap();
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
                    assert_eq!(is_pressed(&window), Some(true), "{case}");
                    let chosen = window.app().app.theme().accent.tint;
                    let mut marks = window.app().marks().iter();
                    let is_filled = marks.any(
                        |it| matches!(it, Mark::Fill(at, ink) if (*at, *ink) == (bar, chosen)),
                    );
                    assert!(is_filled, "{case}: it looks so too");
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

/// While they stand beside it, too, where the lines break anew: the line that a person reads is the one at the top.
#[test]
fn the_line_that_is_read_stays_while_they_are_open() {
    let words = "and it goes on so for longer than any line that has room here. ".repeat(6);
    let lines: String = (0..80).map(|at| format!("<{at}> {words}\n\n")).collect();
    let it = crate::item::text(Kind::Markdown, &lines, Part::Whole, None);
    let mut window = crate::item::of(WINDOWS[0].0, it);
    let shown = support::shows(&window, &LISTED);
    window.point(shown.center());
    window.wheel(Wheel {
        points: -2000.0,
        ..Wheel::default()
    });
    rest(&mut window);
    // Some lines further down than its paragraph begins, so that a place that is lost shows.
    let mut line = line_at(&window, shown.top + 4.0).unwrap();
    for _ in 0..6 {
        if line.1 > 200 {
            break;
        }
        window.wheel(Wheel {
            points: -24.0,
            ..Wheel::default()
        });
        rest(&mut window);
        line = line_at(&window, shown.top + 4.0).unwrap();
    }
    let lines = |window: &Shown| {
        let mut marks = window.app().marks().iter();
        marks.find_map(|it| match it {
            Mark::Text(it) if it.text == line.0 => Some(it.lines.len()),
            _ => None,
        })
    };
    let before = lines(&window).unwrap();
    assert!(line.1 > 200, "{line:?}");
    press(&mut window, Key::Char('i'));
    assert!(lines(&window).unwrap() > before, "it is broken anew");
    // It may begin a few letters sooner now, and then stands a line higher or lower.
    let now = top_of(&window, &line).unwrap();
    assert!((now - line.2).abs() < 30.0, "{line:?} is at {now}");
    press(&mut window, Key::Char('i'));
    let now = top_of(&window, &line).unwrap();
    assert!((now - line.2).abs() < 30.0, "{line:?} is at {now} again");

    let mut window = crate::pdf::nine(WINDOWS[0].0, TextSize::default());
    window.point(support::shows(&window, &Id::Region(Region::Pages)).center());
    window.wheel(Wheel {
        points: -3000.0,
        ..Wheel::default()
    });
    rest(&mut window);
    let page = |window: &Shown| support::declared(window, Region::PageRead).unwrap();
    let read = page(&window);
    assert_ne!(read, "Page 1 of 9");
    for _ in 0..2 {
        press(&mut window, Key::Char('i'));
        assert_eq!(page(&window), read);
    }
}

/// Nor does a film stop as they come or go.
#[test]
fn what_plays_plays_on_as_they_open_and_close() {
    for (size, fit) in WINDOWS {
        let made = crate::film::film((1280, 720));
        let (mut window, film) = crate::film::played(size, TextSize::default(), made);
        for command in [Command::ToggleDetails, Command::ToggleDetails] {
            window.app_mut().app.ask(command);
            for _ in 0..3 {
                window.frame();
            }
            assert_eq!(film.now().state, Stands::Playing, "{fit:?}");
        }
        assert!(!state(&window).shows_details());
    }
}

/// What a person has open stays so where the window comes to have room beside the content, with the keyboard in it. What stands beside
/// that isn't put over it, and is there again with the room.
#[test]
fn they_stay_as_a_person_left_them_while_the_window_is_resized() {
    let (beside, over) = (WINDOWS[0].0, WINDOWS[2].0);
    let (mut window, _) = reading(over);
    press(&mut window, Key::Char('i'));
    press(&mut window, Key::Right);
    let is_open = |window: &Shown, fit: Fit| {
        let state = state(window);
        assert_eq!(
            (state.details_fit(), state.details_tab()),
            (fit, Tab::Events)
        );
        assert_eq!(state.shows_details(), !support::is_gone(window, &DETAILS));
        state.shows_details()
    };
    assert!(is_open(&window, Fit::Drawer));
    window.resize(beside);
    rest(&mut window);
    assert!(is_open(&window, Fit::Beside));
    assert_eq!(window.app().focus(), Some(&TABS));
    window.resize(over);
    rest(&mut window);
    assert!(!is_open(&window, Fit::Drawer), "nobody asked for it there");
    assert_eq!(window.app().focus(), Some(&BUTTON), "it was in the tabs");
    window.resize(beside);
    rest(&mut window);
    assert!(is_open(&window, Fit::Beside));
}

/// Where the head scrolls away with the content they would have to scroll too, and there would be two bars again. So they lie over it
/// there, however wide the window is, whether they were open beside it before or not.
#[test]
fn where_the_head_scrolls_they_lie_over_the_content_however_wide_it_is() {
    let name = Id::View(InView::Top);
    let mut counts = [0; 2];
    for text in TextSize::ALL {
        let mut window = crate::pdf::nine((2000.0, 900.0), *text);
        press(&mut window, Key::Char('i'));
        for high in (400_u16..=900).rev().step_by(20) {
            window.resize((2000.0, f32::from(high)));
            rest(&mut window);
            // As the frame that the resize asked for left it, before anything is touched.
            let is_beside = state(&window).details_fit() == Fit::Beside;
            window.point(support::shows(&window, &LISTED).center());
            let before = support::extent(&window, &name).top;
            let turn = |window: &mut Shown, points: f32| {
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                rest(window);
            };
            turn(&mut window, -20.0);
            let scrolls = support::extent(&window, &name).top < before;
            turn(&mut window, 20.0);
            assert!(!(scrolls && is_beside), "{text:?} at {high}");
            assert_eq!(state(&window).shows_details(), is_beside, "{high}");
            counts[usize::from(is_beside)] += 1;
        }
    }
    assert!(counts.iter().all(|it| *it > 10), "{counts:?}");
}

/// Whoever opens them by their key goes on reading at the same line, with the keyboard where it was, in every window.
#[test]
fn their_key_leaves_a_reader_where_they_were() {
    for (size, _) in WINDOWS {
        let (mut window, line) = reading(size);
        let case = format!("{size:?}");
        let before = window.app().focus().cloned();
        press(&mut window, Key::Char('i'));
        assert!(state(&window).shows_details(), "{case}");
        let ends = match state(&window).details_fit() {
            Fit::Beside => Key::Char('i'),
            _ => Key::Escape,
        };
        press(&mut window, ends);
        assert!(!state(&window).shows_details(), "{case}");
        stays(&window, &line, &case);
        assert_eq!(window.app().focus().cloned(), before, "{case}");
    }
}

/// The second press of a double click on the button is for nothing that has come over it.
#[test]
fn a_double_click_opens_the_details_that_come_over_the_button() {
    for (size, fit) in WINDOWS.into_iter().filter(|it| it.1 != Fit::Beside) {
        let (mut window, _) = reading(size);
        tab_to(&mut window, &BUTTON);
        let at = support::whole(&window, &BUTTON).center();
        window.click(at);
        window.click(at);
        rest(&mut window);
        assert!(state(&window).shows_details(), "{size:?}, {fit:?}");
        if fit == Fit::Whole {
            // There is no ground on a phone: the second lands on the panel's words, which nothing can be done with.
            let panel = Id::Region(Region::Panel);
            assert!(support::extent(&window, &panel).contains(at));
        }
        // One of its own does what it is for.
        if fit == Fit::Drawer {
            support::let_click_pass(&mut window);
            window.click(Point::new(20.0, size.1 / 2.0));
            rest(&mut window);
            assert!(!state(&window).shows_details(), "{size:?}");
        }
    }
}

/// The ground beside a drawer closes it, as the press on it ends. A press that begins on the drawer, or ends there, doesn't.
#[test]
fn a_press_beside_the_drawer_closes_it_and_does_nothing_else() {
    let (size, _) = WINDOWS[2];
    // One as soon after they came as the second of a double click may be is for nothing, also where a key opened them.
    let (mut window, _) = reading(size);
    tab_to(&mut window, &BUTTON);
    press(&mut window, Key::Enter);
    let own = support::extent(&window, &DETAILS);
    window.click(Point::new(own.left / 2.0, own.center().y));
    rest(&mut window);
    assert!(state(&window).shows_details(), "as they had just come");
    for (down_on_it, up_on_it) in [(true, true), (true, false), (false, true), (false, false)] {
        let (mut window, _) = reading(size);
        tab_to(&mut window, &BUTTON);
        press(&mut window, Key::Enter);
        support::let_click_pass(&mut window);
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

/// The largest letters leave a low phone little room for the facts. Whoever has them open by the keyboard reads all of them, by Page
/// Down alone.
#[test]
fn all_that_is_said_of_a_file_is_read_by_the_keyboard() {
    let mut window = crate::sound::unasked((390.0, 420.0), *TextSize::ALL.last().unwrap());
    let panel = Id::Region(Region::Panel);
    press(&mut window, Key::Char('i'));
    let facts: Vec<Id> = (0..20).map(|at| Id::Region(Region::Fact(at))).collect();
    let is_there = |id: &&Id| !support::is_gone(&window, id);
    let facts: Vec<Id> = facts.iter().filter(is_there).cloned().collect();
    assert!(facts.len() > 4, "{facts:?}");
    let mut seen = Vec::new();
    tab_to(&mut window, &panel);
    for turn in 0..20 {
        for fact in &facts {
            if window.app().whole(fact).is_some() && !seen.contains(fact) {
                seen.push(fact.clone());
            }
        }
        assert!(turn > 0 || seen.len() < facts.len(), "all of it shows");
        press(&mut window, Key::PageDown);
    }
    assert_eq!(seen, facts);
}
