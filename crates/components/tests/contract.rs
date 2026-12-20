//! The toolkit's rules, kept by the button and the transcript.

mod reading;

use native_components::{Kind, Theme, button};
use native_egui::testing::Contract;
use native_markdown::Speaker;
use native_toolkit::contract::keep;
use native_toolkit::{App, Backend, Control, Page, Point, Ui};
use reading::{ANSWER, Window, transcript};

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

    fn show(&mut self, ui: &mut Ui<'_, u8>) -> Vec<u8> {
        let window = ui.window();
        ui.backend.darken(self.0.dark);
        ui.backend.fill(window, 0.0, self.0.colors.background);
        let mut left = 12.0;
        for id in 0..3 {
            let kind = if id == 1 { Kind::Primary } else { Kind::Plain };
            let at = |_, _| Point::new(left, 12.0);
            let control = Self::control(id);
            let shown = button(ui, &self.0, kind, (&id, &control), at);
            left = shown.right + 10.0;
        }
        Vec::new()
    }
}

#[test]
fn the_button_keeps_the_contract() {
    let report = keep::<Contract<_>, _>(|dark| Buttons(Theme::new(dark)));
    println!("{report:?}");
    // Enter and Space, and a click, on the two that can be used.
    assert_eq!((report.controls, report.sent), (3, 6));
}

#[test]
fn the_transcript_keeps_the_contract() {
    let report = keep::<Contract<_>, _>(|dark| {
        let mut transcript = transcript();
        for _ in 0..4 {
            let message = transcript.add(Speaker::Answer);
            transcript.push(message, ANSWER);
        }
        Window {
            transcript,
            theme: Theme::new(dark),
            opened: Vec::new(),
            asked: Vec::new(),
        }
    });
    println!("{report:?}");
    assert!(report.undrawn > 0, "every link was drawn");
}
