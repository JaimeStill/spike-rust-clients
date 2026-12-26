//! What a person types on when the field has gone from under them: it was for that field, and does nothing else.

use crate::reading::{arrive, usual};
use native_components::{Kind, button, field};
use native_contract::{Driver, Keys, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Key, Modifiers, Shortcut};
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    letters_typed_on_as_their_field_goes_are_no_shortcuts,
    letters_typed_on_as_another_field_takes_its_place_are_typed_there,
    a_shortcut_is_one_again_once_the_run_has_ended,
    a_pause_of_three_quarters_of_a_second_ends_the_run_and_a_shorter_one_does_not,
    a_line_that_was_begun_is_no_end_of_the_run,
    a_shortcut_that_is_tried_again_and_again_is_one_after_three_seconds,
    what_is_typed_in_a_field_after_a_letter_that_was_a_command_is_all_there,
    a_tab_that_went_nowhere_selects_nothing_in_a_field_that_comes_later,
    a_dialog_that_opens_on_a_field_selects_it_and_nothing_does_as_a_person_comes_back_to_it,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Open,
    Dialog,
    View,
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
    /// In a view that is a new one each time a person goes back, where the focus goes to the field of the same name.
    Renewed,
    /// Gone.
    Nowhere,
    /// Gone with all else that could have the focus.
    Bare,
    /// Gone, with another in its place, which the focus falls back to.
    Replaced,
}

struct Room {
    at: At,
    /// Whether nothing is sent from the field, so that Enter begins a line there.
    sends_nothing: bool,
    written: String,
    other: String,
    done: Vec<Act>,
}

