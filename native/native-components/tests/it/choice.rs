//! A choice of one of a few options, and where it shows that it has the keyboard.

use crate::reading::usual;
use native_components::Kind::Plain;
use native_components::{button, check, choice};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::{Control, Key, Kind, Modifiers, node_id};
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    a_choice_with_nothing_chosen_shows_the_keyboard_at_its_first_option,
    each_key_of_a_choice_does_what_it_does_in_a_group_of_radio_buttons,
    a_choice_and_a_check_that_are_off_look_off
);

/// Three options, and which is chosen.
#[derive(Default)]
struct Choosing {
    chosen: Option<usize>,
    /// Why it can't be used.
    refused: Option<&'static str>,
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
        let mut which = Control::new("Which", kind);
        which.refused = self.refused.map(str::to_owned);
        page.add(0, which);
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
    // Space chooses that option, and an arrow goes on from it.
    window.press(Key::Space, Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().app.chosen, Some(0));
    assert_eq!(rings(&window), first);
    window.press(Key::Down, Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().app.chosen, Some(1));
    assert_eq!(rings(&window).len(), 1);
    assert!(rings(&window)[0].left > first[0].left);
}

/// The keys are those of ARIA's radio group and of HTML's: an arrow goes from the one that has the keyboard, which is the first
/// where none is chosen, and chooses the next one or the one before, round the ends. Space chooses the one that has the
/// keyboard, and Enter chooses nothing. While it can't be used none
/// does anything, and a tool is told why.
fn each_key_of_a_choice_does_what_it_does_in_a_group_of_radio_buttons<D: Driver<Choosing>>() {
    const WHY: &str = "It is being sent";
    let on = [
        (None, Key::Space, Some(0)),
        (None, Key::Enter, None),
        (None, Key::Down, Some(1)),
        (None, Key::Right, Some(1)),
        (None, Key::Up, Some(2)),
        (None, Key::Left, Some(2)),
        (Some(1), Key::Space, Some(1)),
        (Some(1), Key::Enter, Some(1)),
        (Some(1), Key::Down, Some(2)),
        (Some(1), Key::Right, Some(2)),
        (Some(1), Key::Up, Some(0)),
        (Some(1), Key::Left, Some(0)),
        (Some(2), Key::Down, Some(0)),
        (Some(0), Key::Up, Some(2)),
    ];
    let off = on.map(|(chosen, key, _)| (chosen, key, chosen));
    for (refused, cases) in [(None, on), (Some(WHY), off)] {
        for (chosen, key, expected) in cases {
            let mut window = D::open((400.0, 200.0), Watched::new(Choosing { chosen, refused }));
            for _ in 0..3 {
                window.tab(false);
                window.frame();
                if window.app().focus() == Some(&0) {
                    break;
                }
            }
            assert_eq!(window.app().focus(), Some(&0));
            window.press(key, Modifiers::NONE);
            window.rest();
            let now = window.app().app.chosen;
            assert_eq!(now, expected, "{key:?} with {chosen:?}, off: {refused:?}");
            window.told(|heard| {
                let node = &heard.nodes[&node_id(&0u8)];
                let said = node.description.as_deref();
                assert_eq!(said.is_some_and(|it| it.contains(WHY)), refused.is_some());
            });
        }
    }
}

/// A choice and a check, each with something chosen, which are off where it `is_off`.
struct Off {
    is_off: bool,
}

impl App for Off {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let options = ["one", "two"].map(|name| (name.to_owned(), ()));
        let choice = Kind::Choice {
            keys: Vec::new(),
            chosen: Some(0),
            options: options.into(),
        };
        let check = Kind::Check {
            checked: true,
            toggle: (),
        };
        let mut page = Page::default();
        for (id, name, kind) in [(0, "Which", choice), (1, "Always", check)] {
            let mut control = Control::new(name, kind);
            control.refused = self.is_off.then(|| "It is being sent".to_owned());
            page.add(id, control);
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        choice(ui, &theme, &0, Rect::new(20.0, 20.0, 380.0, 100.0));
        let place = Rect::new(20.0, 120.0, 380.0, 150.0);
        check(ui, &theme, &1, (place, "Always"));
    }
}

/// What can't be changed has nothing of the look of what can: no accent, no ground under the pointer, and faint words.
fn a_choice_and_a_check_that_are_off_look_off<D: Driver<Off>>() {
    let theme = usual(false);
    let accents = [theme.primary.solid, theme.bg.hover];
    for is_off in [false, true] {
        let mut window = D::open((400.0, 200.0), Watched::new(Off { is_off }));
        for place in [Point::new(30.0, 52.0), Point::new(30.0, 134.0)] {
            window.point(place);
            window.frame();
            let marks = window.app().marks().iter();
            let mut accented = Vec::new();
            let mut inks = Vec::new();
            for mark in marks {
                let color = match mark {
                    Mark::Fill(_, color) | Mark::Edge(_, _, color, _) => Some(*color),
                    Mark::Text(text) => {
                        inks.push((text.text.clone(), text.color));
                        text.color
                    }
                    _ => continue,
                };
                accented.extend(color.filter(|it| accents.contains(it)));
            }
            assert_eq!(accented.is_empty(), is_off, "{accented:?}");
            for name in ["one", "two", "Always"] {
                let ink = inks.iter().find(|(text, _)| text == name);
                let ink = ink.unwrap_or_else(|| panic!("{name} isn't painted"));
                assert_eq!(ink.1 == Some(theme.faint), is_off, "{name}");
            }
        }
    }
}
