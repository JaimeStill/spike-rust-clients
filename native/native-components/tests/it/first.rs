//! Where the focus is as a window opens, before a person has done anything: on the first control, unmarked, as a browser has it
//! on nothing. What they do first shows them where it is.

use crate::reading::usual;
use native_components::{Kind as Look, button, field, field_height};
use native_contract::{Driver, Watched};
use native_frame::{App, Effect};
use native_interface::aria::{Action, NodeId, ROOT, Role};
use native_interface::{Control, Key, Kind, Modifiers, Stop, node_id};
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    the_first_tab_marks_the_first_control_and_stays,
    the_first_enter_or_space_marks_the_first_control_and_presses_nothing,
    a_field_that_the_program_opens_on_takes_what_is_typed_and_enter_at_once,
    what_is_typed_first_goes_into_a_field_that_the_window_opened_on,
    a_click_or_a_tool_acts_at_once,
    the_first_tab_goes_on_from_a_heading,
);

const PRESS: u8 = 0;
const FIELD: u8 = 1;
const HEADING: u8 = 2;

/// A button and a field, or the field alone.
#[derive(Default)]
struct Opens {
    /// Where the program sends the focus as it opens, if it does.
    on: Option<u8>,
    has_no_button: bool,
    /// Whether a heading stands there, to which the focus falls.
    has_heading: bool,
    text: String,
    pressed: usize,
    submitted: usize,
    /// Which control was marked in the last frame.
    marked: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Press,
    Submit,
    Write(String),
}

impl App for Opens {
    type Id = u8;
    type Command = Act;

    fn page(&self) -> Page<'_, u8, Act> {
        let mut page = Page::default();
        if !self.has_no_button {
            page.add(PRESS, Control::button("Press", Act::Press));
        }
        if self.has_heading {
            let heading = Control::inert("Here", Role::Heading);
            let stop = Stop::Program;
            page.add(HEADING, Control { stop, ..heading });
        }
        let submit = Act::Submit;
        page.add(FIELD, Control::new("Name", Kind::Field { submit }));
        page.write = Some(|_, text| Some(Act::Write(text)));
        page.fallback = Some(|_| vec![HEADING]);
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::Press => self.pressed += 1,
            Act::Submit => self.submitted += 1,
            Act::Write(text) => self.text = text,
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        if !self.has_no_button {
            let at = |_, _| Point::new(20.0, 20.0);
            button(ui, &theme, Look::Plain, &PRESS, at);
        }
        if self.has_heading {
            ui.place(&HEADING, Rect::new(20.0, 20.0, 220.0, 60.0));
        }
        let place = Rect::new(20.0, 80.0, 220.0, 80.0 + field_height(&theme, 1, false));
        field(ui, &theme, &FIELD, place, (&self.text, None));
        self.marked = [PRESS, FIELD].into_iter().find(|id| ui.is_marked(id));
    }

    fn events(&mut self) -> Vec<Effect<u8>> {
        self.on.take().map(Effect::Focus).into_iter().collect()
    }
}

/// Where a tool is told that the focus is.
fn told<D: Driver<Opens>>(window: &D) -> Option<NodeId> {
    window.told(|heard| heard.focus)
}

/// Opens it, and shows it for a while with nobody there, or for one frame.
fn open<D: Driver<Opens>>(app: Opens, is_at_rest: bool) -> D {
    let mut window = D::open((300.0, 200.0), Watched::new(app));
    window.frame();
    if is_at_rest {
        window.rest();
    }
    assert_eq!(window.app().app.pressed, 0);
    window
}

fn the_first_tab_marks_the_first_control_and_stays<D: Driver<Opens>>() {
    for is_at_rest in [true, false] {
        let mut window: D = open(Opens::default(), is_at_rest);
        assert_eq!(window.app().app.marked, None);
        assert_eq!(told(&window), Some(ROOT), "as a browser's is on the page");
        for id in [PRESS, FIELD, PRESS] {
            window.tab(false);
            window.frame();
            assert_eq!(told(&window), Some(node_id(&id)));
            assert_eq!(window.app().focus(), Some(&id));
            assert_eq!(window.app().app.marked, Some(id));
        }
    }
    // Two in one frame go on to the second, and one back goes to the last, as in a browser.
    let mut window: D = open(Opens::default(), true);
    window.tab(false);
    window.tab(false);
    window.frame();
    assert_eq!(window.app().app.marked, Some(FIELD));
    let mut window: D = open(Opens::default(), true);
    window.tab(true);
    window.frame();
    assert_eq!(window.app().app.marked, Some(FIELD));
}

