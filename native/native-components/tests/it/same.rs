//! That what a person or a tool does is for the very control it was meant for, and not for another of the same name that has
//! taken its place since, in a region of a new generation.

use crate::reading::usual;
use native_components::{Kind, button};
use native_contract::{Driver, Watched};
use native_frame::App;
use native_interface::aria::{Action, Role};
use native_interface::{Control, node_id};
use native_surface::{Backend, Point};
use native_view::{Page, Ui};

on_each_backend!(
    a_click_ends_on_the_control_that_it_began_on,
    a_press_on_what_has_gone_is_not_for_what_nobody_was_shown,
    a_tool_acts_on_what_it_was_told_of,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    View,
    In,
    Out,
}

/// A button in a view, which is another in each generation, and one outside of it.
struct Views {
    generation: u64,
    has_button: bool,
    /// Which were pressed, and of which generation.
    did: Vec<(Id, u64)>,
}

impl App for Views {
    type Id = Id;
    type Command = (Id, u64);

    fn page(&self) -> Page<'_, Id, (Id, u64)> {
        let mut page = Page::default();
        page.open(Id::View, Control::inert("View", Role::Main), Vec::new());
        page.generation(Id::View, self.generation);
        if self.has_button {
            page.add(Id::In, Control::button("Send", (Id::In, self.generation)));
        }
        page.close();
        page.add(Id::Out, Control::button("Out", (Id::Out, self.generation)));
        page
    }

    fn run(&mut self, pressed: (Id, u64), _backend: &mut dyn Backend) {
        self.did.push(pressed);
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        for (id, top) in [(Id::In, 20.0), (Id::Out, 100.0)] {
            if id == Id::Out || self.has_button {
                button(ui, &usual(false), Kind::Plain, &id, |_, _| {
                    Point::new(20.0, top)
                });
            }
        }
    }
}

const PLACES: [(Id, Point); 2] = [
    (Id::In, Point { x: 30.0, y: 30.0 }),
    (Id::Out, Point { x: 30.0, y: 110.0 }),
];

fn open<D: Driver<Views>>() -> D {
    let app = Views {
        generation: 0,
        has_button: true,
        did: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(app));
    window.frame();
    window.rest();
    window
}

fn half<D: Driver<Views>>(window: &mut D, at: Point, is_finger: bool, is_down: bool) {
    if is_finger {
        window.finger(at, is_down);
    } else {
        window.point(at);
        window.button(at, false, is_down);
    }
}

fn a_click_ends_on_the_control_that_it_began_on<D: Driver<Views>>() {
    for is_finger in [false, true] {
        for (id, at) in PLACES {
            for is_new in [false, true] {
                for frames in 0..3 {
                    let mut window: D = open();
                    half(&mut window, at, is_finger, true);
                    window.frame();
                    window.app_mut().app.generation += u64::from(is_new);
                    for _ in 0..frames {
                        window.frame();
                    }
                    half(&mut window, at, is_finger, false);
                    window.frame();
                    let case = format!("{id:?}, new: {is_new}, {frames}, finger: {is_finger}");
                    let is_done = id == Id::Out || !is_new;
                    let done = std::mem::take(&mut window.app_mut().app.did);
                    let due = is_done.then_some((id, u64::from(is_new)));
                    assert_eq!(done, Vec::from_iter(due), "{case}");
                    // The next click is for what is there now.
                    for is_down in [true, false] {
                        half(&mut window, at, is_finger, is_down);
                        window.frame();
                    }
                    let done = &window.app().app.did;
                    assert_eq!(*done, [(id, u64::from(is_new))], "{case}: the next");
                }
            }
        }
    }
}

fn a_press_on_what_has_gone_is_not_for_what_nobody_was_shown<D: Driver<Views>>() {
    for (id, at) in PLACES {
        let mut window: D = open();
        window.app_mut().app.generation += 1;
        half(&mut window, at, false, true);
        half(&mut window, at, false, false);
        window.frame();
        let due = (id == Id::Out).then_some((id, 1));
        assert_eq!(window.app().app.did, Vec::from_iter(due), "{id:?}");
    }
}

fn a_tool_acts_on_what_it_was_told_of<D: Driver<Views>>() {
    for (id, _) in PLACES {
        // Whether another took its place, or it went and came back, before the tool was told of either.
        for is_gone in [false, true] {
            let mut window: D = open();
            window.ask(Action::Click, node_id(&id));
            window.frame();
            assert_eq!(window.app().app.did, [(id, 0)], "{id:?}: as it was told");
            window.app_mut().app.did.clear();
            if is_gone {
                window.app_mut().app.has_button = false;
                window.frame();
                window.app_mut().app.has_button = true;
            } else {
                window.app_mut().app.generation = 1;
            }
            let now = window.app().app.generation;
            window.ask(Action::Click, node_id(&id));
            window.frame();
            let due = (id == Id::Out).then_some((id, now));
            let done = std::mem::take(&mut window.app_mut().app.did);
            assert_eq!(done, Vec::from_iter(due), "{id:?}, gone: {is_gone}");
            // It is told of that by now.
            window.ask(Action::Click, node_id(&id));
            window.frame();
            assert_eq!(window.app().app.did, [(id, now)], "{id:?}: told");
        }
    }
}
