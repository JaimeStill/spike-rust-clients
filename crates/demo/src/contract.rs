//! The toolkit's rules, kept by the tree of contexts beside the conversation, filled from `mikoshi-state`.

use crate::app::{App, Options, Screen};
use crate::contexts::Stock;
use native_toolkit::accesskit::{Node, Role};
use native_toolkit::contract::Watched;
use native_toolkit::contract::{Driver, Report, keep};
use native_toolkit::router::{Key, Modifiers};
use native_toolkit::{Point, Wheel};

on_each_backend!(
    a_tree_keeps_the_contract,
    a_long_tree_keeps_the_contract,
    #[cfg_attr(debug_assertions, ignore = "takes minutes without optimizations")]
    a_tree_of_five_thousand_keeps_the_contract,
    a_tree_that_is_empty_loading_or_failed_keeps_the_contract,
);

fn app(stock: Stock, dark: bool) -> App {
    let options = Options {
        screen: Screen::Contexts(stock),
        dark,
        still: true,
        copies: 0,
        split: false,
        distinct: false,
        hold: None,
        measure: None,
    };
    App::new(options, "none")
}

fn kept<D: Driver<App>>(stock: Stock) -> Report {
    let report = keep::<D, _>(|dark| app(stock, dark));
    println!("{stock:?} {report:?}");
    report
}

fn a_tree_keeps_the_contract<D: Driver<App>>() {
    assert!(kept::<D>(Stock::Some).sent > 0);
}

fn a_long_tree_keeps_the_contract<D: Driver<App>>() {
    let report = kept::<D>(Stock::Many(200));
    assert!(report.undrawn > 150, "{report:?}");
}

fn a_tree_of_five_thousand_keeps_the_contract<D: Driver<App>>() {
    let report = kept::<D>(Stock::Many(5000));
    assert!(report.undrawn > 4900, "{report:?}");
}

fn a_tree_that_is_empty_loading_or_failed_keeps_the_contract<D: Driver<App>>() {
    for stock in [Stock::Empty, Stock::Silent, Stock::Broken] {
        kept::<D>(stock);
    }
}

/// How many rows a tool knows, and can reach.
fn rows(window: &impl Driver<App>) -> usize {
    window.told(|heard| {
        let children = heard.nodes.values().flat_map(Node::children);
        let children = children.filter_map(|id| heard.nodes.get(id));
        children
            .filter(|node| node.role() == Role::TreeItem)
            .count()
    })
}

// On our own window alone, since egui's shows as many frames as it's asked for while it opens.

#[test]
fn a_tool_is_told_of_rows_out_of_view_a_few_at_a_time() {
    let app = Watched::new(app(Stock::Many(500), false));
    let mut window = native_own::Window::open((800.0, 600.0), app);
    let rests = (0..2000).position(|_| {
        window.frame();
        !window.is_awake()
    });
    assert!(rests.is_some(), "it doesn't come to rest");
    window.listen_anew();
    let (mut before, mut frames) = (0, 0);
    while frames == 0 || window.is_awake() {
        window.frame();
        let now = rows(&window);
        assert!(now - before < 80, "{before}, and then {now}");
        (before, frames) = (now, frames + 1);
    }
    assert!(before >= 500, "{before} after {frames} frames");
}

#[test]
fn a_tool_that_comes_is_told_of_the_focus_wherever_it_is() {
    let app = Watched::new(app(Stock::Many(500), false));
    let mut window = native_own::Window::open((800.0, 600.0), app);
    let is_row = |window: &native_own::Window<App>| {
        window.told(|heard| {
            let focus = heard.focus.and_then(|focus| heard.nodes.get(&focus));
            focus.map(Node::role) == Some(Role::TreeItem)
        })
    };
    while !is_row(&window) {
        window.tab(false);
        window.frame();
    }
    // To the last row, and then only the view goes back to the top.
    window.press(Key::End, Modifiers::NONE);
    window.point(Point::new(60.0, 300.0));
    for _ in 0..3 {
        window.wheel(Wheel {
            points: 100_000.0,
            ..Wheel::default()
        });
        window.frame();
    }
    window.listen_anew();
    window.frame();
    assert!(rows(&window) < 200, "{} at once", rows(&window));
    assert!(is_row(&window), "the focus is on a row it wasn't told of");
}
