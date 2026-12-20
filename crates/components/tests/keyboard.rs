//! The keyboard, on the path the real app takes: keys as egui-winit sends them, through the same plugins.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod reading;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Shape, pos2, vec2};
use egui_kittest::kittest::Queryable as _;
use native_components::{Kind, Theme, button};
use native_egui::testing::{self, Shown as _};
use native_markdown::Speaker;
use native_toolkit::router::Role;
use native_toolkit::{App, Backend, Control, Field, Page, Point, Rect, Ui, node_id};

#[derive(Default)]
struct Form {
    draft: String,
    sent: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Draft,
    Send,
}

impl App for Form {
    type Id = Id;
    type Command = ();

    fn page(&self) -> Page<'_, Id, ()> {
        let mut page = Page::default();
        page.add(
            Id::Draft,
            Control::new(
                "Draft",
                Role::Area {
                    submit: (),
                    urgent: (),
                },
            ),
        );
        page.add(Id::Send, Control::button("Send", ()));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {
        self.sent += 1;
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) -> Vec<()> {
        let theme = Theme::new(false);
        let send = Control::button("Send", ());
        let at = |_, _| Point::new(20.0, 20.0);
        button(ui, &theme, Kind::Plain, (&Id::Send, &send), at);
        let field = Field {
            node: node_id(&Id::Draft),
            name: "Draft",
            text: &mut self.draft,
            rect: Rect::new(20.0, 80.0, 300.0, 140.0),
            style: theme.words(theme.colors.text),
            marks: (theme.colors.selection, theme.colors.accent),
            focused: false,
            lines: true,
        };
        ui.edit(&Id::Draft, field);
        Vec::new()
    }
}

type Shown = testing::Window<Form>;

fn page() -> Shown {
    testing::open((400.0, 200.0), Form::default())
}

/// As egui-winit sends a key, which never says that it repeats.
fn key(page: &mut Shown, key: Key, pressed: bool) {
    page.event(Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    page.step();
}

fn click(page: &mut Shown, pos: Pos2) {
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
        assert_eq!(page.program().app.sent, 1, "{held:?}");
        key(&mut page, held, false);
        key(&mut page, held, true);
        assert_eq!(page.program().app.sent, 2, "{held:?}, pressed again");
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
    assert_eq!(page.program().app.sent, 1);
    assert_eq!(page.program().app.draft, "one two three");
}

#[test]
fn escape_on_a_button_leaves_the_focus_there() {
    let mut page = page();
    key(&mut page, Key::Tab, true);
    page.run_steps(2);
    key(&mut page, Key::Escape, true);
    page.step();
    key(&mut page, Key::Enter, true);
    assert_eq!(page.program().app.sent, 1);
}

#[test]
fn a_drag_that_starts_on_a_link_shows_no_ring() {
    let mut transcript = reading::transcript();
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

#[test]
fn enter_sends_a_draft_and_shift_with_it_starts_a_line() {
    let mut page = page();
    let enter = |page: &mut Shown, modifiers: Modifiers| {
        for pressed in [true, true, false] {
            page.event(Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            page.step();
        }
    };
    page.event(Event::Text("one".to_owned()));
    enter(&mut page, Modifiers::SHIFT);
    page.run();
    let draft = page.app().draft.clone();
    assert!(draft.starts_with("one\n"), "{draft:?}");
    assert_eq!(page.app().sent, 0);
    for modifiers in [Modifiers::NONE, Modifiers::CTRL, Modifiers::COMMAND] {
        enter(&mut page, modifiers);
    }
    assert_eq!(page.app().draft, draft, "only Shift starts a line");
    assert_eq!(page.app().sent, 3, "once for each, however long it's held");
}
