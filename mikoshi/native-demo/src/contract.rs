//! The toolkit's rules, kept by the tree of contexts beside the conversation, filled from `mikoshi-state`.

use crate::app::{App, Options, Screen};
use crate::client::{self, Client, Open};
use crate::contexts::Stock;
use mikoshi_state::settings::{Setting, Settings, TextSize};
use native_components::Theme;
use native_toolkit::contract::{Driver, Look, Report, keep, keep_at};

on_each_backend!(
    a_tree_keeps_the_contract,
    a_long_tree_keeps_the_contract,
    a_tree_that_is_empty_loading_or_failed_keeps_the_contract,
    the_whole_screen_keeps_the_contract,
    a_dialog_over_it_keeps_the_contract,
    on_a_phone_it_keeps_the_contract,
    the_drawer_keeps_the_contract,
    a_dialog_on_a_phone_keeps_the_contract,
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
        palette: "zen".to_owned(),
    };
    let mut app = App::new(options, crate::client::shipped(), "none");
    if look.large {
        app.look.text = Theme::LARGEST;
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

/// The long tree at scale: a stress test (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{App, Driver, Stock, kept};

    on_each_backend!(a_tree_of_five_thousand_keeps_the_contract);

    fn a_tree_of_five_thousand_keeps_the_contract<D: Driver<App>>() {
        let report = kept::<D>(Stock::Many(5000));
        assert!(report.undrawn > 4900, "{report:?}");
    }
}

fn a_tree_that_is_empty_loading_or_failed_keeps_the_contract<D: Driver<App>>() {
    for stock in [Stock::Empty, Stock::Silent, Stock::Broken] {
        kept::<D>(stock);
    }
}

const WIDE: f32 = 1280.0;
const PHONE: f32 = 390.0;

fn screen<D: Driver<Client>>(width: f32, open: Open) -> Report {
    let report = keep_at::<D, _>(width, |look| {
        let size = if look.large {
            TextSize::Largest
        } else {
            TextSize::Regular
        };
        Client::new(
            client::Options {
                open,
                dark: look.dark,
                settings: Settings::default().with(Setting::TextSize(size)),
                is_wide: width >= WIDE,
                ..client::Options::default()
            },
            client::shipped(),
            "none",
        )
    });
    println!("REPORT {open:?} at {width} {report:?}");
    report
}

fn the_whole_screen_keeps_the_contract<D: Driver<Client>>() {
    assert!(screen::<D>(WIDE, Open::Nothing).alike > 20);
    screen::<D>(WIDE, Open::Notices);
}

fn a_dialog_over_it_keeps_the_contract<D: Driver<Client>>() {
    assert!(screen::<D>(WIDE, Open::Dialog).alike > 1);
    assert!(screen::<D>(WIDE, Open::Query).alike > 2);
}

fn on_a_phone_it_keeps_the_contract<D: Driver<Client>>() {
    assert!(screen::<D>(PHONE, Open::Nothing).alike > 5);
}

fn the_drawer_keeps_the_contract<D: Driver<Client>>() {
    assert!(screen::<D>(PHONE, Open::Drawer).alike > 10);
}

fn a_dialog_on_a_phone_keeps_the_contract<D: Driver<Client>>() {
    screen::<D>(PHONE, Open::Dialog);
}
