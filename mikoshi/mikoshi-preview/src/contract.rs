//! The toolkit's rules, kept by the client's own screen: its tree of contexts on each stock, the whole screen, and
//! what opens over it.

use crate::client::{self, Client, Open};
use crate::contexts::Stock;
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Setting, Settings, TextSize};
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

/// The client on this stock, at home, where the tree shows the root's children.
fn client(stock: Stock, look: Look) -> Client {
    let size = if look.large {
        TextSize::Largest
    } else {
        TextSize::Regular
    };
    let options = client::Options {
        stock,
        location: Location::HOME,
        dark: look.dark,
        settings: Settings::default().with(Setting::TextSize(size)),
        ..client::Options::default()
    };
    Client::new(options, client::shipped(), "none")
}

fn kept<D: Driver<Client>>(stock: Stock) -> Report {
    let report = keep::<D, _>(|look| client(stock, look));
    println!("{stock:?} {report:?}");
    report
}

fn a_tree_keeps_the_contract<D: Driver<Client>>() {
    assert!(kept::<D>(Stock::Some).sent > 0);
}

fn a_long_tree_keeps_the_contract<D: Driver<Client>>() {
    let report = kept::<D>(Stock::Many(200));
    assert!(report.undrawn > 150, "{report:?}");
}

/// The long tree at scale: a stress test (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{Client, Driver, Stock, kept};

    on_each_backend!(a_tree_of_five_thousand_keeps_the_contract);

    fn a_tree_of_five_thousand_keeps_the_contract<D: Driver<Client>>() {
        let report = kept::<D>(Stock::Many(5000));
        assert!(report.undrawn > 4900, "{report:?}");
    }
}

fn a_tree_that_is_empty_loading_or_failed_keeps_the_contract<D: Driver<Client>>() {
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
