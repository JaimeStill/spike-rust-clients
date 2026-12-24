//! What the contract asks of a low window with the largest text, and that it refuses what breaks it.

use crate::reading::usual;
use native_components::{Kind, Theme, button};
use native_toolkit::contract::{Driver, Look, keep_low};
use native_toolkit::controls::aria::Role;
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(a_low_window_s_faults_are_refused_and_a_known_one_is_struck_once_it_is_mended,);

fn worn(look: Look) -> Theme {
    assert!(look.large);
    usual(look.dark).with_text(Theme::LARGEST)
}

/// What is wrong with a [`Room`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    None,
    /// The second button reaches past the window's bottom.
    Cut,
    /// It lies on the first.
    Over,
    /// It lies on the words.
    OnWords,
}

/// Two buttons, and words between them, in one region.
struct Room(Theme, Fault);

const AROUND: u8 = 0;
const FIRST: u8 = 1;
const WORDS: u8 = 2;
const SECOND: u8 = 3;

impl App for Room {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = Page::default();
        page.open(AROUND, Control::inert("Room", Role::Region), Vec::new());
        page.add(FIRST, Control::button("First", FIRST));
        page.add(WORDS, Control::inert("Some words", Role::Paragraph));
        page.add(SECOND, Control::button("Second", SECOND));
        page.close();
        page
    }

    fn run(&mut self, _command: u8, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let Self(theme, fault) = self;
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        ui.place(&AROUND, window);
        button(ui, theme, Kind::Plain, &FIRST, |_, _| {
            Point::new(12.0, 12.0)
        });
        ui.place(&WORDS, Rect::new(12.0, 200.0, 300.0, 240.0));
        let top = match fault {
            Fault::None => 300.0,
            Fault::Cut => window.bottom - 20.0,
            Fault::Over => 20.0,
            Fault::OnWords => 220.0,
        };
        button(ui, theme, Kind::Plain, &SECOND, |_, _| {
            Point::new(12.0, top)
        });
    }
}

fn a_low_window_s_faults_are_refused_and_a_known_one_is_struck_once_it_is_mended<
    D: Driver<Room>,
>() {
    let cut = "3 is cut";
    for (fault, known, said) in [
        (Fault::None, None, None),
        (Fault::Cut, None, Some(cut)),
        (Fault::Cut, Some(cut), None),
        (
            Fault::None,
            Some(cut),
            Some("known, and mended: [\"3 is cut\"]"),
        ),
        (Fault::Over, None, Some("3 is over 1")),
        (Fault::Over, Some(cut), Some("3 is over 1")),
        (Fault::OnWords, None, Some("3 is over 2")),
    ] {
        let kept = std::panic::catch_unwind(|| {
            keep_low::<D, _>(|look| Room(worn(look), fault), known.as_slice())
        });
        let told = match kept {
            Ok(looked) => {
                assert_eq!(looked, 4, "both, there and back");
                None
            }
            Err(panic) => panic.downcast_ref::<String>().cloned(),
        };
        match said {
            None => assert_eq!(told, None, "{fault:?}"),
            Some(said) => assert!(
                told.as_ref().is_some_and(|told| told.contains(said)),
                "{fault:?}: {told:?}"
            ),
        }
    }
}
