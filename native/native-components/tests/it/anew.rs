//! What a person does several times within one frame acts each time on the page that the one before left, and the program is
//! asked for that page once each time.

use native_contract::{Driver, Watched, go_to};
use native_egui::testing::Shown as _;
use native_frame::{App, Effect};
use native_interface::{Control, Key, Kind, Modifiers};
use native_surface::{Backend, Color, Family, Field, Generic, Point, Rect, Style, Weight};
use native_view::{Page, Ui};
use std::cell::Cell;

on_each_backend!(
    each_press_of_a_frame_acts_on_the_page_that_the_one_before_left,
    a_press_on_what_the_one_before_took_away_does_nothing,
    a_press_finds_what_the_landing_before_it_changed,
    a_click_acts_on_what_the_one_before_made_of_its_control,
    each_thing_that_is_done_has_the_program_asked_for_its_page_once_more,
    what_is_written_sends_the_focus_on_and_what_that_sends_is_done_in_the_same_frame,
);

const COUNT: u8 = 1;
const OTHER: u8 = 2;
const LAST: u8 = 3;
const FIELD: u8 = 4;

const HIGH: f32 = 40.0;

const INK: Style = Style {
    size: 15.0,
    line: 22.0,
    color: Color::new(0, 0, 0),
    family: Family::Generic(Generic::SansSerif),
    weight: Weight::NORMAL,
    italic: false,
    underline: false,
    strikethrough: false,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    /// Counts on from this, which is what the page said.
    From(usize),
    Other(usize),
    Landed,
    /// Something was written, for which the focus goes to the button that sends something as it lands there.
    Wrote,
}

/// Three buttons, each of which sends how far it is counted.
#[derive(Default)]
struct Counting {
    count: usize,
    /// How far it counts until the first button is gone.
    until: Option<usize>,
    /// Whether there is a field too.
    has_field: bool,
    ran: Vec<Command>,
    asked: Vec<Effect<u8>>,
    pages: Cell<usize>,
}

impl App for Counting {
    type Id = u8;
    type Command = Command;

    fn page(&self) -> Page<'_, u8, Command> {
        self.pages.set(self.pages.get() + 1);
        let mut page = Page::default();
        if self.until.is_none_or(|until| self.count < until) {
            page.add(COUNT, Control::button("Count", Command::From(self.count)));
        }
        page.add(OTHER, Control::button("Other", Command::Other(self.count)));
        page.add(LAST, Control::button("Last", Command::Other(self.count)));
        if self.has_field {
            page.add(FIELD, Control::new("Field", Kind::Lines));
        }
        page.write = Some(|_, _| Some(Command::Wrote));
        page.on_focus = Some(|id, _| (*id == OTHER).then_some(Command::Landed));
        page.fallback = Some(|_| vec![LAST]);
        page
    }

    fn run(&mut self, command: Command, _backend: &mut dyn Backend) {
        self.ran.push(command);
        if command == Command::Wrote {
            self.asked.push(Effect::Focus(OTHER));
        }
        self.count += 1;
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let is_there = self.until.is_none_or(|until| self.count < until);
        for id in [COUNT, OTHER, LAST] {
            if id != COUNT || is_there {
                let rect = Rect::sized(Point::new(0.0, top(id)), 100.0, HIGH);
                ui.place(&id, rect);
            }
        }
        if self.has_field {
            let field = Field {
                text: &mut String::new(),
                rect: Rect::sized(Point::new(0.0, top(FIELD)), 100.0, HIGH),
                style: INK,
                marks: (INK.color, INK.color),
                lines: true,
                is_short: false,
            };
            ui.edit(&FIELD, field);
        }
    }

    fn events(&mut self) -> Vec<Effect<u8>> {
        std::mem::take(&mut self.asked)
    }
}

fn top(id: u8) -> f32 {
    f32::from(id) * HIGH
}

