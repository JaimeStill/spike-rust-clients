//! A control or a text that the page has and the layout left out: a fault of the program's, which a person mustn't pay for.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::layout::{Measure, Part, Places, Room};
use native_components::{Contents, Kind, button, button_size, look, said};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Key, Modifiers};
use native_surface::{Backend, Job, Laid, Rect};
use native_view::{List, Page, Ui};
use std::rc::Rc;

on_each_backend!(
    a_control_that_is_drawn_nowhere_is_pressed_by_enter_unless_it_scrolls,
    a_control_that_a_layout_left_out_is_seen_reached_and_pressed_in_a_release,
    a_layout_has_the_texts_of_the_page,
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
        if self.scrolls {
            let window = ui.window();
            let look = look(&theme, window.width());
            let list = &mut List::new("page", false);
            list.show_one(
                ui,
                window,
                &look,
                (window.height(), None),
                (None, |_, _| None),
                |_, _| {},
            );
        }
        let page: &[Id] = match self.is_held {
            true => &[Id::Approve, Id::Deny],
            false => &[],
        };
        let parts = Part::row().with([Part::named(Id::Approve)]);
        let places: Places<Id> = parts.lay_as_released(page, &mut Sizes(ui), 300.0);
        self.faults = places.faults().to_vec();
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

/// A text of two parts, laid out from the page, of which the second may be left out.
struct Note {
    has_both: bool,
    is_release: bool,
    faults: Vec<String>,
}

struct Words<'a, 'u>(&'a mut Ui<'u, u8>);

impl Measure<u8> for Words<'_, '_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.0.backend.lay(job)
    }

    fn size(&mut self, _: &u8, _: Room) -> Option<(f32, f32)> {
        None
    }
}

impl App for Note {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.open(0, Control::inert("Note", Role::Main), Vec::new());
        page.text(1, [(2, "Take care.".into()), (3, "It goes.".into())]);
        page.close();
        // What is in another region isn't of this one.
        page.add(4, Control::inert("Elsewhere", Role::Text));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        let page = Contents::of(ui, &0);
        assert_eq!(page.ids(), [1, 2, 3]);
        let page = page.only(|id| *id != 1);
        let style = theme.reading(theme.ink);
        let second = self.has_both.then(|| said(ui, &3, style.clone()));
        let parts = Part::column().with([said(ui, &2, style)]).with(second);
        let places = match self.is_release {
            true => parts.lay_as_released(page.ids(), &mut Words(ui), 300.0),
            false => page.lay(parts, &mut Words(ui), 300.0),
        };
        self.faults = places.faults().to_vec();
        for (at, words) in places.words() {
            ui.backend.text(at, &words, None);
        }
    }
}

fn note<D: Driver<Note>>(has_both: bool, is_release: bool) -> (Vec<String>, Vec<String>) {
    let note = Note {
        has_both,
        is_release,
        faults: Vec::new(),
    };
    let window = D::open((300.0, 200.0), Watched::new(note));
    let marks = window.app().marks().iter();
    let texts = marks.filter_map(|it| match it {
        Mark::Text(it) => Some(it.text.clone()),
        _ => None,
    });
    (texts.collect(), window.app().app.faults.clone())
}

/// What a person reads is what the page says. In a release a text that the layout left out isn't read, and is said.
fn a_layout_has_the_texts_of_the_page<D: Driver<Note>>() {
    let both = ["Take care.", "It goes."].map(str::to_owned).to_vec();
    assert_eq!(note::<D>(true, false), (both.clone(), Vec::new()));
    let fault = "the page has 3, and the layout shows it nowhere".to_owned();
    let first = both[..1].to_vec();
    assert_eq!(note::<D>(false, true), (first, vec![fault]));
}

#[test]
#[should_panic(expected = "layout: the page has 3, and the layout shows it nowhere")]
fn a_text_that_a_layout_left_out_ends_a_debug_build() {
    note::<native_headless::Window<Note>>(false, false);
}
