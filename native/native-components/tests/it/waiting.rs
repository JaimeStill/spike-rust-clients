//! The time that a test lets pass: the window's own frames come in it, when it asked for them, and no other.

use native_contract::{Driver, FRAME_TIME, Watched};
use native_frame::App;
use native_interface::Control;
use native_surface::{Backend, Input};
use native_view::{Page, Pressing, Ui};
use std::time::Duration;

on_each_backend!(
    a_frame_comes_when_it_was_asked_for,
    what_asks_for_none_gets_none,
    time_goes_on_all_the_same,
);

/// Shows from its first frame on for how long it has been open, and asks for a frame at a time after that.
struct Clock {
    /// When it wants to be shown, in seconds after its first frame.
    wants: Option<f64>,
    now: f64,
    /// When it was shown, since the test last looked.
    shown: Vec<f64>,
}

impl App for Clock {
    type Id = u8;
    type Command = ();

    fn begin(&mut self, input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {
        self.now = input.time;
    }

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.add(1, Control::button("Wait", ()));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        self.shown.push(self.now);
        // To the millisecond, which is less than any frame takes.
        if let Some(left) = self.wants.map(|it| it - self.now).filter(|it| *it > 0.001) {
            ui.backend.wake_after(Duration::from_secs_f64(left));
        }
    }
}

/// One that rests, and wants a frame this many seconds from now, if any.
fn open<D: Driver<Clock>>(wants: Option<f64>) -> (D, f64) {
    let clock = Clock {
        wants: None,
        now: 0.0,
        shown: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(clock));
    window.frame();
    window.rest();
    let clock = &mut window.app_mut().app;
    let now = clock.now;
    clock.wants = wants.map(|it| now + it);
    clock.shown.clear();
    (window, now)
}

fn a_frame_comes_when_it_was_asked_for<D: Driver<Clock>>() {
    let (mut window, opened) = open::<D>(Some(0.3));
    window.pass(Duration::from_millis(250));
    assert_eq!(window.app().app.shown.len(), 1, "the one for what was done");
    window.pass(Duration::from_millis(250));
    let shown = &window.app().app.shown;
    let last = shown.last().map_or(0.0, |it| it - opened);
    assert!((last - 0.3).abs() < 0.001, "it came after {last} s");
    assert_eq!(shown.len(), 3, "and one for each time that passed");
}

fn what_asks_for_none_gets_none<D: Driver<Clock>>() {
    let (mut window, _) = open::<D>(None);
    window.pass(Duration::from_secs(1));
    assert_eq!(window.app().app.shown.len(), 1, "the one for what was done");
}

fn time_goes_on_all_the_same<D: Driver<Clock>>() {
    let (mut window, opened) = open::<D>(None);
    window.pass(Duration::from_secs(1));
    window.frame();
    let last = window.app().app.now - opened;
    let due = 1.0 + 2.0 * FRAME_TIME.as_secs_f64();
    assert!((last - due).abs() < 0.001, "{last} s, not {due}");
}
