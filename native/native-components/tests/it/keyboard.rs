//! The keyboard, on the path the real app takes.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{Window, arrive, usual};
use native_components::{Kind, button};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::{Control, Key, Modifiers};
use native_markdown::Speaker;
use native_surface::{Backend, Field, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    what_moves_the_caret_brings_the_field_into_view,
    a_held_key_presses_a_button_once,
    typing_goes_on_after_escape_and_a_click_takes_the_focus,
    escape_on_a_button_leaves_the_focus_there,
    a_drag_that_starts_on_a_link_shows_no_ring,
    enter_sends_a_draft_and_shift_with_it_starts_a_line,
    the_click_that_goes_to_a_field_puts_the_caret_there,
    tab_selects_the_one_line_it_comes_to_and_nothing_of_several,
    a_field_with_keys_of_its_own_is_told_by_the_backend_alone,
    the_systems_ways_back_and_forward_work_in_a_field_once_it_has_what_was_typed,
);

/// What a person can do in the form.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Write(String),
    Send,
    Back,
    Forward,
}

#[derive(Default)]
struct Form {
    draft: String,
    sent: usize,
    /// What the draft was at each step back, and forward.
    travelled: Vec<(bool, String)>,
    /// Whether the draft is a region with a key of its own, as a search field that Escape leaves is.
    has_keys: bool,
    /// Whether it is one line.
    is_line: bool,
    /// Whether a frame was to bring what has the focus into view.
    was_revealed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Draft,
    Send,
}

impl App for Form {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        let draft = Control::new(
            "Draft",
            native_interface::Kind::Area {
                submit: Act::Send,
                urgent: Act::Send,
            },
        );
        if self.has_keys {
            page.open(Id::Draft, draft, vec![(Key::Escape.into(), Act::Send)]);
            page.close();
        } else {
            page.add(Id::Draft, draft);
        }
        page.add(Id::Send, Control::button("Send", Act::Send));
        page.write = Some(|_, text| Some(Act::Write(text)));
        (page.back, page.forward) = (Some(Act::Back), Some(Act::Forward));
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::Write(text) => self.draft = text,
            Act::Send => self.sent += 1,
            Act::Back | Act::Forward => {
                let step = (act == Act::Back, self.draft.clone());
                self.travelled.push(step);
            }
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        self.was_revealed |= ui.has_gone();
        let theme = usual(false);
        let at = |_, _| Point::new(20.0, 20.0);
        button(ui, &theme, Kind::Plain, &Id::Send, at);
        let field = Field {
            text: &mut self.draft.clone(),
            rect: Rect::new(20.0, 80.0, ui.window().width() - 100.0, 140.0),
            style: theme.words(theme.ink),
            marks: (theme.primary.tint, theme.primary.ink),
            lines: !self.is_line,
            is_short: false,
        };
        ui.edit(&Id::Draft, field);
    }
}

fn page<D: Driver<Form>>() -> D {
    let mut page = D::open((400.0, 200.0), Watched::new(Form::default()));
    arrive(&mut page);
    page
}

fn form(page: &impl Driver<Form>) -> &Form {
    &page.app().app
}

/// The backend tells of a field, with the text in it, and the toolkit doesn't, also where the field is a region: in
/// the frame it moves too, when what the toolkit would tell of it changes.
fn a_field_with_keys_of_its_own_is_told_by_the_backend_alone<D: Driver<Form>>() {
    let form = Form {
        draft: "in one".to_owned(),
        has_keys: true,
        ..Form::default()
    };
    let mut page = D::open((400.0, 200.0), Watched::new(form));
    page.rest();
    let draft = native_interface::node_id(&Id::Draft);
    for width in [400.0, 360.0] {
        page.resize((width, 200.0));
        page.frame();
        let value = page.told(|heard| heard.nodes.get(&draft).and_then(|it| it.value.clone()));
        assert_eq!(value.as_deref(), Some("in one"), "at {width}");
    }
}

/// As in a browser: what is typed, what is composed, and a key that moves the caret. A key that moves it nowhere, and the
/// pointer, which is in the field already, don't.
fn what_moves_the_caret_brings_the_field_into_view<D: Driver<Form>>() {
    let mut page: D = page();
    page.click(Point::new(100.0, 90.0));
    for _ in 0..3 {
        page.frame();
    }
    let mut then = |does: &dyn Fn(&mut D)| {
        page.app_mut().app.was_revealed = false;
        does(&mut page);
        for _ in 0..3 {
            page.frame();
        }
        form(&page).was_revealed
    };
    let press = |key| move |page: &mut D| page.press(key, Modifiers::NONE);
    assert!(then(&|page| page.text("ab")), "a letter");
    assert!(then(&press(Key::Left)));
    assert!(then(&press(Key::Home)));
    assert!(!then(&press(Key::Left)), "it is at the start");
    assert!(then(&press(Key::End)));
    assert!(
        !then(&|page| page.click(Point::new(24.0, 90.0))),
        "the pointer"
    );
    assert!(then(&press(Key::End)));
    assert!(then(&|page| page.compose("c")), "not typed yet");
}

fn a_held_key_presses_a_button_once<D: Driver<Form>>() {
    for held in [Key::Enter, Key::Space] {
        let mut page: D = page();
        page.tab(false);
        page.frame();
        for _ in 0..5 {
            page.key(held, Modifiers::NONE, true);
            page.frame();
        }
        assert_eq!(form(&page).sent, 1, "{held:?}");
        page.key(held, Modifiers::NONE, false);
        page.frame();
        page.press(held, Modifiers::NONE);
        assert_eq!(form(&page).sent, 2, "{held:?}, pressed again");
    }
}

