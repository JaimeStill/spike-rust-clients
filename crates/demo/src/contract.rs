//! The toolkit's rules, kept by the tree of contexts beside the conversation, filled from `mikoshi-state`.

use crate::app::{App, Options, Screen};
use crate::contexts::Stock;
use native_egui::testing::Contract;
use native_toolkit::contract::{Report, keep};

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

fn kept(stock: Stock) -> Report {
    let report = keep::<Contract<_>, _>(|dark| app(stock, dark));
    println!("{stock:?} {report:?}");
    report
}

#[test]
fn a_tree_keeps_the_contract() {
    assert!(kept(Stock::Some).sent > 0);
}

#[test]
fn a_long_tree_keeps_the_contract() {
    let report = kept(Stock::Many(200));
    assert!(report.undrawn > 150, "{report:?}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "takes minutes without optimizations")]
fn a_tree_of_five_thousand_keeps_the_contract() {
    let report = kept(Stock::Many(5000));
    assert!(report.undrawn > 4900, "{report:?}");
}

#[test]
fn a_tree_that_is_empty_loading_or_failed_keeps_the_contract() {
    for stock in [Stock::Empty, Stock::Silent, Stock::Broken] {
        kept(stock);
    }
}
