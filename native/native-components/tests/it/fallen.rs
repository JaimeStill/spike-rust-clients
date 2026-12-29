//! That a key presses what a person saw to have the focus, or what they took it to themselves, and nothing that it fell to or was
//! sent to since.
//!
//! A key for what has gone presses nothing and scrolls nothing: the two tests that begin so are the halves of one sentence, and
//! whether a frame has shown the focus where it is now is for the focus to say.

use crate::reading::{arrive, usual};
use native_components::Kind::Plain;
use native_components::{Command, Names, Transcript, button, check, choice, field};
use native_contract::{Driver, Watched};
use native_frame::{App, Effect};
use native_interface::aria::{Action, ROOT};
use native_interface::{Control, Key, Kind, Modifiers, Press, node_id};
use native_markdown::Speaker;
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_egui!(
    a_key_for_what_has_gone_presses_nothing_that_the_focus_fell_to,
    a_key_for_what_has_gone_scrolls_nothing,
    a_key_presses_nothing_that_the_program_sent_the_focus_to_unseen,
    the_second_of_two_presses_in_a_frame_is_not_for_what_the_first_brought,
    a_key_presses_what_a_person_went_to_in_that_frame,
    what_is_typed_goes_into_the_field_that_the_focus_fell_to,
    after_a_click_that_took_its_button_away_a_key_shows_where_the_focus_is,
    a_letter_typed_there_shows_nobody_where_the_focus_is_so_the_next_key_does_not_press_it,
    after_a_click_a_key_presses_what_takes_turns_with_what_went,
    a_tool_that_presses_what_goes_hears_where_the_focus_is,
    what_only_copies_or_selects_is_never_held_back,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    First,
    Then,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    First,
    /// Sends the focus on, as an arrow in a tree does.
    Go,
    Then,
    Write(String),
    Read(Command),
}

/// What the other control is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Is {
    Button,
    Check,
    Choice,
    Field,
    /// A text to read, in which a key presses nothing.
    Text,
}

const CONTROL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};

/// Each with a key that does something there.
const KINDS: [(Is, Key); 7] = [
    (Is::Button, Key::Enter),
    (Is::Button, Key::Space),
    (Is::Check, Key::Space),
    (Is::Choice, Key::Space),
    (Is::Choice, Key::Right),
    (Is::Choice, Key::Down),
    (Is::Field, Key::Enter),
];

/// Two controls, of which the first may go, and the focus from there to the other.
struct Two {
    is: Is,
    has_first: bool,
    /// Whether a press on the first takes that away.
    goes: bool,
    /// Whether they take each other's place.
    turns: bool,
    text: Transcript<Id>,
    asks: Vec<Effect<Id>>,
    did: Vec<Act>,
}

impl App for Two {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        if self.has_first {
            let row = Kind::Row {
                activate: Some(Act::First),
                moves: vec![(Key::Down, Act::Go)],
                acts: Vec::new(),
            };
            page.add(Id::First, Control::new("First", row));
        }
        if self.is == Is::Text {
            page.steers = true;
            self.text.declare(&mut page, Act::Read);
            return page;
        }
        let copies = Press {
            modifiers: CONTROL,
            ..Key::Char('c').into()
        };
        page.hear(copies, Act::Read(Command::Copy));
        let then = match self.is {
            Is::Text => Kind::Inert,
            Is::Button => Kind::Button(Act::Then),
            Is::Check => Kind::Check {
                checked: false,
                toggle: Act::Then,
            },
            Is::Choice => Kind::Choice {
                chosen: None,
                options: ["one", "two"].map(|it| (it.to_owned(), Act::Then)).into(),
                keys: Vec::new(),
            },
            Is::Field => Kind::Field { submit: Act::Then },
        };
        page.add(Id::Then, Control::new("Then", then));
        if self.turns {
            page.alternate([Id::First, Id::Then]);
        }
        page.write = Some(|_, text| Some(Act::Write(text)));
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::First if self.goes => self.has_first = false,
            Act::Go => self.asks.push(Effect::Focus(Id::Then)),
            _ => {}
        }
        self.did.push(act);
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        std::mem::take(&mut self.asks)
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        let first = Rect::new(20.0, 20.0, 280.0, 60.0);
        if self.has_first {
            ui.place(&Id::First, first);
        }
        let then = Rect::new(20.0, 100.0, 280.0, 150.0);
        match self.is {
            Is::Button => {
                button(ui, &theme, Plain, &Id::Then, |_, _| then.corner());
            }
            Is::Check => check(ui, &theme, &Id::Then, (then, "Then")),
            Is::Choice => choice(ui, &theme, &Id::Then, then),
            Is::Field => {
                field(ui, &theme, &Id::Then, then, ("", None));
            }
            Is::Text => self.text.show(ui, &theme, then),
        }
    }
}

/// With the focus on the first, and that shown.
fn open<D: Driver<Two>>(is: Is) -> D {
    let mut window: D = launch(is, true);
    arrive(&mut window);
    assert_eq!(window.app().focus(), Some(&Id::First));
    window
}

