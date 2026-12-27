//! Rows that come from a service, and go when they are pressed.

use crate::reading::usual;
use native_components::{Kind, button};
use native_contract::{Driver, PAST, WITHIN, Watched};
use native_frame::App;
use native_interface::{Control, Kind as Means, node_id};
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    a_name_that_comes_twice_is_told_of_once,
    each_of_many_fast_clicks_takes_a_row_away,
    a_double_click_that_starts_something_does_not_stop_it,
    a_check_box_that_says_it_starts_something_ends_the_test,
    the_press_after_the_third_in_a_row_is_guarded_as_any_is,
    a_double_click_starts_once_though_that_is_over_by_then,
    the_press_after_one_that_did_nothing_starts_it,
);

/// A row for each letter, and a click takes away those that have its letter.
struct Rows(Vec<char>);

impl App for Rows {
    type Id = char;
    type Command = char;

    fn page(&self) -> Page<'_, char, char> {
        let mut page = Page::default();
        for &row in &self.0 {
            page.add(row, Control::button("Dismiss", row));
        }
        page
    }

    fn run(&mut self, row: char, _backend: &mut dyn Backend) {
        self.0.retain(|it| *it != row);
    }

    fn show(&mut self, ui: &mut Ui<'_, char>) {
        let mut top = 20.0;
        for row in &self.0 {
            let at = |_, _| Point::new(20.0, top);
            button(ui, &usual(false), Kind::Plain, row, at);
            top += 50.0;
        }
    }
}

fn open<D: Driver<Rows>>(rows: &str) -> D {
    let rows = Rows(rows.chars().collect());
    let mut window = D::open((300.0, 400.0), Watched::new(rows));
    window.frame();
    window
}

fn a_name_that_comes_twice_is_told_of_once<D: Driver<Rows>>() {
    let mut window: D = open("abac");
    for left in ["abac", "aba", "aa"] {
        // What has heard of a node in two places panics once something has gone.
        window.app_mut().app.0 = left.chars().collect();
        window.frame();
        window.rest();
        let count = |row: char| {
            window.told(|heard| {
                let children = heard.nodes.values().flat_map(|node| node.children.iter());
                children.filter(|id| **id == node_id(&row)).count()
            })
        };
        assert_eq!(count('a'), 1, "{left}");
        assert_eq!(count('b'), usize::from(left.contains('b')), "{left}");
    }
}

fn each_of_many_fast_clicks_takes_a_row_away<D: Driver<Rows>>() {
    let mut window: D = open("abcd");
    // Each click is for what is under it then, however soon it comes after the one before (Jaime, 2026-12-20).
    for left in ["bcd", "cd", "d", ""] {
        window.click(Point::new(30.0, 30.0));
        let rows: String = window.app().app.0.iter().collect();
        assert_eq!(rows, left);
    }
}

/// A button that starts something, and stops it while it goes on.
#[derive(Default)]
struct Starts {
    is_on: bool,
    /// What it says of itself, while it would start it and while it would stop it.
    starts: bool,
    is_stop: bool,
    is_refused: bool,
    /// What was asked of it.
    did: Vec<bool>,
}

impl App for Starts {
    type Id = ();
    type Command = bool;

    fn page(&self) -> Page<'_, (), bool> {
        let mut page = Page::default();
        let name = if self.is_on { "Stop" } else { "Start" };
        let is_stop = self.is_on && self.is_stop;
        let button = Control::button(name, !self.is_on);
        let refused = self.is_refused.then(|| "Not yet".to_owned());
        let button = Control {
            starts: self.starts && !self.is_on,
            is_stop,
            refused,
            ..button
        };
        page.add((), button);
        page
    }

    fn run(&mut self, is_on: bool, _backend: &mut dyn Backend) {
        self.is_on = is_on;
        self.did.push(is_on);
    }

    fn show(&mut self, ui: &mut Ui<'_, ()>) {
        let at = |_, _| Point::new(20.0, 20.0);
        button(ui, &usual(false), Kind::Plain, &(), at);
    }
}

/// A check box, or a slider, that says that it starts something.
struct Says(Control<()>);

impl App for Says {
    type Id = ();
    type Command = ();

    fn page(&self) -> Page<'_, (), ()> {
        let mut page = Page::default();
        page.add((), self.0.clone());
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, ()>) {
        ui.place(&(), Rect::new(20.0, 20.0, 60.0, 60.0));
    }
}

/// Its second click turns it back, so what says that a press starts something is a button.
fn a_check_box_that_says_it_starts_something_ends_the_test<D: Driver<Says>>() {
    let check = || Means::Check {
        checked: false,
        toggle: (),
    };
    for (kind, starts, ends) in [
        (check(), true, true),
        (check(), false, false),
        (Means::Button(()), true, false),
    ] {
        let kept = std::panic::catch_unwind(|| {
            let control = Control {
                starts,
                ..Control::new("Keep it", kind.clone())
            };
            D::open((300.0, 200.0), Watched::new(Says(control))).frame();
        });
        let told = kept
            .err()
            .and_then(|it| it.downcast_ref::<String>().cloned());
        assert_eq!(told.is_some(), ends, "{told:?}");
        assert!(told.is_none_or(|it| it.starts_with("starts: ")));
    }
}

