//! The toolkit's rules, kept by a program with every kind of control, the button, and the transcript.

use crate::desk::{Desk, Wall};
use crate::reading::{ANSWER, Window, transcript, usual};
use crate::replacing;
use native_components::glyph::octicons;
use native_components::{
    Kind, Theme, button, field, field_height, glyph, glyph_button, glyph_button_size, kbd,
};
use native_contract::{
    Driver, Form, Look, Mark, WIDTH, Watched, keep, keep_backend, keep_drawn, keep_pace, keep_page,
};
use native_frame::App;
use native_interface::{Control, Key, Kind as Does, Modifiers, Press, Shortcut};
use native_markdown::Speaker;
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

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

/// The same, on a page that copies something by the keys for that, and where the letter of those is a command by itself.
struct Lettered(Buttons);

impl App for Lettered {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = self.0.page();
        page.shortcuts.push(Shortcut {
            character: 'c',
            command: 0,
        });
        let copies = Press {
            modifiers: Modifiers {
                control: true,
                ..Modifiers::NONE
            },
            ..Key::Char('c').into()
        };
        page.hear(copies, 1);
        page
    }

    fn run(&mut self, command: u8, backend: &mut dyn Backend) {
        self.0.run(command, backend);
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        self.0.show(ui);
    }
}

on_each_backend!(
    the_backend_keeps_the_contract,
    every_kind_of_control_keeps_the_contract,
    what_a_dialog_covers_keeps_the_contract,
    a_table_and_a_theme_s_picture_keep_the_contract,
    the_button_keeps_the_contract,
    a_button_says_what_was_declared_and_whether_it_can_be_used,
    the_transcript_keeps_the_contract,
);

fn the_backend_keeps_the_contract<D: Driver<Form>>() {
    keep_backend::<D>();
}

/// Each backend takes the system as a value, so that its keys for a Mac can be tested on any.
#[test]
fn each_backend_keeps_the_contract_with_the_keys_of_each_system() {
    keep_backend::<native_headless::Window<Form, true>>();
    keep_backend::<native_headless::Window<Form, false>>();
    keep_backend::<native_egui::testing::Contract<Form, true>>();
    keep_backend::<native_egui::testing::Contract<Form, false>>();
}

/// A Mac copies with Command and C, which the page hears as its keys for that, and as no press of C alone.
#[test]
fn a_letter_that_copies_too_keeps_the_contract_with_the_keys_of_each_system() {
    let page = |look| Lettered(Buttons(worn(look)));
    keep_page::<native_headless::Window<_, true>, _>(WIDTH, page);
    keep_page::<native_headless::Window<_, false>, _>(WIDTH, page);
    keep_page::<native_egui::testing::Contract<_, true>, _>(WIDTH, page);
    keep_page::<native_egui::testing::Contract<_, false>, _>(WIDTH, page);
}

fn every_kind_of_control_keeps_the_contract<D: Driver<Desk>>() {
    let (used, told) = keep::<D, _>(|look| Desk::new(worn(look), false));
    println!("{used:?} {told:?}");
    // The check, an option each side of the one chosen, the link, both buttons, the rows in view, and four options of the
    // select.
    assert!(used.alike > 10 && told.undrawn > 0, "{used:?} {told:?}");
    assert!(used.rested > 20, "{used:?}");
}

fn what_a_dialog_covers_keeps_the_contract<D: Driver<Desk>>() {
    let (used, _) = keep::<D, _>(|look| Desk::new(worn(look), true));
    // Its one button, and the four options that the contract chooses in its select.
    assert_eq!(used.alike, 1 + 4);
    assert!(used.rested > 0, "{used:?}");
}

fn a_table_and_a_theme_s_picture_keep_the_contract<D: Driver<Wall>>() {
    // The contract looks at what is in view, so it is kept with each part of them there.
    let ups = [0.0, 500.0, 1000.0];
    for up in ups {
        keep_drawn::<D, _>(WIDTH, |look| Wall::new(worn(look), up));
    }
    let large = worn(Look {
        dark: false,
        large: true,
    });
    let mut window = D::open((320.0, 700.0), Watched::new(Wall::new(large, 0.0)));
    window.frame();
    let bottom = window.app().app.bottom;
    assert!(bottom < ups[2] + 700.0, "{bottom}");
}

/// What is wrong with a [`Faulty`] page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    None,
    /// The glyph of a button is in the color it stands on, beside a key that begins the button's name.
    GlyphInItsFill,
    /// The glyph is cut in half, and the button isn't.
    GlyphCut,
    /// The name of a button that can be used is as faint as that of one that can't.
    FaintName,
    /// So is what a person wrote in a field that can't be changed now.
    FaintWords,
}

/// A page with one fault of what is seen, for the contract to refuse, or with none.
struct Faulty(Theme, Fault);