/// As it opens, with nothing done yet.
fn launch<D: Driver<Two>>(is: Is, has_first: bool) -> D {
    let names = Names {
        whole: Id::Then,
        link: |_| Id::Then,
        fold: |_| Id::Then,
        touch: |_| Id::Then,
        read: |_: &Id| None,
    };
    let mut text = Transcript::document("text", names, "Then".to_owned());
    let message = text.add(Speaker::Answer);
    text.push(message, &"A line of it.\n\n".repeat(20));
    let two = Two {
        is,
        has_first,
        text,
        goes: false,
        turns: false,
        asks: Vec::new(),
        did: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(two));
    window.frame();
    window.rest();
    window
}

/// Presses a key and lets go of it, all before the next frame.
fn tap<D: Driver<Two>>(window: &mut D, key: Key) {
    for is_down in [true, false] {
        window.key(key, Modifiers::NONE, is_down);
    }
}

/// That this frame does nothing with the key, and the next press of it does.
fn waits_to_be_seen<D: Driver<Two>>(window: &mut D, (is, key): (Is, Key)) {
    // Held down and pressed again within the frame, it is unseen still.
    window.key(key, Modifiers::NONE, true);
    tap(window, key);
    tap(window, key);
    window.frame();
    assert_eq!(window.app().app.did, [], "{is:?}, {key:?}");
    assert_eq!(window.app().focus(), Some(&Id::Then), "{is:?}, {key:?}");
    window.rest();
    window.press(key, Modifiers::NONE);
    assert_eq!(window.app().app.did, [Act::Then], "{is:?}, {key:?}: seen");
}

fn a_key_for_what_has_gone_presses_nothing_that_the_focus_fell_to<D: Driver<Two>>() {
    for case in KINDS {
        let mut window: D = open(case.0);
        window.app_mut().app.has_first = false;
        waits_to_be_seen(&mut window, case);
    }
}

/// It was for the control that goes as they press, as Space is for a button, and an arrow or its letter for a choice. They meant to
/// scroll no text. Once a frame has shown the control gone, each key does.
fn a_key_for_what_has_gone_scrolls_nothing<D: Driver<Two>>() {
    for key in [Key::Space, Key::Down, Key::Char('j'), Key::PageDown] {
        let mut window: D = open(Is::Text);
        window.app_mut().app.has_first = false;
        for scrolls in [false, true] {
            tap(&mut window, key);
            window.frame();
            let by = window.app().app.text.scrolled();
            assert_eq!(by.is_some(), scrolls, "{key:?}: {by:?}");
            window.rest();
        }
    }
}

fn a_key_presses_nothing_that_the_program_sent_the_focus_to_unseen<D: Driver<Two>>() {
    for case in KINDS {
        let mut window: D = open(case.0);
        window.app_mut().app.asks.push(Effect::Focus(Id::Then));
        waits_to_be_seen(&mut window, case);
    }
}

/// As the second Enter on a button that stops something, where the field to write in takes the focus.
fn the_second_of_two_presses_in_a_frame_is_not_for_what_the_first_brought<D: Driver<Two>>() {
    for (is, key) in KINDS {
        let mut window: D = open(is);
        window.app_mut().app.goes = true;
        tap(&mut window, Key::Enter);
        tap(&mut window, key);
        window.frame();
        window.rest();
        assert_eq!(window.app().app.did, [Act::First], "{is:?}, {key:?}");
    }
}

/// By Tab, by a click, and by an arrow, where the program is asked to send it on.
fn a_key_presses_what_a_person_went_to_in_that_frame<D: Driver<Two>>() {
    type Go<D> = fn(&mut D);
    let ways: [(&str, Go<D>, &[Act]); 3] = [
        ("Tab", |window| window.tab(false), &[]),
        (
            "a click",
            |window| {
                let at = Point::new(270.0, 145.0);
                window.point(at);
                window.button(at, false, true);
                window.button(at, false, false);
            },
            &[],
        ),
        ("an arrow", |window| tap(window, Key::Down), &[Act::Go]),
    ];
    for (what, go, first) in ways {
        let mut window: D = open(Is::Field);
        go(&mut window);
        tap(&mut window, Key::Enter);
        window.frame();
        window.rest();
        let did = [first, &[Act::Then]].concat();
        assert_eq!(window.app().app.did, did, "{what}");
    }
}

fn what_is_typed_goes_into_the_field_that_the_focus_fell_to<D: Driver<Two>>() {
    let mut window: D = open(Is::Field);
    window.app_mut().app.has_first = false;
    window.text("x");
    window.frame();
    window.rest();
    assert_eq!(window.app().app.did, [Act::Write("x".to_owned())]);
}

const FIRST: Point = Point::new(150.0, 40.0);

/// Clicks the first, and has it go: by the click, or by itself some time after.
fn click_away<D: Driver<Two>>(window: &mut D, by_itself: bool) {
    window.app_mut().app.goes = !by_itself;
    window.click(FIRST);
    window.rest();
    window.app_mut().app.has_first = false;
    window.frame();
    window.rest();
    let two = window.app();
    assert_eq!(
        (two.focus(), &*two.app.did),
        (Some(&Id::Then), &[Act::First][..])
    );
}