fn typing_goes_on_after_escape_and_a_click_takes_the_focus<D: Driver<Form>>() {
    let mut page: D = page();
    page.text("one");
    page.frame();
    page.press(Key::Escape, Modifiers::NONE);
    page.text(" two");
    page.frame();
    let mut places = page.app().places();
    let button = places.find(|(id, ..)| **id == Id::Send).unwrap().1;
    drop(places);
    page.click(button.center());
    assert_eq!(form(&page).sent, 1);
    assert_eq!(page.app().focus(), Some(&Id::Send));
    page.text(" three");
    page.frame();
    assert_eq!(form(&page).draft, "one two");
    page.press(Key::Enter, Modifiers::NONE);
    assert_eq!(form(&page).sent, 2, "the button has the focus");
}

fn escape_on_a_button_leaves_the_focus_there<D: Driver<Form>>() {
    let mut page: D = page();
    page.tab(false);
    page.frame();
    page.press(Key::Escape, Modifiers::NONE);
    page.press(Key::Enter, Modifiers::NONE);
    assert_eq!(form(&page).sent, 1);
}

fn a_drag_that_starts_on_a_link_shows_no_ring<D: Driver<Window>>() {
    let mut transcript = reading::transcript();
    let message = transcript.add(Speaker::Answer);
    transcript.push(message, "See [the carrier agreement](/doc/1) for it.");
    let mut reading: D = reading::open((500.0, 200.0), transcript);
    let ringed = |reading: &D| {
        let mut marks = reading.app().marks().iter();
        marks.any(|mark| matches!(mark, Mark::Edge(_, width, ..) if *width > 1.5))
    };
    let at = reading::painted(&reading).find("carrier agr|eement");
    reading.point(at);
    reading.button(at, false, true);
    reading.frame();
    reading.point(at.moved(60.0, 0.0));
    reading::frames(&mut reading, 2);
    assert!(!ringed(&reading), "while it is dragged");
    reading.button(at.moved(60.0, 0.0), false, false);
    reading::frames(&mut reading, 2);
    assert!(!ringed(&reading), "afterwards");
    reading.click(Point::new(400.0, 150.0));
    for _ in 0..2 {
        reading.tab(false);
        reading.frame();
    }
    assert!(ringed(&reading), "Tab shows where the keyboard is");
}

fn enter_sends_a_draft_and_shift_with_it_starts_a_line<D: Driver<Form>>() {
    let mut page: D = page();
    let enter = |page: &mut D, modifiers: Modifiers| {
        for pressed in [true, true, false] {
            page.key(Key::Enter, modifiers, pressed);
            page.frame();
        }
    };
    page.text("one");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    enter(&mut page, shift);
    page.frame();
    let draft = form(&page).draft.clone();
    assert!(draft.starts_with("one\n"), "{draft:?}");
    assert_eq!(form(&page).sent, 0);
    for modifiers in [Modifiers::NONE, D::COMMAND] {
        enter(&mut page, modifiers);
    }
    assert_eq!(form(&page).draft, draft, "only Shift starts a line");
    assert_eq!(form(&page).sent, 2, "once for each, however long it's held");
}

fn the_click_that_goes_to_a_field_puts_the_caret_there<D: Driver<Form>>() {
    let mut page: D = page();
    page.text("one two");
    page.frame();
    page.tab(false);
    page.frame();
    assert_eq!(page.app().focus(), Some(&Id::Send));
    page.click(Point::new(24.0, 96.0));
    assert_eq!(page.app().focus(), Some(&Id::Draft));
    page.text("in ");
    page.frame();
    assert_eq!(form(&page).draft, "in one two");
    page.press(Key::End, Modifiers::NONE);
    page.text(" out");
    page.frame();
    assert_eq!(form(&page).draft, "in one two out");
}

fn tab_selects_the_one_line_it_comes_to_and_nothing_of_several<D: Driver<Form>>() {
    for (is_line, then) in [(true, "new"), (false, "one twonew")] {
        let form_of = Form {
            draft: "one two".to_owned(),
            is_line,
            ..Form::default()
        };
        let mut page = D::open((400.0, 200.0), Watched::new(form_of));
        page.rest();
        arrive(&mut page);
        page.tab(false);
        page.frame();
        // What is typed in the same frame as the Tab that comes to it is as good.
        page.tab(true);
        page.text("n");
        page.frame();
        page.text("ew");
        page.frame();
        page.rest();
        assert_eq!(form(&page).draft, then, "one line: {is_line}");
    }
}

/// A page that names a control twice is wrong, and the contract says so. A person isn't caught by it all the same.
#[test]
fn tab_goes_past_a_control_that_was_added_twice() {
    let mut page: Page<'_, char, ()> = Page::default();
    for id in ['a', 'b', 'a', 'c'] {
        page.add(id, Control::button("One", ()));
    }
    for (back, way) in [(false, "abca"), (true, "acba")] {
        let mut at = 'a';
        for next in way.chars().skip(1) {
            at = page.next(&at, back).unwrap();
            assert_eq!(at, next, "back: {back}");
        }
    }
}

fn the_systems_ways_back_and_forward_work_in_a_field_once_it_has_what_was_typed<D: Driver<Form>>() {
    for by_key in [true, false] {
        for back in [true, false] {
            let mut page: D = page();
            page.text("half a thought");
            page.travel(back, by_key);
            page.frame();
            page.rest();
            let step = (back, "half a thought".to_owned());
            assert_eq!(form(&page).travelled, [step], "by a key: {by_key}");
            // The key was no word's for the field, whose caret stays.
            page.text("s");
            page.frame();
            page.rest();
            assert_eq!(form(&page).draft, "half a thoughts", "by a key: {by_key}");
        }
    }
}