impl App for Room {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        let kind = match self.sends_nothing {
            true => native_interface::Kind::Lines,
            false => native_interface::Kind::Field { submit: Act::Send },
        };
        let field = |label: &str| Control::new(label, kind.clone());
        if self.at == At::Dialog {
            page.cover(Some("A dialog is open".to_owned()));
        }
        if self.at != At::Bare {
            page.add(Id::Open, Control::button("Open", Act::Open));
        }
        match self.at {
            At::Dialog => {
                page.cover(None);
                page.open(Id::Dialog, Control::inert("New", Role::Dialog), Vec::new());
                page.add(Id::Field, field("Name"));
                page.close();
                page.layer(Id::Dialog, 0, Some(Id::Field));
            }
            At::View => page.add(Id::Field, field("Name")),
            At::Renewed => {
                page.open(Id::View, Control::inert("View", Role::Main), Vec::new());
                page.add(Id::Field, field("Name"));
                page.close();
                page.generation(Id::View, self.done.len() as u64);
                page.back = Some(Act::Send);
            }
            At::Nowhere | At::Bare => {}
            At::Replaced => page.add(Id::Other, field("Other")),
        }
        page.fallback = Some(|id| match id {
            Id::Field => vec![Id::Other, Id::Field, Id::Open],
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
        if self.at != At::Bare {
            button(ui, &theme, Kind::Plain, &Id::Open, at);
        }
        let place = Rect::new(20.0, 100.0, 280.0, 150.0);
        match self.at {
            At::Dialog | At::View | At::Renewed => {
                field(ui, &theme, &Id::Field, place, (&self.written, None));
            }
            At::Replaced => field(ui, &theme, &Id::Other, place, (&self.other, None)),
            At::Nowhere | At::Bare => {}
        }
    }
}

/// A person who has typed "na" in the field, which then goes.
fn typed<D: Driver<Room>>(from: At, to: At) -> D {
    let room = Room {
        at: from,
        sends_nothing: false,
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

/// Lets this many frames pass, each 16 ms by the window's own time.
fn pass<D: Driver<Room>>(window: &mut D, frames: usize) {
    for _ in 0..frames {
        window.frame();
    }
}

/// For longer in all than one pause may be, with a Space and the Enter that would send it, which would press
/// what the focus has come to.
fn letters_typed_on_as_their_field_goes_are_no_shortcuts<D: Driver<Room>>() {
    for from in [At::Dialog, At::View] {
        let mut window: D = typed(from, At::Nowhere);
        for _ in 0..2 {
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

/// Where nothing is sent by Enter it is as any letter.
fn a_line_that_was_begun_is_no_end_of_the_run<D: Driver<Room>>() {
    let mut window: D = typed(At::View, At::View);
    window.app_mut().app.sends_nothing = true;
    window.frame();
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    assert_eq!(window.app().app.written, "na\n");
    window.app_mut().app.at = At::Nowhere;
    strike(&mut window, 's');
    window.frame();
    assert_eq!(window.app().app.done, []);
}

/// Presses `s` this many frames after it was last pressed, the two that the driver gives a key among them.
fn strike_after<D: Driver<Room>>(window: &mut D, frames: usize) {
    pass(window, frames - 2);
    strike(window, 's');
}

fn a_pause_of_three_quarters_of_a_second_ends_the_run_and_a_shorter_one_does_not<
    D: Driver<Room>,
>() {
    // 736 ms, and 752 ms.
    for (frames, done) in [(46, vec![]), (47, vec![Act::Settings])] {
        let mut window: D = typed(At::Dialog, At::Nowhere);
        strike(&mut window, 's');
        strike_after(&mut window, frames);
        assert_eq!(window.app().app.done, done, "{frames} frames");
    }
}

/// Each try is within a pause of the one before, and dropped, until the field has been gone for too long.
fn a_shortcut_that_is_tried_again_and_again_is_one_after_three_seconds<D: Driver<Room>>() {
    let mut window: D = typed(At::Dialog, At::Nowhere);
    strike(&mut window, 's');
    // To 2.7 s and a little, and then to 3.4 s.
    for _ in 0..4 {
        strike_after(&mut window, 42);
        assert_eq!(window.app().app.done, []);
    }
    strike_after(&mut window, 42);
    assert_eq!(window.app().app.done, [Act::Settings]);
}

/// All of it in one slow frame: the shortcut's key, held, the Tab that comes to the field, and what is typed there. The
/// letters that the shortcut's key types are for nobody, and take none of the field's with them.
fn what_is_typed_in_a_field_after_a_letter_that_was_a_command_is_all_there<D: Driver<Room>>() {
    let room = Room {
        at: At::View,
        sends_nothing: false,
        written: String::new(),
        other: String::new(),
        done: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(room));
    window.frame();
    arrive(&mut window);
    if window.app().focus() != Some(&Id::Open) {
        window.tab(false);
        window.frame();
    }
    assert_eq!(window.app().focus(), Some(&Id::Open));
    for is_down in [true, true, true, false] {
        window.key(Key::Char('s'), Modifiers::NONE, is_down);
    }
    window.tab(false);
    window.text("na");
    window.frame();
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Field));
    assert_eq!(window.app().app.done, [Act::Settings]);
    assert_eq!(window.app().app.written, "na");
}

/// A field that Tab comes to is selected whole, for the next letter to take the place of all of it. This one comes by
/// itself, a frame after a Tab that found nothing to go to.
fn a_tab_that_went_nowhere_selects_nothing_in_a_field_that_comes_later<D: Driver<Room>>() {
    let mut window: D = typed(At::View, At::Bare);
    window.frame();
    assert_eq!(window.app().focus(), None);
    window.tab(false);
    window.frame();
    window.app_mut().app.at = At::View;
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Field));
    window.text("x");
    window.frame();
    window.frame();
    let written = &window.app().app.written;
    assert!(["nax", "xna"].contains(&&**written), "{written}");
}

/// What is typed takes the place of what was there, once: from then on the field is as the person left it. In one of several
/// lines nothing is selected, as by Tab.
fn a_dialog_that_opens_on_a_field_selects_it_and_nothing_does_as_a_person_comes_back_to_it<
    D: Driver<Room>,
>() {
    for (has_lines, kept) in [(false, ""), (true, "na")] {
        let mut window: D = typed(At::View, At::Nowhere);
        window.frame();
        window.app_mut().app.sends_nothing = has_lines;
        window.app_mut().app.at = At::Dialog;
        window.frame();
        assert_eq!(window.app().focus(), Some(&Id::Field));
        for letter in ["x", "y"] {
            window.text(letter);
            window.frame();
        }
        window.frame();
        let all = |own: &str, more: &str| [format!("{own}{more}"), format!("{more}{own}")];
        let written = window.app().app.written.clone();
        assert!(all(kept, "xy").contains(&written), "{has_lines}: {written}");
        // Somebody clicks beside it, and in it again.
        window.click(Point::new(150.0, 95.0));
        window.frame();
        window.click(Point::new(26.0, 116.0));
        window.frame();
        assert_eq!(window.app().focus(), Some(&Id::Field));
        window.text("z");
        window.frame();
        window.frame();
        let now = &window.app().app.written;
        assert_eq!(now.len(), written.len() + 1, "{has_lines}: {now}");
    }
}

/// The key that goes to the line's start came before the person went back, which made the field another, all in one frame. So
/// that key is for the one before. On egui each key has the frame end before what follows it, so only the headless backend
/// hands all of them over at once.
#[test]
fn a_field_of_a_new_generation_gets_nothing_that_was_pressed_before_it() {
    let mut window: native_headless::Window<Room> = typed(At::Renewed, At::Renewed);
    let (start, held) = Keys::of(false).line;
    window.key(start, held, true);
    window.travel(true, true);
    window.key(Key::Char('x'), Modifiers::NONE, true);
    window.frame();
    window.frame();
    assert_eq!(window.app().app.done, [Act::Send]);
    assert_eq!(window.app().focus(), Some(&Id::Field));
    assert_eq!(window.app().app.written, "nax");
}