/// A browser has it on nothing then, and the key does nothing. A field is no such place: its caret shows, and who stops what is
/// under way by a click goes on with what they wrote.
fn after_a_click_that_took_its_button_away_a_key_shows_where_the_focus_is<D: Driver<Two>>() {
    for (is, key) in KINDS {
        for by_itself in [false, true] {
            let case = format!("{is:?}, {key:?}, by itself: {by_itself}");
            let mut window: D = open(is);
            click_away(&mut window, by_itself);
            window.press(key, Modifiers::NONE);
            window.rest();
            let shown = [Act::First, Act::Then];
            if is == Is::Field {
                assert_eq!(window.app().app.did, shown, "{case}");
                continue;
            }
            assert_eq!(window.app().app.did, [Act::First], "{case}");
            window.press(key, Modifiers::NONE);
            assert_eq!(window.app().app.did, shown, "{case}: seen");
        }
    }
    // A tool hears of it as the ring comes, by Tab too.
    let mut window: D = open(Is::Button);
    click_away(&mut window, false);
    assert_eq!(window.told(|heard| heard.focus), Some(ROOT));
    window.tab(false);
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Then));
    let told = window.told(|heard| heard.focus);
    assert_eq!(told, Some(node_id(&Id::Then)));
    window.press(Key::Enter, Modifiers::NONE);
    assert_eq!(window.app().app.did, [Act::First, Act::Then]);
}

/// A window has just opened, or a click took its button away. A letter that is no shortcut there changes nothing that anybody sees.
fn a_letter_typed_there_shows_nobody_where_the_focus_is_so_the_next_key_does_not_press_it<
    D: Driver<Two>,
>() {
    let kinds = KINDS.into_iter().filter(|it| it.0 != Is::Field);
    for (is, key) in kinds {
        for has_opened in [true, false] {
            let case = format!("{is:?}, {key:?}, it has just opened: {has_opened}");
            let mut window: D = if has_opened {
                launch(is, false)
            } else {
                let mut window = open(is);
                click_away(&mut window, false);
                window
            };
            let did = window.app().app.did.clone();
            window.press(Key::Char('x'), Modifiers::NONE);
            window.rest();
            window.press(key, Modifiers::NONE);
            window.rest();
            assert_eq!(window.app().focus(), Some(&Id::Then), "{case}");
            assert_eq!(window.app().app.did, did, "{case}");
            window.press(key, Modifiers::NONE);
            let seen = [&did[..], &[Act::Then]].concat();
            assert_eq!(window.app().app.did, seen, "{case}: seen");
        }
    }
}

/// As Space after a click on Play, where a bar comes with its Pause.
fn after_a_click_a_key_presses_what_takes_turns_with_what_went<D: Driver<Two>>() {
    let mut window: D = open(Is::Button);
    window.app_mut().app.turns = true;
    click_away(&mut window, false);
    // As the second press of a double click it would be for nothing.
    for _ in 0..12 {
        window.frame();
    }
    window.press(Key::Space, Modifiers::NONE);
    assert_eq!(window.app().app.did, [Act::First, Act::Then]);
}

/// Who can't see it hears where they are: a tool's press is no pointer's, even where a pointer brought the focus there.
fn a_tool_that_presses_what_goes_hears_where_the_focus_is<D: Driver<Two>>() {
    for by_click in [false, true] {
        let mut window: D = open(Is::Button);
        if by_click {
            window.click(FIRST);
            window.rest();
            window.app_mut().app.did.clear();
        }
        window.app_mut().app.goes = true;
        window.ask(Action::Click, node_id(&Id::First));
        window.frame();
        window.rest();
        let told = window.told(|heard| heard.focus);
        assert_eq!(told, Some(node_id(&Id::Then)), "by a click: {by_click}");
        window.press(Key::Enter, Modifiers::NONE);
        assert_eq!(window.app().app.did, [Act::First, Act::Then]);
    }
}

/// The very first key does it, though nothing shows where the focus is: it changes nothing. So it is as the window opens, and where
/// a click took its button away.
fn what_only_copies_or_selects_is_never_held_back<D: Driver<Two>>() {
    let cases = [
        (Is::Text, 'c', Command::Copy),
        (Is::Text, 'a', Command::SelectAll),
        (Is::Button, 'c', Command::Copy),
        (Is::Choice, 'c', Command::Copy),
    ];
    for (is, letter, command) in cases {
        for has_fallen in [false, true] {
            let case = format!("{letter}, {is:?}, fallen: {has_fallen}");
            let mut window: D = launch(is, has_fallen);
            if has_fallen {
                click_away(&mut window, false);
            }
            window.app_mut().app.did.clear();
            window.press(Key::Char(letter), CONTROL);
            let did = &window.app().app.did;
            assert_eq!(*did, [Act::Read(command.clone())], "{case}");
        }
    }
}