impl App for Faulty {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = Page::default();
        page.add(0, Control::button("Settings", 0));
        page.add(1, Control::button("Save", 1));
        let mut control = Control::button("Delete", 2);
        control.refused = Some("There is nothing to delete".to_owned());
        page.add(2, control);
        let mut control = Control::new("Name", Does::Field { submit: 3 });
        control.refused = Some("It is being saved".to_owned());
        page.add(3, control);
        page.write = Some(|id, _| Some(*id));
        page
    }

    fn run(&mut self, _command: u8, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let Self(theme, fault) = self;
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let (wide, high) = glyph_button_size(ui, theme, Some("S"));
        let gear = Rect::sized(Point::new(12.0, 12.0), wide, high);
        if matches!(fault, Fault::GlyphInItsFill | Fault::GlyphCut) {
            ui.place(&0, gear);
            ui.backend.fill(gear, 0.0, theme.bg.control);
            let (at, size) = (gear.corner().moved(4.0, 4.0), theme.size.m);
            let (ink, right) = if *fault == Fault::GlyphCut {
                (theme.ink, at.x + size / 2.0)
            } else {
                (theme.bg.control, gear.right)
            };
            ui.within(Rect { right, ..gear }, |ui| {
                glyph(ui.backend, octicons::GEAR, at, size, ink);
            });
            kbd(ui, theme, "S", at.moved(size + 4.0, 0.0), theme.ink);
            if ui.is_marked(&0) {
                native_components::ring(ui, theme, gear);
            }
        } else {
            glyph_button(ui, theme, &0, (octicons::GEAR, Some("S")), gear);
        }
        let mut look = theme.clone();
        if *fault == Fault::FaintName {
            look.ink = theme.faint;
        }
        let mut top = gear.bottom + 12.0;
        for id in 1..3 {
            let at = |_, _| Point::new(12.0, top);
            top = button(ui, &look, Kind::Plain, &id, at).bottom + 12.0;
        }
        let high = field_height(theme, 1, true);
        let place = Rect::new(12.0, top, window.right - 12.0, top + high);
        field(ui, theme, &3, place, ("", None));
        let ink = if *fault == Fault::FaintWords {
            theme.faint
        } else {
            theme.ink
        };
        let words = ui.words("Mine", theme.words(ink));
        let at = Point::new(20.0, place.bottom - words.height - 4.0);
        ui.backend.text(at, &words, None);
    }
}

#[test]
fn a_page_whose_glyph_or_words_can_t_be_seen_is_refused_and_one_without_the_fault_is_not() {
    for (fault, said) in [
        (Fault::None, None),
        (
            Fault::GlyphInItsFill,
            Some("isn't painted there to be seen"),
        ),
        (Fault::GlyphCut, Some("isn't painted there to be seen")),
        (Fault::FaintName, Some("\"Save\" has a contrast of")),
        (Fault::FaintWords, Some("\"Mine\" has a contrast of")),
    ] {
        let kept = std::panic::catch_unwind(|| {
            let page = |look| Faulty(worn(look), fault);
            keep_drawn::<native_headless::Window<_>, _>(WIDTH, page);
        });
        let told = kept.err().map(|panic| {
            let told = panic.downcast_ref::<String>().cloned();
            told.unwrap_or_else(|| format!("{panic:?}"))
        });
        match said {
            None => assert_eq!(told, None),
            Some(said) => {
                let is_it = told.as_ref().is_some_and(|told| told.contains(said));
                assert!(is_it, "{fault:?}: {told:?}");
            }
        }
    }
}

/// The buttons, and a text whose parts have these names.
struct Named(Buttons, [u8; 2]);

impl App for Named {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = self.0.page();
        let [one, other] = self.1;
        page.text(9, [(one, "Take care.".into()), (other, "It goes.".into())]);
        page
    }

    fn run(&mut self, command: u8, backend: &mut dyn Backend) {
        self.0.run(command, backend);
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        self.0.show(ui);
    }
}

#[test]
fn a_page_with_two_by_one_name_is_refused_and_one_without_is_not() {
    for (names, said) in [
        ([7, 8], None),
        ([7, 7], Some("names: 7 stands twice")),
        ([7, 2], Some("names: 2 stands twice")),
    ] {
        let kept = std::panic::catch_unwind(|| {
            let page = |look| Named(Buttons(worn(look)), names);
            keep_page::<native_headless::Window<_>, _>(WIDTH, page);
        });
        let told = kept.err().map(|panic| {
            let told = panic.downcast_ref::<String>().cloned();
            told.unwrap_or_else(|| format!("{panic:?}"))
        });
        assert_eq!(told.as_deref(), said, "{names:?}");
    }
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
        ("Delete", Some(theme.faint)),
    ];
    assert_eq!(texts.collect::<Vec<_>>(), expected);
}

/// Several answers, with links in and out of view, and what a session has beside them: titles, what a person wrote, and
/// steps to open.
fn answers(look: Look) -> Window {
    let mut transcript = transcript();
    replacing::session(&mut transcript);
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
    fn a_transcript_keeps_its_pace_on_headless() {
        a_transcript_keeps_its_pace::<native_headless::Window<_>>();
    }

    fn a_transcript_keeps_its_pace<D: Driver<Window>>() {
        eprintln!("{:?}", keep_pace::<D, _>(WIDTH, answers));
    }
}
