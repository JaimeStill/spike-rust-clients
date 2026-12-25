//! The example that a screen's builder starts from, kept by the contract as any program is.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

#[path = "../../examples/notes/app.rs"]
mod app;

use crate::reading::usual;
use app::{Id, Note, Notes};
use native_components::Theme;
use native_contract::{Driver, Look, WIDTH, Watched, go_to, keep};
use native_interface::{Key, Modifiers};
use native_surface::Rect;

on_each_backend!(
    the_example_keeps_the_contract,
    the_example_s_lengths_follow_the_width_of_its_window,
    the_example_s_button_comes_into_view_is_pressed_and_is_scrolled_away_by_a_key,
);

fn notes(theme: Theme) -> Notes {
    let notes = (1..=30).map(|number| Note {
        title: format!("Note {number}"),
        text: "A line of a note, which goes on for a while.\n".repeat(number),
        is_read: false,
    });
    Notes::new(theme, notes.collect())
}

fn the_example_keeps_the_contract<D: Driver<Notes>>() {
    let (used, told) = keep::<D, Notes>(|look: Look| {
        let theme = usual(look.dark);
        notes(match look.large {
            true => theme.with_text(Theme::LARGEST),
            false => theme,
        })
    });
    assert!(used.sent > 0 && told.controls > 30, "{used:?}, {told:?}");
}

fn the_example_s_button_comes_into_view_is_pressed_and_is_scrolled_away_by_a_key<
    D: Driver<Notes>,
>() {
    let mut window = D::open((WIDTH, 300.0), Watched::new(notes(usual(false))));
    window.rest();
    go_to(&mut window, &Id::Note(29));
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().app.open, 29);
    let place = |window: &D| -> Rect { window.app().extent(&Id::Mark).unwrap() };
    assert!(place(&window).top > 300.0, "it is out of view at first");
    go_to(&mut window, &Id::Mark);
    window.rest();
    assert!(
        window.app().whole(&Id::Mark).is_some(),
        "{:?}",
        place(&window)
    );
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    assert!(window.app().app.notes[29].is_read);
    // The page and the list call what scrolls by one name.
    let before = place(&window).top;
    window.press(Key::PageUp, Modifiers::NONE);
    window.rest();
    assert!(place(&window).top > before + 100.0, "{:?}", place(&window));
}

fn the_example_s_lengths_follow_the_width_of_its_window<D: Driver<Notes>>() {
    let mut window = D::open((WIDTH, 300.0), Watched::new(notes(usual(false))));
    for width in [WIDTH, 390.0] {
        window.resize((width, 300.0));
        window.frame();
        window.rest();
        let theme = &window.app().app.theme;
        assert_eq!(theme.space, usual(false).with_width(width).space);
    }
}
