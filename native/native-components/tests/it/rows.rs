//! Rows that come from a service, and go when they are pressed.

use crate::reading::usual;
use native_components::{Kind, button};
use native_contract::{Driver, Watched};
use native_frame::App;
use native_interface::{Control, node_id};
use native_surface::{Backend, Point};
use native_view::{Page, Ui};

on_each_backend!(
    a_name_that_comes_twice_is_told_of_once,
    each_of_many_fast_clicks_takes_a_row_away,
    a_double_click_that_starts_something_does_not_stop_it,
    the_press_after_the_third_in_a_row_is_guarded_as_any_is,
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
struct Starts {
    is_on: bool,
    is_stop: bool,
}

impl App for Starts {
    type Id = ();
    type Command = bool;

    fn page(&self) -> Page<'_, (), bool> {
        let mut page = Page::default();
        let name = if self.is_on { "Stop" } else { "Start" };
        let is_stop = self.is_on && self.is_stop;
        let button = Control::button(name, !self.is_on);
        page.add((), Control { is_stop, ..button });
        page
    }

    fn run(&mut self, is_on: bool, _backend: &mut dyn Backend) {
        self.is_on = is_on;
    }

    fn show(&mut self, ui: &mut Ui<'_, ()>) {
        let at = |_, _| Point::new(20.0, 20.0);
        button(ui, &usual(false), Kind::Plain, &(), at);
    }
}

fn a_double_click_that_starts_something_does_not_stop_it<D: Driver<Starts>>() {
    for is_stop in [true, false] {
        let app = Starts {
            is_on: false,
            is_stop,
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
        is_on: false,
        is_stop: true,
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
