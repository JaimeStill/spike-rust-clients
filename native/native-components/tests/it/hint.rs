//! The name of a glyph's button, which shows once the pointer or the keyboard has rested there for half a second.

use crate::desk::{Desk, Id};
use crate::reading::usual;
use native_toolkit::Point;
use native_toolkit::contract::{Driver, Mark, Watched};

on_each_backend!(a_glyph_s_name_shows_once_a_person_has_rested_on_it_for_half_a_second);

/// How many frames a window here shows in a second.
const FRAMES: usize = 60;

fn is_shown(window: &impl Driver<Desk>) -> bool {
    let mut marks = window.app().marks().iter();
    marks.any(|mark| matches!(mark, Mark::Text(text) if text.text == "Settings"))
}

/// How many frames go by until the name shows, or none within two seconds.
fn frames(window: &mut impl Driver<Desk>) -> Option<usize> {
    (1..=2 * FRAMES).find(|_| {
        window.frame();
        is_shown(window)
    })
}

fn a_glyph_s_name_shows_once_a_person_has_rested_on_it_for_half_a_second<D: Driver<Desk>>() {
    let mut window = D::open((768.0, 700.0), Watched::new(Desk::new(usual(false), false)));
    window.frame();
    window.rest();
    assert!(!is_shown(&window), "with nobody there");
    let mut places = window.app().places();
    let gear = places.find(|(id, ..)| **id == Id::Gear);
    let at = gear.map(|(_, rect, _)| rect.center());
    let at = at.unwrap_or_else(|| panic!("no glyph"));
    drop(places);
    // Half a second, and the few frames in which a window takes in where the pointer is.
    let due = FRAMES / 2..=FRAMES / 2 + 4;
    window.point(at);
    let shown = frames(&mut window);
    assert!(shown.is_some_and(|it| due.contains(&it)), "{shown:?}");
    window.point(Point::new(1.0, 1.0));
    window.frame();
    assert!(!is_shown(&window), "the pointer has left");
    // By the keyboard, from when it came there.
    for _ in 0..10 {
        window.tab(false);
        window.frame();
        if window.app().focus() == Some(&Id::Gear) {
            break;
        }
    }
    assert_eq!(window.app().focus(), Some(&Id::Gear));
    let shown = frames(&mut window);
    assert!(shown.is_some_and(|it| due.contains(&(it + 1))), "{shown:?}");
    window.tab(false);
    window.frame();
    assert!(!is_shown(&window), "the focus has left");
}
