//! The keyboard, on the path the real app takes: keys as egui-winit sends them, through the same plugins.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod reading;

use eframe::egui::{
    Event, Id, Key, Modifiers, PointerButton, Pos2, Shape, TextEdit, Ui, pos2, vec2,
};
use egui_kittest::{Harness, kittest::Queryable as _};
use native_components::{Kind, Theme, Transcript, button};
use native_markdown::Speaker;

#[derive(Default)]
struct Page {
    prepared: bool,
    draft: String,
    sent: usize,
}

fn page() -> Harness<'static, Page> {
    let show = |ui: &mut Ui, page: &mut Page| {
        let theme = Theme::new(false);
        if !page.prepared {
            Theme::prepare(ui.ctx());
            theme.install(ui.ctx());
            // Or the window never comes to rest.
            ui.ctx()
                .all_styles_mut(|style| style.visuals.text_cursor.blink = false);
            ui.memory_mut(|memory| memory.request_focus(Id::unique("draft")));
            page.prepared = true;
            ui.ctx().request_repaint();
        }
        page.sent += usize::from(button(ui, &theme, Kind::Plain, "Send").clicked());
        let label = ui.label("Draft").id;
        ui.add(TextEdit::singleline(&mut page.draft).id(Id::unique("draft")))
            .labelled_by(label);
    };
    let mut page = Harness::builder()
        .with_size(vec2(400.0, 200.0))
        .allow_missing_glyphs()
        .build_ui_state(show, Page::default());
    page.run_steps(3);
    page
}

/// As egui-winit sends a key, which never says that it repeats.
fn key(page: &mut Harness<'_, Page>, key: Key, pressed: bool) {
    page.event(Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    page.step();
}

fn click(page: &mut Harness<'_, Page>, pos: Pos2) {
    page.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        page.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        page.step();
    }
}

#[test]
fn a_held_key_presses_a_button_once() {
    for held in [Key::Enter, Key::Space] {
        let mut page = page();
        key(&mut page, Key::Tab, true);
        page.run_steps(2);
        for _ in 0..5 {
            key(&mut page, held, true);
        }
        assert_eq!(page.state().sent, 1, "{held:?}");
        key(&mut page, held, false);
        key(&mut page, held, true);
        assert_eq!(page.state().sent, 2, "{held:?}, pressed again");
    }
}

#[test]
fn typing_goes_on_after_escape_and_after_a_button_is_clicked() {
    let mut page = page();
    page.event(Event::Text("one".into()));
    page.step();
    key(&mut page, Key::Escape, true);
    page.event(Event::Text(" two".into()));
    page.step();
    let button = page.get_by_label("Send").rect().center();
    click(&mut page, button);
    page.event(Event::Text(" three".into()));
    page.step();
    assert_eq!(page.state().sent, 1);
    assert_eq!(page.state().draft, "one two three");
}

#[test]
fn escape_on_a_button_leaves_the_focus_there() {
    let mut page = page();
    key(&mut page, Key::Tab, true);
    page.run_steps(2);
    key(&mut page, Key::Escape, true);
    page.step();
    key(&mut page, Key::Enter, true);
    assert_eq!(page.state().sent, 1);
}

#[test]
fn a_drag_that_starts_on_a_link_shows_no_ring() {
    let mut transcript = Transcript::new("test");
    let message = transcript.add(Speaker::Answer);
    transcript.push(message, "See [the carrier agreement](item:1) for it.");
    let mut reading = reading::open(vec2(500.0, 200.0), transcript);
    let ringed = |reading: &reading::Reading| {
        let mut shapes = reading.output().shapes.iter();
        shapes.any(|it| matches!(&it.shape, Shape::Rect(rect) if rect.stroke.width > 1.5))
    };
    let at = reading::painted(&reading).find("carrier agr|eement");
    reading::press(&reading, at, Modifiers::NONE);
    reading.step();
    reading::move_to(&reading, at + vec2(60.0, 0.0));
    reading.run_steps(2);
    assert!(!ringed(&reading), "while it is dragged");
    reading::let_go(&reading, at + vec2(60.0, 0.0));
    reading.run_steps(2);
    assert!(!ringed(&reading), "afterwards");
    let elsewhere = pos2(400.0, 150.0);
    reading::press(&reading, elsewhere, Modifiers::NONE);
    reading::let_go(&reading, elsewhere);
    reading.step();
    for _ in 0..2 {
        reading::key(&mut reading, Key::Tab, Modifiers::NONE);
    }
    assert!(ringed(&reading), "Tab shows where the keyboard is");
}