/// With the focus on this button, and nothing done yet.
fn on<D: Driver<Counting>>(id: u8, app: Counting) -> D {
    let mut window = D::open((300.0, 400.0), Watched::new(app));
    window.frame();
    go_to(&mut window, &id);
    window.rest();
    let app = &mut window.app_mut().app;
    (app.count, app.ran) = (0, Vec::new());
    window.frame();
    window
}

/// Enter goes down and up, with no frame shown.
fn enter<D: Driver<Counting>>(window: &mut D) {
    for is_down in [true, false] {
        window.key(Key::Enter, Modifiers::NONE, is_down);
    }
}

fn each_press_of_a_frame_acts_on_the_page_that_the_one_before_left<D: Driver<Counting>>() {
    let mut window: D = on(COUNT, Counting::default());
    for _ in 0..3 {
        enter(&mut window);
    }
    window.frame();
    let counted = [0, 1, 2].map(Command::From);
    assert_eq!(window.app().app.ran, counted);
}

/// Nor does it go to what the focus fell to, which nobody has seen there yet.
fn a_press_on_what_the_one_before_took_away_does_nothing<D: Driver<Counting>>() {
    let app = Counting {
        until: Some(2),
        ..Counting::default()
    };
    let mut window: D = on(COUNT, app);
    for _ in 0..3 {
        enter(&mut window);
    }
    window.frame();
    let counted = [0, 1].map(Command::From);
    assert_eq!(window.app().app.ran, counted);
    assert_eq!(window.app().focus(), Some(&LAST));
}

fn a_press_finds_what_the_landing_before_it_changed<D: Driver<Counting>>() {
    let mut window: D = on(COUNT, Counting::default());
    window.tab(false);
    enter(&mut window);
    window.frame();
    assert_eq!(window.app().app.ran, [Command::Landed, Command::Other(1)]);
}

fn a_click_acts_on_what_the_one_before_made_of_its_control<D: Driver<Counting>>() {
    let mut window: D = on(COUNT, Counting::default());
    for id in [COUNT, LAST] {
        let at = Point::new(50.0, top(id) + HIGH / 2.0);
        window.point(at);
        for is_down in [true, false] {
            window.button(at, false, is_down);
        }
    }
    window.frame();
    assert_eq!(window.app().app.ran, [Command::From(0), Command::Other(1)]);
}

/// What is written is told once the page was shown, and its answer may move the focus as any command may.
fn what_is_written_sends_the_focus_on_and_what_that_sends_is_done_in_the_same_frame<
    D: Driver<Counting>,
>() {
    let app = Counting {
        has_field: true,
        ..Counting::default()
    };
    let mut window: D = on(FIELD, app);
    window.text("x");
    window.frame();
    assert_eq!(window.app().app.ran, [Command::Wrote, Command::Landed]);
    window.frame();
    assert_eq!(window.app().focus(), Some(&OTHER));
}

/// A page may cost much to say, so a frame with nothing done asks for it twice and no more: for what a person does, and for what
/// is told of what was shown. In a window without the contract's own eyes, which look at the page too.
#[test]
fn a_frame_in_which_nothing_is_done_asks_for_the_page_twice() {
    let mut window = native_egui::testing::open((300.0, 400.0), Counting::default());
    window.run_steps(3);
    for _ in 0..3 {
        window.app().pages.set(0);
        window.step();
        assert_eq!(window.app().pages.get(), 2);
    }
}

fn each_thing_that_is_done_has_the_program_asked_for_its_page_once_more<D: Driver<Counting>>() {
    let mut window: D = on(COUNT, Counting::default());
    let mut pages = |presses: usize| {
        window.app_mut().app.pages.set(0);
        for _ in 0..presses {
            enter(&mut window);
        }
        window.frame();
        window.app().app.pages.get()
    };
    let quiet = pages(0);
    assert_eq!([pages(1), pages(3)], [quiet + 1, quiet + 3]);
}
