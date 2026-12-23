//! What a person types on when the field has gone from under them: it was for that field, and does nothing else.

use crate::reading::usual;
use native_components::{Kind, button, field};
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{self, Key, Modifiers, Shortcut};
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(
    letters_typed_on_as_their_field_goes_are_no_shortcuts,
    letters_typed_on_as_another_field_takes_its_place_are_typed_there,
    a_shortcut_is_one_again_once_the_run_has_ended,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Open,
    Dialog,
    Field,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Write(Id, String),
    Send,
    Open,
    Settings,
}

/// Where the field is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// In a dialog, which gives the focus back to the button as it closes.
    Dialog,
    /// In the view, where the focus goes to the button as another takes the view's place.
    View,
    /// Gone.
    Nowhere,
    /// Gone, with another in its place, which the focus falls back to.
    Replaced,
}

struct Room {
    at: At,
    written: String,
    other: String,
    done: Vec<Act>,
}

impl App for Room {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        let field = |label: &str| Control::new(label, controls::Kind::Field { submit: Act::Send });
        if self.at == At::Dialog {
            page.cover(Some("A dialog is open".to_owned()));
        }
        page.add(Id::Open, Control::button("Open", Act::Open));
        match self.at {
            At::Dialog => {
                page.cover(None);
                page.open(Id::Dialog, Control::inert("New", Role::Dialog), Vec::new());
                page.add(Id::Field, field("Name"));
                page.close();
                page.layer(Id::Dialog, 0, Some(Id::Field));
            }
            At::View => page.add(Id::Field, field("Name")),
            At::Nowhere => {}
            At::Replaced => page.add(Id::Other, field("Other")),
        }
        page.fallback = Some(|id| match id {
            Id::Field => vec![Id::Other, Id::Open],
            _ => Vec::new(),
        });
        page.write = Some(|id, text| Some(Act::Write(*id, text)));
        let shortcut = |character, command| Shortcut { character, command };
        page.shortcuts = vec![shortcut('s', Act::Settings), shortcut('?', Act::Settings)];
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::Write(Id::Other, text) => self.other = text,
            Act::Write(_, text) => self.written = text,
            act => self.done.push(act),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        let at = |_, _| Point::new(20.0, 20.0);
        button(ui, &theme, Kind::Plain, &Id::Open, at);
        let place = Rect::new(20.0, 100.0, 280.0, 150.0);
        match self.at {
            At::Dialog | At::View => {
                field(ui, &theme, &Id::Field, place, (&self.written, None));
            }
            At::Replaced => field(ui, &theme, &Id::Other, place, (&self.other, None)),
            At::Nowhere => {}
        }
    }
}

/// A person who has typed "na" in the field, which then goes.
fn typed<D: Driver<Room>>(from: At, to: At) -> D {
    let room = Room {
        at: from,
        written: String::new(),
        other: String::new(),
        done: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(room));
    window.frame();
    for _ in 0..2 {
        if window.app().focus() != Some(&Id::Field) {
            window.tab(false);
            window.frame();
        }
    }
    assert_eq!(window.app().focus(), Some(&Id::Field), "{from:?}");
    for letter in ["n", "a"] {
        window.text(letter);
        window.frame();
    }
    window.frame();
    assert_eq!(window.app().app.written, "na", "{from:?}");
    window.app_mut().app.at = to;
    window
}

/// Presses a letter's key, which types it too. The driver's `text` alone presses none on one of the backends.
fn strike<D: Driver<Room>>(window: &mut D, letter: char) {
    window.press(Key::Char(letter), Modifiers::NONE);
}

/// Lets this many frames pass, each a sixtieth of a second by the window's own time.
fn pass<D: Driver<Room>>(window: &mut D, frames: usize) {
    for _ in 0..frames {
        window.frame();
    }
}

/// For longer than a pause may be from the first letter on, with a Space and the Enter that would send it, which would press
/// what the focus has come to.
fn letters_typed_on_as_their_field_goes_are_no_shortcuts<D: Driver<Room>>() {
    for from in [At::Dialog, At::View] {
        let mut window: D = typed(from, At::Nowhere);
        for _ in 0..3 {
            for letter in ['s', '?'] {
                strike(&mut window, letter);
                pass(&mut window, 20);
            }
            window.press(Key::Space, Modifiers::NONE);
            pass(&mut window, 20);
        }
        assert_eq!(window.app().focus(), Some(&Id::Open), "{from:?}");
        window.press(Key::Enter, Modifiers::NONE);
        window.frame();
        assert_eq!(window.app().app.done, [], "{from:?}");
        assert_eq!(window.app().app.written, "na", "{from:?}");
    }
}

fn letters_typed_on_as_another_field_takes_its_place_are_typed_there<D: Driver<Room>>() {
    let mut window: D = typed(At::View, At::Replaced);
    for letter in ['s', '?'] {
        strike(&mut window, letter);
    }
    window.frame();
    assert_eq!(window.app().app.other, "s?");
    assert_eq!(window.app().app.done, []);
}

/// By a pause of three quarters of a second, and at once by a key that types nothing, by a press, and by the Enter that
/// sent what was written.
fn a_shortcut_is_one_again_once_the_run_has_ended<D: Driver<Room>>() {
    type End<D> = (&'static str, fn(&mut D));
    let ends: [End<D>; 4] = [
        ("a pause", |window| pass(window, 50)),
        ("Escape", |window| {
            window.press(Key::Escape, Modifiers::NONE)
        }),
        ("a press", |window| window.click(Point::new(250.0, 180.0))),
        ("the last Enter", |window| {
            window.press(Key::Enter, Modifiers::NONE);
        }),
    ];
    for (how, end) in ends {
        let mut window: D = typed(At::Dialog, At::Nowhere);
        strike(&mut window, 's');
        window.frame();
        end(&mut window);
        window.frame();
        assert_eq!(window.app().app.done, [], "{how}");
        strike(&mut window, 's');
        window.frame();
        assert_eq!(window.app().app.done, [Act::Settings], "{how}");
    }
    // Sent from the field: the answer closes the dialog, and the next key is a shortcut at once.
    let mut window: D = typed(At::Dialog, At::Dialog);
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    window.app_mut().app.at = At::Nowhere;
    strike(&mut window, 's');
    window.frame();
    assert_eq!(window.app().app.done, [Act::Send, Act::Settings]);
}
