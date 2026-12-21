//! Rows that come from a service, and go when they are pressed.

mod reading;
use reading::usual;

use native_components::{Kind, button};
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::{App, Backend, Control, Page, Point, Ui, node_id};

on_each_backend!(
    a_name_that_comes_twice_is_told_of_once,
    each_of_many_fast_clicks_takes_a_row_away,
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
                let children = heard.nodes.values().flat_map(|node| node.children());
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
