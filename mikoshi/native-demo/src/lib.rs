//! Shows the components on fixture data, for `mise run look`.
//!
//! `LOOK_SCREEN` names the screen and `LOOK_THEME` the scheme, `DEMO_PALETTE` the palette set, `DEMO_TEXT` the
//! text size on the whole screen, and `DEMO_THEMES` the folder of a person's sets. `BENCH_COPIES` puts that many copies of
//! the answer before the one shown, which `BENCH_SPLIT=1` makes messages of their own, and
//! `BENCH_DISTINCT=1` tells from each other by a number in each block, so that no two are laid out alike.
//! `DEMO_HOLD` stops a live answer at that many characters, until something is dragged, or a key
//! or a button is let go.
//!
//! `BENCH` measures: `live` while an answer streams, `scroll` from the first message to the last, and
//! `changes` around each change of width, text size, and theme while an answer streams. On the whole screen,
//! which `LOOK_SCREEN=client` is, it measures `live` beside the tree, `scroll`, `tree`, `dialog`, and, in a
//! narrow window, `drawer`. `connect` measures an accessibility tool that comes while the app runs, on either. There `DEMO_ROWS` says how many contexts there are.
//!
//! The whole client screen, [`client::Client`], is the one `mikoshi-app` composes on its real service.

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
pub mod client;
mod contexts;
#[cfg(test)]
mod contract;
#[cfg(test)]
mod looks;
#[cfg(test)]
mod overlay;
#[cfg(test)]
mod parity;
mod session;

use app::{App, Options, Screen};
use bench::Measure;
use client::Open;
use contexts::Stock;
use mikoshi_state::settings::{SetName, Setting, TextSize};
use native_components::Themes;
use session::Talk;
use std::env;
use std::process::ExitCode;

/// Shows the screen the environment names, and says how that went.
pub fn main() -> ExitCode {
    let outcome = themes().and_then(|themes| match client(&themes) {
        Ok(Some((options, window))) => native_egui::open(window, move |adapter, _| {
            client::Client::new(options, themes, adapter)
        })
        .map(|_| ())
        .map_err(|fault| fault.to_string()),
        Ok(None) => show(themes),
        Err(fault) => Err(fault),
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("native-demo: {fault}");
            ExitCode::FAILURE
        }
    }
}

/// The whole screen, where that is asked for: `client`, and what is open over it, or how its conversation is.
fn client(
    themes: &Themes,
) -> Result<Option<(client::Options, native_egui::Options<'static>)>, String> {
    let Ok(screen) = env::var("LOOK_SCREEN") else {
        return Ok(None);
    };
    let Some(which) = screen.strip_prefix("client") else {
        return Ok(None);
    };
    let mut options = client::Options {
        dark: is_dark()?,
        measure: measure()?,
        ..client::Options::default()
    };
    if let Ok(palette) = env::var("DEMO_PALETTE") {
        let palette = Setting::Palette(SetName::new(palette));
        options.settings = options.settings.with(palette);
    }
    if let Ok(size) = env::var("DEMO_TEXT") {
        let size = TextSize::ALL
            .iter()
            .find(|it| it.label().eq_ignore_ascii_case(&size));
        let size = size.ok_or_else(|| format!("no text size '{size:?}'"))?;
        options.settings = options.settings.with(Setting::TextSize(*size));
    }
    if let Some(rows) = number("DEMO_ROWS")? {
        options.stock = Stock::Many(rows as u64);
    }
    if let Some(copies) = number("BENCH_COPIES")? {
        options.talk = Talk::Many(copies);
    }
    match which {
        "" => {}
        "-drawer" => (options.open, options.is_wide) = (Open::Drawer, false),
        "-dialog" => options.open = Open::Dialog,
        "-query" => options.open = Open::Query,
        "-notices" => options.open = Open::Notices,
        "-long" => options.talk = Talk::Long,
        "-empty" => (options.stock, options.talk) = (Stock::Empty, Talk::Empty),
        "-loading" => (options.stock, options.talk) = (Stock::Silent, Talk::Silent),
        "-failed" => (options.stock, options.talk) = (Stock::Broken, Talk::Broken),
        _ => return Err(format!("no screen '{screen}'")),
    }
    Ok(Some((options, window(true, themes))))
}

fn window(is_still: bool, themes: &Themes) -> native_egui::Options<'static> {
    native_egui::Options {
        title: "Mikoshi",
        size: (1280.0, 720.0),
        is_still,
        fonts: fonts(themes),
    }
}

/// The faces for every family stack the sets state, each resolved along its stack, and stated on the standard error.
fn fonts(themes: &Themes) -> native_catalog::Feed {
    let mut folders: Vec<_> = native_sdk::folders::system_data("mikoshi")
        .into_iter()
        .map(|it| it.join("fonts"))
        .collect();
    folders.extend(native_sdk::folders::Folders::of("mikoshi").map(|it| it.data.join("fonts")));
    let mut fonts = native_catalog::Fonts::read(&folders, native_catalog::desktop());
    let feed = fonts.feed(themes.stacks());
    for stack in &feed.stacks {
        eprintln!("native-demo: fonts: {stack}");
    }
    feed
}

fn show(themes: Themes) -> Result<(), String> {
    let options = options()?;
    let window = window(options.still, &themes);
    native_egui::open(window, |adapter, _| App::new(options, themes, adapter))
        .map(|_| ())
        .map_err(|fault| fault.to_string())
}

/// The sets shipped, the system's, and the person's.
fn themes() -> Result<Themes, String> {
    Themes::read(client::folders()).map_err(|notice| notice.to_string())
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
        dark: is_dark()?,
        palette: env::var("DEMO_PALETTE").unwrap_or_else(|_| "zen".to_owned()),
        copies: number("BENCH_COPIES")?.unwrap_or(0),
        split: env::var("BENCH_SPLIT").as_deref() == Ok("1"),
        distinct: env::var("BENCH_DISTINCT").as_deref() == Ok("1"),
        hold: number("DEMO_HOLD")?,
        measure: measure()?,
    })
}

fn measure() -> Result<Option<Measure>, String> {
    let measure = match env::var("BENCH").as_deref() {
        Ok("live") => Measure::Live,
        Ok("scroll") => Measure::Scroll,
        Ok("tree") => Measure::Tree,
        Ok("changes") => Measure::Changes,
        Ok("dialog") => Measure::Dialog,
        Ok("drawer") => Measure::Drawer,
        Ok("connect") => Measure::Connect,
        Ok(name) => return Err(format!("nothing to measure called '{name}'")),
        Err(_) => return Ok(None),
    };
    if !bench::CAN_MEASURE {
        return Err("this system has no clock that says what a program used".to_owned());
    }
    Ok(Some(measure))
}

fn is_dark() -> Result<bool, String> {
    match env::var("LOOK_THEME").as_deref() {
        Ok("light") | Err(_) => Ok(false),
        Ok("dark") => Ok(true),
        Ok(name) => Err(format!("no theme '{name}'")),
    }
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
