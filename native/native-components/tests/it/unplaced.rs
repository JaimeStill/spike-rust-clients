//! A control that the page has and the layout left out: a fault of the program's, which a person mustn't pay for.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::layout::{Measure, Part, Places, Room};
use native_components::{Kind, button, button_size};
use native_contract::{Driver, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Key, Modifiers};
use native_surface::{Backend, Job, Laid, Rect};
use native_view::{Page, Ui};
use std::rc::Rc;

on_each_backend!(
    a_control_that_is_drawn_nowhere_is_pressed_by_enter_unless_it_scrolls,
    a_control_that_a_layout_left_out_is_seen_reached_and_pressed_in_a_release,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Page,
    Approve,
    Deny,
}

/// Two buttons, of which the layout has only the first.
struct Card {
    /// Whether they are in what scrolls.
    scrolls: bool,
    /// Whether the layout is held to the page, as a release does it. Otherwise the second is drawn nowhere.
    is_held: bool,
    pressed: Vec<Id>,
    faults: Vec<String>,
}

struct Sizes<'a, 'u>(&'a mut Ui<'u, Id>);

impl Measure<Id> for Sizes<'_, '_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.0.backend.lay(job)
    }

    fn size(&mut self, id: &Id, _: Room) -> Option<(f32, f32)> {
        Some(button_size(self.0, &usual(false), id))
    }
}

impl App for Card {
    type Id = Id;
    type Command = Id;

    fn page(&self) -> Page<'_, Id, Id> {
        let mut page = Page::default();
        page.open(Id::Page, Control::inert("Page", Role::Main), Vec::new());
        if self.scrolls {
            page.scrolls("page");
        }
        page.add(Id::Approve, Control::button("Approve", Id::Approve));
        page.add(Id::Deny, Control::button("Deny", Id::Deny));
        page.close();
        page
    }

    fn run(&mut self, id: Id, _backend: &mut dyn Backend) {
        self.pressed.push(id);
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        ui.place(&Id::Page, ui.window());
        let page: &[Id] = match self.is_held {
            true => &[Id::Approve, Id::Deny],
            false => &[],
        };
        let parts = Part::row().with([Part::named(Id::Approve)]);
        let places: Places<Id> = parts.lay_as_released(page, &mut Sizes(ui), 300.0);
        self.faults = places.faults();
        for (id, place) in places.keyed() {
            button(ui, &theme, Kind::Plain, id, |_, _| place.corner());
        }
    }
}

fn opened<D: Driver<Card>>(scrolls: bool, is_held: bool) -> D {
    let card = Card {
        scrolls,
        is_held,
        pressed: Vec::new(),
        faults: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(card));
    window.frame();
    window.frame();
    window
}

/// Comes to the second button by Tab, and presses Enter there twice, each in a frame of its own.
fn enter_on_the_second<D: Driver<Card>>(window: &mut D) {
    for _ in 0..3 {
        if window.app().focus() != Some(&Id::Deny) {
            window.tab(false);
            window.frame();
        }
    }
    assert_eq!(window.app().focus(), Some(&Id::Deny));
    for _ in 0..2 {
        window.press(Key::Enter, Modifiers::NONE);
        window.frame();
        window.frame();
    }
}

/// What the toolkit makes of one by itself, and so why a layout has to see to it: outside of what scrolls Enter presses what
/// nobody sees, and within it no Enter ever does.
fn a_control_that_is_drawn_nowhere_is_pressed_by_enter_unless_it_scrolls<D: Driver<Card>>() {
    for (scrolls, pressed) in [(false, vec![Id::Deny; 2]), (true, vec![])] {
        let mut window: D = opened(scrolls, false);
        assert_eq!(window.app().extent(&Id::Deny), None);
        enter_on_the_second(&mut window);
        assert_eq!(window.app().app.pressed, pressed, "scrolls: {scrolls}");
    }
}

fn a_control_that_a_layout_left_out_is_seen_reached_and_pressed_in_a_release<D: Driver<Card>>() {
    for scrolls in [false, true] {
        let mut window: D = opened(scrolls, true);
        let faults = &window.app().app.faults;
        assert_eq!(
            faults,
            &["the page has Deny, and the layout shows it nowhere"]
        );
        let whole = |window: &D, id| -> Rect { window.app().whole(&id).unwrap() };
        let (first, second) = (whole(&window, Id::Approve), whole(&window, Id::Deny));
        assert!(second.top >= first.bottom, "{second:?} under {first:?}");
        enter_on_the_second(&mut window);
        window.click(second.center());
        window.frame();
        assert_eq!(
            window.app().app.pressed,
            [Id::Deny; 3],
            "scrolls: {scrolls}"
        );
    }
}
