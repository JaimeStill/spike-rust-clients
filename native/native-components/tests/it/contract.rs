//! The toolkit's rules, kept by a program with every kind of control, the button, and the transcript.

use crate::desk::Desk;
use crate::reading::{ANSWER, Window, transcript, usual};
use native_components::{Kind, Theme, button};
use native_markdown::Speaker;
use native_toolkit::contract::{
    Driver, Form, Look, Mark, WIDTH, Watched, keep, keep_backend, keep_pace,
};
use native_toolkit::{App, Backend, Control, Page, Point, Ui};

fn worn(look: Look) -> Theme {
    let theme = usual(look.dark);
    if look.large {
        theme.with_text(Theme::LARGEST)
    } else {
        theme
    }
}

/// Three buttons, the last of which can't be used.
struct Buttons(Theme);

impl Buttons {
    fn control(id: u8) -> Control<u8> {
        let mut control = Control::button(["Cancel", "Save", "Delete"][usize::from(id)], id);
        control.refused = (id == 2).then(|| "There is nothing to delete".to_owned());
        control
    }
}

impl App for Buttons {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = Page::default();
        for id in 0..3 {
            page.add(id, Self::control(id));
        }
        page
    }

    fn run(&mut self, command: u8, _backend: &mut dyn Backend) {
        assert_ne!(command, 2, "it can't be used");
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, self.0.bg.base);
        let mut top = 12.0;
        for id in 0..3 {
            let kind = if id == 1 { Kind::Primary } else { Kind::Plain };
            let at = |_, _| Point::new(12.0, top);
            let shown = button(ui, &self.0, kind, &id, at);
            top = shown.bottom + 10.0;
        }
    }
}

on_each_backend!(
    the_backend_keeps_the_contract,
    every_kind_of_control_keeps_the_contract,
    what_a_dialog_covers_keeps_the_contract,
    the_button_keeps_the_contract,
    a_button_says_what_was_declared_and_whether_it_can_be_used,
    the_transcript_keeps_the_contract,
);

fn the_backend_keeps_the_contract<D: Driver<Form>>() {
    keep_backend::<D>();
}

/// egui asks while it runs which system it's on, so that its keys for a Mac can be tested on any.
#[test]
fn egui_keeps_the_contract_with_the_keys_of_each_system() {
    keep_backend::<native_egui::testing::Contract<Form, true>>();
    keep_backend::<native_egui::testing::Contract<Form, false>>();
}

fn every_kind_of_control_keeps_the_contract<D: Driver<Desk>>() {
    let (used, told) = keep::<D, _>(|look| Desk::new(worn(look), false));
    println!("{used:?} {told:?}");
    // The check, an option each side of the one chosen, the link, both buttons, and the rows in view.
    assert!(used.alike > 6 && told.undrawn > 0, "{used:?} {told:?}");
}

fn what_a_dialog_covers_keeps_the_contract<D: Driver<Desk>>() {
    let (used, _) = keep::<D, _>(|look| Desk::new(worn(look), true));
    // Its one button is all that a click does something on.
    assert_eq!(used.alike, 1);
}

fn the_button_keeps_the_contract<D: Driver<Buttons>>() {
    let (used, told) = keep::<D, _>(|look| Buttons(worn(look)));
    // Enter and Space, a click, and a tap, on the two that can be used.
    assert_eq!((told.controls, used.sent), (3, 8));
}

fn a_button_says_what_was_declared_and_whether_it_can_be_used<D: Driver<Buttons>>() {
    let theme = usual(false);
    let mut page = D::open((400.0, 100.0), Watched::new(Buttons(theme.clone())));
    page.frame();
    let marks = page.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(text) => Some((text.text.as_str(), text.color)),
        _ => None,
    });
    let expected = [
        ("Cancel", Some(theme.ink)),
        ("Save", Some(theme.primary.on)),
        ("Delete", Some(theme.muted)),
    ];
    assert_eq!(texts.collect::<Vec<_>>(), expected);
}

/// Several answers, with links in and out of view.
fn answers(look: Look) -> Window {
    let mut transcript = transcript();
    for _ in 0..4 {
        let message = transcript.add(Speaker::Answer);
        transcript.push(message, ANSWER);
    }
    Window {
        transcript,
        theme: worn(look),
        opened: Vec::new(),
        asked: Vec::new(),
    }
}

fn the_transcript_keeps_the_contract<D: Driver<Window>>() {
    let (_, told) = keep::<D, _>(answers);
    assert!(told.undrawn > 0, "every link was drawn");
}

/// How long frames take: a stress test (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{Driver, WIDTH, Window, answers, keep_pace};

    #[test]
    #[ignore = "a measure, in release"]
    fn a_transcript_keeps_its_pace_on_egui() {
        a_transcript_keeps_its_pace::<native_egui::testing::Contract<_>>();
    }

    #[test]
    #[ignore = "a measure, in release"]
    fn a_transcript_keeps_its_pace_on_own() {
        a_transcript_keeps_its_pace::<native_own::Window<_>>();
    }

    fn a_transcript_keeps_its_pace<D: Driver<Window>>() {
        eprintln!("{:?}", keep_pace::<D, _>(WIDTH, answers));
    }
}