fn the_first_enter_or_space_marks_the_first_control_and_presses_nothing<D: Driver<Opens>>() {
    for key in [Key::Enter, Key::Space] {
        for is_at_rest in [true, false] {
            let mut window: D = open(Opens::default(), is_at_rest);
            // Held down and pressed again before a frame shows the mark, it is for nothing still.
            window.key(key, Modifiers::NONE, true);
            window.press(key, Modifiers::NONE);
            window.frame();
            window.rest();
            assert_eq!(window.app().app.pressed, 0, "{key:?}, {is_at_rest}");
            assert_eq!(window.app().app.marked, Some(PRESS), "{key:?}");
            window.press(key, Modifiers::NONE);
            window.rest();
            assert_eq!(window.app().app.pressed, 1, "{key:?}: seen");
        }
    }
}

fn a_field_that_the_program_opens_on_takes_what_is_typed_and_enter_at_once<D: Driver<Opens>>() {
    for has_no_button in [false, true] {
        for is_at_rest in [true, false] {
            let app = Opens {
                on: Some(FIELD),
                has_no_button,
                ..Opens::default()
            };
            let mut window: D = open(app, is_at_rest);
            let what = format!("alone: {has_no_button}, at rest: {is_at_rest}");
            assert_eq!(window.app().focus(), Some(&FIELD), "{what}");
            assert_eq!(told(&window), Some(node_id(&FIELD)), "{what}");
            window.text("a");
            window.frame();
            window.press(Key::Enter, Modifiers::NONE);
            window.rest();
            let app = &window.app().app;
            assert_eq!((&*app.text, app.submitted), ("a", 1), "{what}");
        }
        // Enter alone is for the field that the program chose.
        let app = Opens {
            on: Some(FIELD),
            has_no_button,
            ..Opens::default()
        };
        let mut window: D = open(app, true);
        window.press(Key::Enter, Modifiers::NONE);
        window.rest();
        assert_eq!(window.app().app.submitted, 1, "alone: {has_no_button}");
    }
}

fn what_is_typed_first_goes_into_a_field_that_the_window_opened_on<D: Driver<Opens>>() {
    let app = Opens {
        has_no_button: true,
        ..Opens::default()
    };
    let mut window: D = open(app, true);
    assert_eq!(told(&window), Some(ROOT));
    window.text("a");
    window.frame();
    assert_eq!(told(&window), Some(node_id(&FIELD)));
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    let app = &window.app().app;
    assert_eq!((&*app.text, app.submitted), ("a", 1));
}

fn a_click_or_a_tool_acts_at_once<D: Driver<Opens>>() {
    let mut window: D = open(Opens::default(), true);
    let mut places = window.app().places();
    let at = places.find(|it| *it.0 == PRESS).map(|it| it.1.center());
    drop(places);
    window.click(at.unwrap_or_else(|| panic!("no button")));
    window.rest();
    assert_eq!(told(&window), Some(node_id(&PRESS)));
    assert_eq!(window.app().app.pressed, 1);
    let mut window: D = open(Opens::default(), true);
    window.ask(Action::Click, node_id(&PRESS));
    window.frame();
    window.rest();
    assert_eq!(window.app().app.pressed, 1);
    assert_eq!(told(&window), Some(ROOT), "a tool's press moves no focus");
}

/// As where what a window opened on has loaded by the time that a person comes to it.
fn the_first_tab_goes_on_from_a_heading<D: Driver<Opens>>() {
    let mut window: D = open(Opens::default(), true);
    let app = &mut window.app_mut().app;
    (app.has_no_button, app.has_heading) = (true, true);
    window.frame();
    assert_eq!(window.app().focus(), Some(&HEADING));
    window.tab(false);
    window.frame();
    assert_eq!(window.app().app.marked, Some(FIELD));
}
