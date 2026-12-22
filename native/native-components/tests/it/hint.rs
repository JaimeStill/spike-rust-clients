//! The name of a glyph's button, which shows once the pointer or the keyboard has rested there for half a second.

use crate::desk::{Desk, Id};
use crate::reading::usual;
use native_components::{glyph, glyph_button};
use native_toolkit::contract::{Driver, Mark, Watched};
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(
    a_glyph_s_name_shows_once_a_person_has_rested_on_it_for_half_a_second,
    a_glyph_that_goes_and_comes_back_shows_its_name_after_half_a_second_again,
);

/// How many frames a window here shows in a second.
const FRAMES: usize = 60;

fn is_shown<A: App>(window: &impl Driver<A>) -> bool {
    let mut marks = window.app().marks().iter();
    marks.any(|mark| matches!(mark, Mark::Text(text) if text.text == "Settings"))
}

/// How many frames go by until the name shows, or none within two seconds.
fn frames<A: App>(window: &mut impl Driver<A>) -> Option<usize> {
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
    // The program shows the rest of its page after the glyph, and the name lies over all of it.
    let last = window.app().marks().last().and_then(|mark| match mark {
        Mark::Text(it) => Some(it.text.as_str()),
        _ => None,
    });
    assert_eq!(last, Some("Settings"));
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

/// A page with one glyph, or without it.
struct Gear(bool);

const GEAR: Rect = Rect::new(20.0, 20.0, 80.0, 50.0);

impl App for Gear {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        if self.0 {
            page.add(0, Control::button("Settings", ()));
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        if self.0 {
            let face = (glyph::octicons::GEAR, Some("S"));
            glyph_button(ui, &usual(false), &0, face, GEAR);
        }
    }
}

fn a_glyph_that_goes_and_comes_back_shows_its_name_after_half_a_second_again<D: Driver<Gear>>() {
    let mut window = D::open((300.0, 200.0), Watched::new(Gear(true)));
    window.frame();
    window.point(GEAR.center());
    assert!(frames(&mut window).is_some());
    window.app_mut().app.0 = false;
    for _ in 0..3 {
        window.frame();
    }
    assert!(!is_shown(&window), "with no glyph there");
    window.app_mut().app.0 = true;
    let shown = frames(&mut window);
    assert!(shown.is_some_and(|it| it >= FRAMES / 2), "{shown:?}");
}
