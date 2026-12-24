//! A choice of one of a few options, and where it shows that it has the keyboard.

use crate::reading::usual;
use native_components::Kind::Plain;
use native_components::{button, choice};
use native_toolkit::contract::{Driver, Mark, Watched};
use native_toolkit::controls::{Key, Kind, Modifiers};
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(a_choice_with_nothing_chosen_shows_the_keyboard_at_its_first_option);

/// Three options, and which is chosen.
#[derive(Default)]
struct Choosing {
    chosen: Option<usize>,
}

impl App for Choosing {
    type Id = u8;
    type Command = usize;

    fn page(&self) -> Page<'_, u8, usize> {
        let options = ["one", "two", "three"].iter().enumerate();
        let kind = Kind::Choice {
            keys: Vec::new(),
            chosen: self.chosen,
            options: options.map(|(at, name)| ((*name).to_owned(), at)).collect(),
        };
        let mut page = Page::default();
        page.add(1, Control::button("Before", 0));
        page.add(0, Control::new("Which", kind));
        page
    }

    fn run(&mut self, chosen: usize, _backend: &mut dyn Backend) {
        self.chosen = Some(chosen);
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        let at = |_, _| Point::new(20.0, 140.0);
        button(ui, &theme, Plain, &1, at);
        choice(ui, &theme, &0, Rect::new(20.0, 20.0, 380.0, 100.0));
    }
}

/// The place of each ring, which is a thick edge.
fn rings(window: &impl Driver<Choosing>) -> Vec<Rect> {
    let marks = window.app().marks().iter();
    let rings = marks.filter_map(|mark| match mark {
        Mark::Edge(at, width, ..) if *width > 1.5 => Some(*at),
        _ => None,
    });
    rings.collect()
}

fn a_choice_with_nothing_chosen_shows_the_keyboard_at_its_first_option<D: Driver<Choosing>>() {
    let mut window = D::open((400.0, 200.0), Watched::new(Choosing::default()));
    window.rest();
    assert_eq!(rings(&window), [], "the keyboard is elsewhere");
    // The keyboard comes by Tab, wherever it was at first, and shows from then on.
    for _ in 0..3 {
        window.tab(false);
        window.frame();
        window.rest();
        if window.app().focus() == Some(&0) {
            break;
        }
    }
    assert_eq!(window.app().focus(), Some(&0));
    let first = rings(&window);
    assert_eq!(first.len(), 1);
    // The first press chooses that option, and the next goes on from it.
    window.press(Key::Down, Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().app.chosen, Some(0));
    assert_eq!(rings(&window), first);
    window.press(Key::Down, Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().app.chosen, Some(1));
    assert_eq!(rings(&window).len(), 1);
    assert!(rings(&window)[0].left > first[0].left);
}
