//! Notes, in a window of its own: `cargo run -p native-components --example notes`, from `native/`. What there is to copy is
//! in `app.rs`; the tests keep the contract with that, in `tests/it/example.rs`.

mod app;

use app::{Note, Notes};
use native_catalog::Resolving;
use native_components::Theme;
use native_components::tokens::{Choice, Scheme, Sets};
use native_egui::Options;

fn main() {
    let sets = Sets::shipped().unwrap_or_else(|why| panic!("the shipped tokens: {why}"));
    let theme = Theme::new(
        &sets.resolve(&Choice::default(), Scheme::Light),
        Theme::TEXT,
        800.0,
    );
    let notes = (1..=30).map(|number| Note {
        title: format!("Note {number}"),
        text: "A line of a note, which goes on for a while.\n".repeat(number),
        is_read: false,
    });
    let notes = notes.collect();
    let options = Options {
        title: "Notes",
        size: (800.0, 500.0),
        is_still: false,
        fonts: Resolving::start("notes", Vec::new(), Vec::new()),
    };
    if let Err(why) = native_egui::open(options, |_, _| Notes::new(theme, notes)) {
        panic!("{why}");
    }
}
