//! The bar of a player in a window of its own: `cargo run -p native-components --example player`, from `native/`, or
//! `mise run look -- player bar`. `LOOK_THEME` is the scheme and `PREVIEW_TEXT` the text's size in pixels.

mod app;

use app::Players;
use native_catalog::Resolving;
use native_components::Theme;
use native_components::tokens::{Choice, Scheme, Sets};
use native_egui::Options;
use std::env;

fn main() {
    let sets = Sets::shipped().unwrap_or_else(|why| panic!("the shipped tokens: {why}"));
    let scheme = match env::var("LOOK_THEME").as_deref() {
        Ok("dark") => Scheme::Dark,
        _ => Scheme::Light,
    };
    let text = env::var("PREVIEW_TEXT").ok().and_then(|it| it.parse().ok());
    let theme = Theme::new(
        &sets.resolve(&Choice::default(), scheme),
        text.unwrap_or(Theme::TEXT),
        800.0,
    );
    let options = Options {
        title: "Player",
        size: (800.0, 700.0),
        is_still: env::var_os("LOOK_SCREEN").is_some(),
        fonts: Resolving::start("player", Vec::new(), Vec::new()),
    };
    if let Err(why) = native_egui::open(options, |_, _| Players::new(theme)) {
        panic!("{why}");
    }
}
