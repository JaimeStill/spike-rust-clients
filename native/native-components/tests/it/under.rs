//! A field that something lies over, such as a word about what was typed there: it takes every key wherever the pointer
//! rests, and what lies over it takes the pointer.

use crate::reading::usual;
use native_components::field;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{self, Key, Modifiers};
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(
    a_field_takes_every_key_while_the_pointer_rests_on_what_lies_over_it,
    what_lies_over_a_field_takes_the_pointer_from_it,
);

const FIELD: Rect = Rect::new(10.0, 60.0, 290.0, 120.0);
const OVER: Rect = Rect::new(60.0, 50.0, 240.0, 130.0);

struct Under {
    text: String,
    has_over: bool,
    is_area: bool,
}

impl App for Under {
    type Id = u8;
    type Command = String;

    fn page(&self) -> Page<'_, u8, String> {
        let mut page = Page::default();
        let submit = String::new();
        let kind = if self.is_area {
            let urgent = String::new();
            controls::Kind::Area { submit, urgent }
        } else {
            controls::Kind::Field { submit }
        };
        page.add(1, Control::new("Message", kind));
        if self.has_over {
            page.add(2, Control::inert("Not yet", Role::Alert));
        }
        page.write = Some(|_, text| Some(text));
        page
    }

    fn run(&mut self, text: String, _backend: &mut dyn Backend) {
        self.text = text;
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        field(ui, &theme, &1, FIELD, (&self.text, None));
        if self.has_over {
            ui.place(&2, OVER);
            ui.backend.fill(OVER, 0.0, theme.bg.raised);
        }
    }
}

/// A field that a person has clicked and typed in, after which something came over it, under the pointer.
fn open<D: Driver<Under>>(is_area: bool) -> D {
    let under = Under {
        text: String::new(),
        has_over: false,
        is_area,
    };
    let mut window = D::open((300.0, 200.0), Watched::new(under));
    window.frame();
    window.click(FIELD.center());
    window.text("second");
    window.frame();
    assert_eq!(window.app().app.text, "second");
    window.app_mut().app.has_over = true;
    window.frame();
    window.rest();
    window
}

fn a_field_takes_every_key_while_the_pointer_rests_on_what_lies_over_it<D: Driver<Under>>() {
    let control = Modifiers {
        control: true,
        ..Modifiers::NONE
    };
    for is_area in [false, true] {
        let mut window: D = open(is_area);
        for letter in [" ", "w", "o"] {
            window.text(letter);
            window.frame();
        }
        assert_eq!(window.app().app.text, "second wo", "area: {is_area}");
        // Held down on it as well.
        window.button(OVER.center(), false, true);
        window.text("rds");
        window.frame();
        window.button(OVER.center(), false, false);
        window.frame();
        assert_eq!(window.app().app.text, "second words", "area: {is_area}");
        window.press(Key::Char('a'), control);
        window.press(Key::Char('c'), control);
        window.frame();
        assert_eq!(window.copied().as_deref(), Some("second words"));
        window.erase(true, false);
        window.frame();
        assert_eq!(window.app().app.text, "", "area: {is_area}");
    }
}

fn what_lies_over_a_field_takes_the_pointer_from_it<D: Driver<Under>>() {
    for is_area in [false, true] {
        let mut window: D = open(is_area);
        // Where the field's first letters are, which would have the caret there, or some of the text selected.
        window.drag(Point::new(61.0, 90.0), Point::new(90.0, 90.0));
        window.frame();
        window.text("!");
        window.frame();
        assert_eq!(window.app().app.text, "second!", "area: {is_area}");
    }
}
