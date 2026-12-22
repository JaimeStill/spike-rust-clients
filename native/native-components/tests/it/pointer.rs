//! What a press lands on: what is on top, and of what that is in, what can be dragged and scrolled.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{Transcript, Window, fingers, open, painted, shown, usual};
use native_components::{Kind, LinkKey, button};
use native_markdown::{Command, Speaker};
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(
    a_tap_opens_a_link_and_a_finger_that_moves_scrolls,
    a_click_may_tremble_and_a_drag_on_a_link_selects,
    the_second_of_two_clicks_selects_and_opens_nothing,
    what_covers_a_conversation_takes_the_press_the_drag_and_the_wheel,
);

fn written() -> Transcript {
    let mut transcript = reading::transcript();
    for _ in 0..3 {
        let message = transcript.add(Speaker::Answer);
        transcript.push(message, reading::ANSWER);
    }
    // So that a link stands in the middle of the view.
    let message = transcript.add(Speaker::Answer);
    transcript.push(message, &"More.\n\n".repeat(6));
    transcript
}

const SIZE: (f32, f32) = (820.0, 500.0);

fn a_tap_opens_a_link_and_a_finger_that_moves_scrolls<D: Driver<Window>>() {
    let mut reading: D = open(SIZE, written());
    let at = painted(&reading).find("carrier agr|eement for");
    for is_down in [true, false] {
        reading.finger(at, is_down);
        reading.frame();
    }
    assert_eq!(shown(&reading).opened, ["/doc/carrier"]);
    reading.finger(at, true);
    reading.frame();
    reading.point(at.moved(0.0, 60.0));
    reading.frame();
    let now = painted(&reading).find("carrier agr|eement for");
    assert!((now.y - at.y - 60.0).abs() < 1.0, "{now:?}, from {at:?}");
    reading.finger(at.moved(0.0, 60.0), false);
    reading.frame();
    assert_eq!(shown(&reading).opened.len(), 1);
    assert_eq!(shown(&reading).transcript.selected(), None);
}

fn a_click_may_tremble_and_a_drag_on_a_link_selects<D: Driver<Window>>() {
    let mut reading: D = open(SIZE, written());
    let at = painted(&reading).find("carrier agr|eement for");
    reading.drag(at, at.moved(3.0, 1.0));
    assert_eq!(shown(&reading).opened.len(), 1);
    assert_eq!(shown(&reading).transcript.selected(), None);
    // Further, and still on the link.
    reading.drag(at.moved(-40.0, 0.0), at);
    assert_eq!(shown(&reading).opened.len(), 1);
    assert!(shown(&reading).transcript.selected().is_some());
}

fn the_second_of_two_clicks_selects_and_opens_nothing<D: Driver<Window>>() {
    let mut reading: D = open(SIZE, written());
    let at = painted(&reading).find("carrier agr|eement for");
    reading.click(at);
    reading.click(at);
    assert_eq!(shown(&reading).opened.len(), 1);
    let selected = shown(&reading).transcript.selected();
    assert_eq!(selected.as_deref(), Some("agreement"));
}

/// A conversation with a button on it, over a link.
struct Covered {
    window: Window,
    at: Point,
    pressed: usize,
}

/// No link of the conversation has this name.
const OVER: reading::Id = reading::Id::Link(LinkKey {
    message: 999,
    source: 0,
});

impl App for Covered {
    type Id = reading::Id;
    type Command = Command;

    fn page(&self) -> Page<'_, reading::Id, Command> {
        let mut page = self.window.page();
        page.add(OVER, Control::button("Over", Command::SelectAll));
        page
    }

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        match command {
            Command::SelectAll => self.pressed += 1,
            command => self.window.run(command, backend),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, reading::Id>) {
        self.window.show(ui);
        let theme = usual(false);
        let corner = |width: f32, height: f32| self.at.moved(-width / 2.0, -height / 2.0);
        button(ui, &theme, Kind::Primary, &OVER, corner);
    }
}

fn what_covers_a_conversation_takes_the_press_the_drag_and_the_wheel<D: Driver<Covered>>() {
    let open = |at| {
        let window = Window {
            transcript: written(),
            theme: usual(false),
            opened: Vec::new(),
            asked: Vec::new(),
        };
        let pressed = 0;
        let mut page = D::open(
            SIZE,
            Watched::new(Covered {
                window,
                at,
                pressed,
            }),
        );
        for _ in 0..3 {
            page.frame();
        }
        page
    };
    let links = |page: &D| -> Vec<Rect> {
        let places = page.app().places().filter(|(id, ..)| **id != OVER);
        let links = places.filter(|(id, ..)| matches!(id, reading::Id::Link(_)));
        links.map(|(_, rect, _)| rect).collect()
    };
    let aside = Point::new(700.0, 20.0);
    let link = links(&open(aside))[0];
    let at = link.center();
    let mut page = open(at);
    let before = links(&page);
    assert_eq!(before[0], link);

    page.click(at);
    assert_eq!(
        (page.app().app.pressed, &page.app().app.window.opened[..]),
        (1, &[][..])
    );
    page.drag(at, at.moved(0.0, -60.0));
    assert_eq!(page.app().app.pressed, 1, "it left the button");
    assert_eq!(page.app().app.window.transcript.selected(), None);
    page.point(at);
    page.wheel(fingers(40.0));
    page.frame();
    page.finger(at, true);
    page.frame();
    page.point(at.moved(0.0, 60.0));
    page.frame();
    page.finger(at.moved(0.0, 60.0), false);
    page.frame();
    assert_eq!(links(&page), before, "nothing has scrolled");

    // Beside the button all of it goes on.
    page.point(at.moved(0.0, -80.0));
    page.wheel(fingers(40.0));
    page.frame();
    assert!((links(&page)[0].top - before[0].top - 40.0).abs() < 1.0);
}
