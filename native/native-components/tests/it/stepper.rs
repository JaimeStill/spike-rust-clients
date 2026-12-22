//! A choice as one value between two arrows: the one at its left goes back and the one at its right on, all the way
//! round, and a letter that stands for an arrow does as that does.

use crate::desk::{Desk, Id};
use crate::reading::usual;
use native_toolkit::contract::{Driver, Mark, Watched};
use native_toolkit::controls::{Key, Modifiers};

on_each_backend!(the_arrows_beside_a_value_go_back_and_on_as_a_letter_that_stands_for_one_does);

/// The value that shows.
fn value(window: &impl Driver<Desk>) -> String {
    let mut marks = window.app().marks().iter();
    let found = marks.find_map(|mark| match mark {
        Mark::Text(it) if ["slow", "steady", "quick"].contains(&it.text.as_str()) => Some(&it.text),
        _ => None,
    });
    found.cloned().unwrap_or_else(|| panic!("no value"))
}

fn the_arrows_beside_a_value_go_back_and_on_as_a_letter_that_stands_for_one_does<
    D: Driver<Desk>,
>() {
    let mut window = D::open((768.0, 700.0), Watched::new(Desk::new(usual(false), false)));
    window.frame();
    let arrow = |window: &D, is_first: bool| {
        let places = window.app().places();
        let arrows = places.filter(|(id, _, key)| **id == Id::Pace && key.is_some());
        let mut across: Vec<_> = arrows.map(|(_, rect, _)| rect.center()).collect();
        across.sort_by(|one, other| one.x.total_cmp(&other.x));
        assert_eq!(across.len(), 2);
        across[usize::from(!is_first)]
    };
    assert_eq!(value(&window), "slow");
    for (is_first, expected) in [
        (false, "steady"),
        (false, "quick"),
        (false, "slow"),
        (true, "quick"),
        (true, "steady"),
    ] {
        let at = arrow(&window, is_first);
        window.click(at);
        window.frame();
        assert_eq!(value(&window), expected);
    }
    // A click left the keyboard there, and X stands for the right arrow.
    for (key, expected) in [(Key::Char('x'), "quick"), (Key::Left, "steady")] {
        window.press(key, Modifiers::NONE);
        window.frame();
        assert_eq!(value(&window), expected, "{key:?}");
    }
}
