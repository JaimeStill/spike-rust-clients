//! The tree of contexts on the client's own screen, as a person meets it: the rows of `context/parity.md`, by key
//! and by click.

use crate::client::{Client, Id, Options};
use crate::contexts::{DEEP, Stock, name_of};
use mikoshi_screens::screen::rows;
use mikoshi_state::focus::{InPane, InView};
use mikoshi_state::location::Location;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::controls::Key::{self, Down, End, Enter, Home, Left, Right, Space, Up};
use native_toolkit::controls::Modifiers;
use native_toolkit::{App as _, Many as _};

on_each_backend!(
    t1_the_root_is_open_and_children_come_a_page_at_a_time,
    t2_a_click_opens_closes_chooses_and_reads_on,
    t3_each_key_goes_where_it_should_and_tab_stops_once,
    t4_it_opens_down_to_the_chosen_context_however_many_pages_that_takes,
    t5_a_query_says_so_and_does_not_open,
    the_root_closes_and_opens_by_key,
);

struct Tree<D>(D);

/// Whether the focus is on a row of the tree.
fn is_row(id: Option<&Id>) -> bool {
    matches!(id, Some(Id::Pane(InPane::Row(_))))
}

impl<D: Driver<Client>> Tree<D> {
    /// Opens a wide window on the stock's home, or on the context three pages down, with the focus on the tree's one
    /// stop, which Tab comes to.
    fn open(stock: Stock) -> Self {
        let location = match stock {
            Stock::Deep => name_of(DEEP).map_or(Location::HOME, Location::Context),
            _ => Location::HOME,
        };
        let options = Options {
            stock,
            location,
            ..Options::default()
        };
        let client = Client::new(options, crate::client::shipped(), "none");
        let mut tree = Self(D::open((1000.0, 700.0), Watched::new(client)));
        tree.0.rest();
        let most = tree.0.app().page().stops();
        for _ in 0..=most {
            if is_row(tree.0.app().focus()) {
                return tree;
            }
            tree.0.tab(false);
            tree.0.frame();
        }
        panic!("Tab never comes to the tree");
    }

    fn press(&mut self, keys: &[Key]) {
        for key in keys {
            self.0.press(*key, Modifiers::NONE);
        }
    }

    /// What is in the tree, set in by its level, the chosen one with a star.
    fn rows(&self) -> Vec<String> {
        let Some(rows) = rows(self.0.app().app.state()) else {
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
        let rows = rows(self.0.app().app.state());
        let focus = self.0.app().focus();
        rows.zip(focus)
            .and_then(|(rows, id)| Some(rows.control(rows.index(id)?).name))
            .unwrap_or_default()
    }

    /// Clicks the middle of a row, or the mark that opens it.
    fn click(&mut self, name: &str, on_mark: bool) {
        let app = self.0.app();
        let found = rows(app.app.state()).and_then(|rows| {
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
        self.0.click(at);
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

fn t1_the_root_is_open_and_children_come_a_page_at_a_time<D: Driver<Client>>() {
    let mut tree = Tree::<D>::open(Stock::Some);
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

fn t2_a_click_opens_closes_chooses_and_reads_on<D: Driver<Client>>() {
    let mut tree = Tree::<D>::open(Stock::Some);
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

fn t3_each_key_goes_where_it_should_and_tab_stops_once<D: Driver<Client>>() {
    let mut tree = Tree::<D>::open(Stock::Some);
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
        tree.0.app().focus(),
        Some(&Id::View(InView::Context)),
        "Tab leaves the tree for the view"
    );
    tree.0.tab(true);
    tree.0.frame();
    assert_eq!(tree.on(), "Invoices, explicit", "and comes back to its row");
}

fn t4_it_opens_down_to_the_chosen_context_however_many_pages_that_takes<D: Driver<Client>>() {
    let tree = Tree::<D>::open(Stock::Deep);
    let rows = tree.rows();
    assert!(
        rows.contains(&"  Invoice 2120, explicit*".to_owned()),
        "{rows:?}"
    );
    assert_eq!(rows[2], " Invoices, explicit");
}

fn t5_a_query_says_so_and_does_not_open<D: Driver<Client>>() {
    let mut tree = Tree::<D>::open(Stock::Some);
    tree.press(&[Down, Down, Down]);
    assert_eq!(tree.on(), "Waiting for a signature, query");
    tree.press(&[Right]);
    assert_eq!(tree.on(), "Waiting for a signature, query");
    assert_eq!(tree.rows(), ROOT);
}

fn the_root_closes_and_opens_by_key<D: Driver<Client>>() {
    let mut tree = Tree::<D>::open(Stock::Some);
    tree.press(&[Left]);
    assert_eq!(tree.rows(), ["root, explicit*"]);
    tree.press(&[Right]);
    assert_eq!(tree.rows(), ROOT);
}