fn a_double_click_that_starts_something_does_not_stop_it<D: Driver<Starts>>() {
    for is_stop in [true, false] {
        let app = Starts {
            is_stop,
            ..Starts::default()
        };
        let mut window = D::open((300.0, 200.0), Watched::new(app));
        window.frame();
        let mut clicks = |waits: bool| {
            if waits {
                // Longer than a double click has.
                for _ in 0..60 {
                    window.frame();
                }
            }
            window.click(Point::new(30.0, 30.0));
            window.app().app.is_on
        };
        assert!(clicks(false));
        // One that doesn't say what it is has each click, as every button has.
        assert_eq!(clicks(false), is_stop);
        if is_stop {
            assert!(!clicks(false), "whoever presses on means it");
            // Started again, its second press is guarded anew.
            assert!(clicks(true));
            assert!(clicks(false));
            assert!(!clicks(true), "a click after that stops it");
        }
    }
}

/// What ended by itself twice, as what fails at once does, was started for the third time by the third press in a row.
fn the_press_after_the_third_in_a_row_is_guarded_as_any_is<D: Driver<Starts>>() {
    let app = Starts {
        is_stop: true,
        ..Starts::default()
    };
    let mut window = D::open((300.0, 200.0), Watched::new(app));
    window.frame();
    for _ in 0..3 {
        window.app_mut().app.is_on = false;
        window.frame();
        window.click(Point::new(30.0, 30.0));
        assert!(window.app().app.is_on);
    }
    window.click(Point::new(30.0, 30.0));
    assert!(window.app().app.is_on, "a fourth is the second of a double");
    window.click(Point::new(30.0, 30.0));
    assert!(!window.app().app.is_on);
}

/// A click, by the pointer or a finger, and the frame that shows what came of it.
fn click<D: Driver<Starts>>(window: &mut D, is_finger: bool) {
    let at = Point::new(30.0, 30.0);
    for is_down in [true, false] {
        if is_finger {
            window.finger(at, is_down);
        } else {
            window.button(at, false, is_down);
        }
    }
    window.frame();
}

/// What a press started has ended by itself before the second one, so that the button stands there as it did, or as it does while
/// that goes on. The same goes for one that stopped it. Only the second is for nothing, only within the time of a double click,
/// and only where the button says that it starts something.
fn a_double_click_starts_once_though_that_is_over_by_then<D: Driver<Starts>>() {
    for is_finger in [false, true] {
        for is_on in [false, true] {
            for starts in [true, false] {
                // A frame takes a sixtieth of a second.
                for (frames, is_double) in [(1, true), (8, true), (WITHIN, true), (PAST, false)] {
                    let app = Starts {
                        is_on,
                        starts,
                        is_stop: true,
                        ..Starts::default()
                    };
                    let mut window = D::open((300.0, 200.0), Watched::new(app));
                    window.point(Point::new(30.0, 30.0));
                    window.frame();
                    click(&mut window, is_finger);
                    assert_eq!(window.app().app.did, [!is_on]);
                    window.app_mut().app.is_on = false;
                    for _ in 1..frames {
                        window.frame();
                    }
                    let case = format!(
                        "finger: {is_finger}, on: {is_on}, starts: {starts}, {frames} frames"
                    );
                    click(&mut window, is_finger);
                    let is_lost = is_double && starts;
                    let mut due = vec![!is_on];
                    due.extend((!is_lost).then_some(true));
                    assert_eq!(window.app().app.did, due, "{case}");
                    if is_lost {
                        click(&mut window, is_finger);
                        due.push(true);
                        assert_eq!(window.app().app.did, due, "{case}: the third");
                    }
                }
            }
        }
    }
}

/// A press on it while it was refused, or one that went up elsewhere, started nothing, and the next is a first one, however soon.
fn the_press_after_one_that_did_nothing_starts_it<D: Driver<Starts>>() {
    for is_refused in [true, false] {
        let app = Starts {
            starts: true,
            is_refused,
            ..Starts::default()
        };
        let mut window = D::open((300.0, 200.0), Watched::new(app));
        let at = Point::new(30.0, 30.0);
        window.point(at);
        window.frame();
        if is_refused {
            click(&mut window, false);
        } else {
            let away = Point::new(200.0, 150.0);
            window.button(at, false, true);
            window.point(away);
            window.button(away, false, false);
            window.point(at);
            window.frame();
        }
        assert!(window.app().app.did.is_empty());
        window.app_mut().app.is_refused = false;
        window.frame();
        click(&mut window, false);
        assert_eq!(window.app().app.did, [true], "refused: {is_refused}");
    }
}
