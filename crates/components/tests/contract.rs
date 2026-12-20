//! The toolkit's rules, kept by the button and the transcript.

mod reading;

use native_components::{Kind, Theme, button};
use native_markdown::Speaker;
use native_toolkit::contract::{Driver, Form, Look, Mark, Watched, keep, keep_backend};
use native_toolkit::{App, Backend, Control, Page, Point, Ui};
use reading::{ANSWER, Window, transcript};

fn worn(look: Look) -> Theme {
    let mut theme = Theme::new(look.dark);
    if look.large {
        theme.text = Theme::LARGEST;
    }
    theme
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
        ui.backend.fill(window, 0.0, self.0.colors.background);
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

fn the_button_keeps_the_contract<D: Driver<Buttons>>() {
    let report = keep::<D, _>(|look| Buttons(worn(look)));
    println!("{report:?}");
    // Enter and Space, a click, and a tap, on the two that can be used.
    assert_eq!((report.controls, report.sent), (3, 8));
}

fn a_button_says_what_was_declared_and_whether_it_can_be_used<D: Driver<Buttons>>() {
    let theme = Theme::new(false);
    let mut page = D::open((400.0, 100.0), Watched::new(Buttons(theme)));
    page.frame();
    let marks = page.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(text) => Some((text.text.as_str(), text.color)),
        _ => None,
    });
    let colors = theme.colors;
    let expected = [
        ("Cancel", Some(colors.text)),
        ("Save", Some(colors.on_accent)),
        ("Delete", Some(colors.muted)),
    ];
    assert_eq!(texts.collect::<Vec<_>>(), expected);
}

fn the_transcript_keeps_the_contract<D: Driver<Window>>() {
    let report = keep::<D, _>(|look| {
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
    });
    println!("{report:?}");
    assert!(report.undrawn > 0, "every link was drawn");
}
