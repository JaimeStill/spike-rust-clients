//! The toolkit's rules, kept by the tree of contexts beside the conversation, filled from `mikoshi-state`.

use crate::app::{App, Options, Screen};
use crate::contexts::Stock;
use native_components::Theme;
use native_toolkit::contract::{Driver, Look, Report, keep};

on_each_backend!(
    a_tree_keeps_the_contract,
    a_long_tree_keeps_the_contract,
    #[cfg_attr(debug_assertions, ignore = "takes minutes without optimizations")]
    a_tree_of_five_thousand_keeps_the_contract,
    a_tree_that_is_empty_loading_or_failed_keeps_the_contract,
);

fn app(stock: Stock, look: Look) -> App {
    let options = Options {
        screen: Screen::Contexts(stock),
        dark: look.dark,
        still: true,
        copies: 0,
        split: false,
        distinct: false,
        hold: None,
        measure: None,
    };
    let mut app = App::new(options, "none");
    if look.large {
        app.theme.text = Theme::LARGEST;
    }
    app
}

fn kept<D: Driver<App>>(stock: Stock) -> Report {
    let report = keep::<D, _>(|look| app(stock, look));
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
