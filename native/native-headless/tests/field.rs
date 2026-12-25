//! What the headless backend's field does with what a program changes, and where it scrolls.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_headless::Window;
use native_toolkit::contract::{Driver as _, Form, Ink, Keys, Out, Watched};
use native_toolkit::{Point, Rect};

/// Where the form has its field.
const FIELD: Rect = Rect::new(10.0, 60.0, 300.0, 160.0);

fn form() -> Window<Form> {
    Window::open((400.0, 300.0), Watched::new(Form::default()))
}

fn draft(window: &Window<Form>) -> &str {
    &window.app().app.draft
}

#[test]
fn letters_the_caret_and_the_selection_are_painted_inside_it() {
    let mut window = form();
    for _ in 0..20 {
        window.text("a line\n");
    }
    window.frame();
    let inside = |window: &Window<Form>| -> Vec<Out> {
        let mut screen = window.screen();
        screen.retain(|out| out.clip.top > 1.0);
        screen
    };
    let caret = |outs: &[Out]| match outs[0].what {
        Ink::Fill(rect, _) => rect,
        _ => panic!("no caret"),
    };
    let first = |outs: &[Out]| {
        let mut baselines = outs.iter().filter_map(|out| match &out.what {
            Ink::Letters(letters) => letters.all.first().map(|(_, at)| at.y),
            _ => None,
        });
        baselines.next().unwrap()
    };
    let at_end = inside(&window);
    assert!(caret(&at_end).top > FIELD.top && caret(&at_end).bottom < FIELD.bottom);
    let low = FIELD.bottom - caret(&at_end).bottom;
    assert!(
        low < 20.0,
        "it has scrolled to the caret, {low} from its end"
    );
    let is_letters = |it: &&Out| matches!(it.what, Ink::Letters(_));
    let lines = at_end.iter().filter(is_letters).count();
    assert!((3..12).contains(&lines), "{lines} of 20 lines come out");
    let (key, modifiers) = Keys::of(Window::<Form>::MAC).start;
    window.press(key, modifiers);
    let at_start = inside(&window);
    let high = caret(&at_start).top - FIELD.top;
    assert!(
        first(&at_start) > FIELD.top && high < 20.0,
        "and back, {high}"
    );
    window.drag(Point::new(20.0, 75.0), Point::new(200.0, 120.0));
    let selected = inside(&window);
    let fills = selected
        .iter()
        .filter(|it| matches!(it.what, Ink::Fill(..)));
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
