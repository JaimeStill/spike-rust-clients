//! Shows the components on fixture data, for `mise run look`.
//!
//! `LOOK_SCREEN` names the screen and `LOOK_THEME` the theme. `BENCH_COPIES` puts that many copies of
//! the answer before the one shown, which `BENCH_SPLIT=1` makes messages of their own, and
//! `BENCH_DISTINCT=1` tells from each other by a number in each block, so that no two are laid out alike.
//! `DEMO_HOLD` stops a live answer at that many characters, until something is dragged, or a key
//! or a button is let go.
//!
//! `BENCH` measures: `live` while an answer streams, `scroll` from the first message to the last, and
//! `changes` around each change of width, text size, and theme while an answer streams.

/// Makes a test on each backend of a function that takes one.
#[cfg(test)]
macro_rules! on_each_backend {
    ($($(#[$meta:meta])* $test:ident),* $(,)?) => {
        mod on_egui {
            $(#[test]
            $(#[$meta])*
            fn $test() {
                super::$test::<native_egui::testing::Contract<_>>();
            })*
        }
        mod on_own {
            $(#[test]
            $(#[$meta])*
            fn $test() {
                super::$test::<native_own::Window<_>>();
            })*
        }
    };
}

mod app;
mod bench;
mod contexts;
#[cfg(test)]
mod contract;
mod flow;
#[cfg(test)]
mod parity;

use app::{App, Options, Screen};
use bench::Measure;
use contexts::Stock;
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let outcome = options().and_then(|options| {
        let window = native_egui::Options {
            title: "Mikoshi",
            size: (1280.0, 720.0),
            is_still: options.still,
        };
        native_egui::open(window, |adapter| App::new(options, adapter))
            .map_err(|fault| fault.to_string())
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("native-demo: {fault}");
            ExitCode::FAILURE
        }
    }
}

fn options() -> Result<Options, String> {
    let screen = env::var("LOOK_SCREEN").ok();
    Ok(Options {
        still: screen.is_some(),
        screen: match screen.as_deref() {
            None | Some("main" | "answer") => Screen::Answer,
            Some("contexts") => Screen::Contexts(Stock::Some),
            Some("contexts-deep") => Screen::Contexts(Stock::Deep),
            Some("contexts-many") => {
                let count = number("DEMO_ROWS")?.unwrap_or(5000);
                Screen::Contexts(Stock::Many(count as u64))
            }
            Some("contexts-empty") => Screen::Contexts(Stock::Empty),
            Some("contexts-loading") => Screen::Contexts(Stock::Silent),
            Some("contexts-failed") => Screen::Contexts(Stock::Broken),
            Some("streaming") => Screen::Streaming,
            Some("live") => Screen::Live,
            Some("chat") => Screen::Chat,
            Some("empty") => Screen::Empty,
            Some("error") => Screen::Error,
            Some(name) => return Err(format!("no screen '{name}'")),
        },
        dark: match env::var("LOOK_THEME").as_deref() {
            Ok("light") | Err(_) => false,
            Ok("dark") => true,
            Ok(name) => return Err(format!("no theme '{name}'")),
        },
        copies: number("BENCH_COPIES")?.unwrap_or(0),
        split: env::var("BENCH_SPLIT").as_deref() == Ok("1"),
        distinct: env::var("BENCH_DISTINCT").as_deref() == Ok("1"),
        hold: number("DEMO_HOLD")?,
        measure: match env::var("BENCH").as_deref() {
            Ok("live") => Some(Measure::Live),
            Ok("scroll") => Some(Measure::Scroll),
            Ok("tree") => Some(Measure::Tree),
            Ok("changes") => Some(Measure::Changes),
            Ok(name) => return Err(format!("nothing to measure called '{name}'")),
            Err(_) => None,
        },
    })
}

fn number(name: &str) -> Result<Option<usize>, String> {
    let Ok(count) = env::var(name) else {
        return Ok(None);
    };
    let count = count.parse();
    count.map_or_else(
        |_| Err(format!("{name} is no number")),
        |count| Ok(Some(count)),
    )
}
