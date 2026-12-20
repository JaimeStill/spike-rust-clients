//! What our own field does with what the toolkit has no word for, and where it paints.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_own::{Paint, Window};
use native_toolkit::contract::{Driver as _, Form, Watched};
use native_toolkit::router::{Key, Modifiers};
use native_toolkit::{Point, Rect};

/// Where the form has its field.
const FIELD: Rect = Rect::new(10.0, 60.0, 300.0, 160.0);
const CONTROL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};

fn form() -> Window<Form> {
    Window::open((400.0, 300.0), Watched::new(Form::default()))
}

fn draft(window: &Window<Form>) -> &str {
    &window.app().app.draft
}

#[test]
fn it_erases_letters_words_and_what_is_selected() {
    let mut window = form();
    window.text("one two three");
    window.erase(true, false);
    window.frame();
    assert_eq!(draft(&window), "one two thre");
    window.erase(true, true);
    window.frame();
    assert_eq!(draft(&window), "one two ");
    window.press(Key::Home, CONTROL);
    window.erase(false, false);
    window.frame();
    assert_eq!(draft(&window), "ne two ");
    window.press(Key::Char('a'), CONTROL);
    window.press(Key::Char('x'), CONTROL);
    assert_eq!((draft(&window), window.copied()), ("", Some("ne two ")));
}

#[test]
fn letters_the_caret_and_the_selection_are_painted_inside_it() {
    let mut window = form();
    for _ in 0..20 {
        window.text("a line\n");
    }
    window.frame();
    let clip = |paint: &Paint| matches!(paint, Paint::Clip(rect) if rect.top > 1.0);
    let inside = |window: &Window<Form>| {
        let painted = window.painted();
        let start = painted.iter().position(clip).unwrap();
        painted[start + 1..].to_vec()
    };
    let caret = |paints: &[Paint]| match paints[0] {
        Paint::Fill(rect, ..) => rect,
        _ => panic!("no caret"),
    };
    let first = |paints: &[Paint]| {
        let mut baselines = paints.iter().filter_map(|paint| match paint {
            Paint::Glyphs(.., glyphs) => glyphs.first().map(|(_, at)| at.y),
            _ => None,
        });
        baselines.next().unwrap()
    };
    let at_end = inside(&window);
    assert!(caret(&at_end).top > FIELD.top && caret(&at_end).bottom < FIELD.bottom);
    assert!(first(&at_end) < FIELD.top, "it has scrolled to the caret");
    window.press(Key::Home, CONTROL);
    let at_start = inside(&window);
    assert!(first(&at_start) > FIELD.top, "and back");
    window.drag(Point::new(20.0, 75.0), Point::new(200.0, 120.0));
    let selected = inside(&window);
    let fills = selected.iter().filter(|it| matches!(it, Paint::Fill(..)));
    assert_eq!(fills.count(), 4, "three lines and the caret");
}

#[test]
fn what_the_program_changes_is_what_is_shown() {
    let mut window = form();
    window.text("one");
    window.frame();
    window.app_mut().app.draft = "another".to_owned();
    window.frame();
    window.text("!");
    window.frame();
    assert_eq!(draft(&window), "another!");
}
