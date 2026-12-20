//! The tree of contexts on the path the real app takes: the rows of `context/parity.md`, by key and by click.

use crate::app::{App, Id, Options, Screen};
use crate::contexts::{Contexts, Stock};
use native_egui::testing::Contract;
use native_toolkit::Many as _;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::router::Key::{self, Down, End, Enter, Home, Left, Right, Space, Up};

struct Tree(Contract<App>);

impl Tree {
    /// Opens a window with the focus on the tree's one stop.
    fn open(stock: Stock) -> Self {
        let options = Options {
            screen: Screen::Contexts(stock),
            dark: false,
            still: true,
            copies: 0,
            split: false,
            distinct: false,
            hold: None,
            measure: None,
        };
        let app = Watched::new(App::new(options, "none"));
        let mut tree = Self(Contract::open((1000.0, 700.0), app));
        for _ in 0..5 {
            // Send, Smaller, Larger, Dark, and the tree.
            tree.0.tab(false);
            tree.0.frame();
        }
        tree
    }

    fn press(&mut self, keys: &[Key]) {
        for key in keys {
            self.0.key(*key, true);
            self.0.key(*key, false);
            self.0.frame();
            self.0.frame();
        }
    }

    /// What is in the tree, set in by its level, the chosen one with a star.
    fn rows(&self) -> Vec<String> {
        let side = self.0.app().app.side.as_ref();
        let Some(rows) = side.and_then(|side| Contexts::new(&side.state)) else {
            return Vec::new();
        };
        let row = |index| {
            let control = rows.control(index);
            let branch = control.branch.unwrap_or_default();
            let star = if branch.is_chosen { "*" } else { "" };
            format!("{}{}{star}", " ".repeat(branch.level - 1), control.name)
        };
        (0..rows.count()).map(row).collect()
    }

    fn on(&self) -> String {
        let app = &self.0.app().app;
        let rows = app
            .side
            .as_ref()
            .and_then(|side| Contexts::new(&side.state));
        let focus = self.0.focus();
        rows.zip(focus)
            .and_then(|(rows, id)| Some(rows.control(rows.index(id)?).name))
            .unwrap_or_default()
    }

    /// Clicks the middle of a row, or the mark that opens it.
    fn click(&mut self, name: &str, on_mark: bool) {
        let app = self.0.app();
        let side = app.app.side.as_ref();
        let rows = side.and_then(|side| Contexts::new(&side.state));
        let found = rows.and_then(|rows| {
            let mut all = 0..rows.count();
            let index = all.find(|index| rows.control(*index).name == name)?;
            let wanted = rows.id(index);
            let mut drawn = app
                .places()
                .filter(|(id, _, key)| **id == wanted && key.is_some() == on_mark);
            drawn.next().map(|(_, rect, _)| rect.center())
        });
        let Some(at) = found else {
            panic!("{name} isn't shown");
        };
        for is_down in [true, false] {
            self.0.button(at, is_down);
            self.0.frame();
        }
        self.0.frame();
    }
}

const ROOT: [&str; 7] = [
    "root, explicit*",
    " Agreements, explicit",
    " Invoices, explicit",
    " Waiting for a signature, query",
    " Slow to read, explicit",
    " Fails to read, explicit",
    " Nothing in it, explicit",
];

#[test]
fn t1_the_root_is_open_and_children_come_a_page_at_a_time() {
    let mut tree = Tree::open(Stock::Some);
    assert_eq!(tree.rows(), ROOT);
    tree.press(&[Down, Down, Right]);
    let rows = tree.rows();
    // 50 invoices, and what reads on.
    assert_eq!((rows.len(), rows[53].as_str()), (58, "  More"));
    tree.press(&[Right, End, Up, Up, Up, Up]);
    assert_eq!(tree.on(), "More");
    tree.press(&[Enter]);
    assert_eq!(tree.rows().len(), 108);
    assert_eq!(
        tree.on(),
        "Invoice 2050, explicit",
        "the first that was read"
    );
}

#[test]
fn t2_a_click_opens_closes_chooses_and_reads_on() {
    let mut tree = Tree::open(Stock::Some);
    tree.click("Agreements, explicit", true);
    assert_eq!(tree.rows()[2], "  Carriers, explicit");
    assert_eq!(tree.rows()[0], "root, explicit*", "opening doesn't choose");
    tree.click("Agreements, explicit", true);
    assert_eq!(tree.rows(), ROOT);
    tree.click("Agreements, explicit", false);
    assert_eq!(tree.rows()[1], " Agreements, explicit*");
    assert_eq!(tree.on(), "Agreements, explicit");
    tree.click("Fails to read, explicit", true);
    tree.click(
        "Try again: network error: the service can't be reached",
        false,
    );
    assert!(!tree.rows().iter().any(|row| row.contains("Try again")));
}

#[test]
fn t3_each_key_goes_where_it_should_and_tab_stops_once() {
    let mut tree = Tree::open(Stock::Some);
    assert_eq!(tree.on(), "root, explicit");
    for (key, on) in [
        (Down, "Agreements, explicit"),
        (Right, "Agreements, explicit"),
        (Right, "Carriers, explicit"),
        (Up, "Agreements, explicit"),
        (End, "Nothing in it, explicit"),
        (Home, "root, explicit"),
        (Down, "Agreements, explicit"),
        (Down, "Carriers, explicit"),
        (Left, "Agreements, explicit"),
        (Left, "Agreements, explicit"),
        (Left, "root, explicit"),
    ] {
        tree.press(&[key]);
        assert_eq!(tree.on(), on, "after {key:?}");
    }
    assert_eq!(tree.rows(), ROOT, "Left closed it");
    for key in [Enter, Space] {
        tree.press(&[Down, key]);
        let chosen = tree.rows().into_iter().find(|row| row.ends_with('*'));
        assert_eq!(chosen.unwrap_or_default().trim(), tree.on() + "*");
    }
    tree.0.tab(false);
    tree.0.frame();
    assert_eq!(
        tree.0.focus(),
        Some(&Id::Conversation),
        "Tab leaves the tree"
    );
    tree.0.tab(true);
    tree.0.frame();
    assert_eq!(tree.on(), "Invoices, explicit", "and comes back to its row");
}

#[test]
fn t4_it_opens_down_to_the_chosen_context_however_many_pages_that_takes() {
    let tree = Tree::open(Stock::Deep);
    let rows = tree.rows();
    assert!(
        rows.contains(&"  Invoice 2120, explicit*".to_owned()),
        "{rows:?}"
    );
    assert_eq!(rows[2], " Invoices, explicit");
}

#[test]
fn t5_a_query_says_so_and_does_not_open() {
    let mut tree = Tree::open(Stock::Some);
    tree.press(&[Down, Down, Down]);
    assert_eq!(tree.on(), "Waiting for a signature, query");
    tree.press(&[Right]);
    assert_eq!(tree.on(), "Waiting for a signature, query");
    assert_eq!(tree.rows(), ROOT);
}

#[test]
fn the_root_closes_and_opens_by_key() {
    let mut tree = Tree::open(Stock::Some);
    tree.press(&[Left]);
    assert_eq!(tree.rows(), ["root, explicit*"]);
    tree.press(&[Right]);
    assert_eq!(tree.rows(), ROOT);
}
