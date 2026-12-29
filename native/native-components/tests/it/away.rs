//! A press on what has the keyboard and was scrolled out of view: it brings that into view, and does no more.

use crate::reading::{arrive, usual};
use native_components::Kind::Plain;
use native_components::{Theme, button, check, choice};
use native_contract::{Driver, WIDTH, Watched};
use native_frame::{App, Effect};
use native_interface::aria::Role;
use native_interface::{Control, Key, Kind, Modifiers};
use native_surface::{Backend, Point, Rect, Wheel};
use native_view::{List, Page, Ui};

on_egui!(
    a_press_on_what_was_scrolled_away_brings_it_into_view_and_the_next_one_presses_it,
    a_key_on_what_can_t_be_taken_back_brings_the_whole_of_it_first,
    a_click_on_what_shows_of_a_control_counts_though_the_rest_is_cut,
    a_key_presses_what_can_t_be_taken_back_in_a_view_of_any_height,
    a_key_held_on_what_was_scrolled_away_does_nothing_until_that_is_drawn,
    a_press_that_comes_with_the_tab_before_it_acts,
    what_tab_goes_to_shows_though_the_wheel_turns_in_that_frame,
    a_click_acts_on_what_is_under_it_wherever_the_keyboard_is,
    a_press_on_what_the_program_went_to_out_of_view_does_nothing_unseen,
    what_comes_waits_for_who_scrolls_and_is_brought_once,
    what_comes_gives_way_to_where_a_person_goes_as_it_waits,
    a_part_that_comes_as_the_focus_goes_elsewhere_is_seen,
    a_part_as_high_as_the_view_shows_whole_however_its_places_are_rounded,
    what_has_the_focus_stays_in_view_as_it_moves_and_away_where_a_person_left_it,
    what_has_the_focus_stays_in_view_as_the_view_gets_lower,
);

const HEIGHT: f32 = 300.0;
/// How high all that scrolls is, and where each control is in it.
const ALL: f32 = 1500.0;
const ROOM: f32 = 60.0;

const AROUND: u8 = 0;
const BOX: u8 = 1;
const CHOICE: u8 = 2;
const BUTTON: u8 = 3;
/// It is at the other end.
const LAST: u8 = 4;

struct Sheet {
    theme: Theme,
    list: List<(), ()>,
    ran: Vec<u8>,
    /// What it asks for at the next chance.
    asks: Vec<Effect<u8>>,
    /// How far down stands what has come last, and how high that is.
    came: Option<f32>,
    high: f32,
    /// How high what has grown over them all is.
    over: f32,
    /// Whether what Send does can't be taken back.
    is_final: bool,
}

impl Sheet {
    fn new() -> Self {
        Self {
            theme: usual(false),
            list: List::new("sheet", false),
            ran: Vec::new(),
            asks: Vec::new(),
            came: None,
            high: ROOM,
            over: 0.0,
            is_final: false,
        }
    }

    fn brings(&mut self, down: f32) {
        self.came = Some(down);
        self.list.bring_part();
    }

    /// Whether what is so far down is in view.
    fn shows(&self, down: f32) -> bool {
        (0.0..HEIGHT - ROOM + 1.0).contains(&(self.list.top(0) + down))
    }
}

impl App for Sheet {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = Page::default();
        page.open(AROUND, Control::inert("All", Role::Region), Vec::new());
        page.scrolls("sheet");
        let toggle = Kind::Check {
            checked: false,
            toggle: BOX,
        };
        page.add(BOX, Control::new("Always", toggle));
        let options = ["one", "two"].map(|name| (name.to_owned(), CHOICE));
        let which = Kind::Choice {
            chosen: None,
            options: options.into(),
            keys: Vec::new(),
        };
        page.add(CHOICE, Control::new("Which", which));
        let send = Control {
            is_final: self.is_final,
            ..Control::button("Send", BUTTON)
        };
        page.add(BUTTON, send);
        page.add(LAST, Control::button("Last", LAST));
        page.close();
        page
    }

    fn run(&mut self, ran: u8, _backend: &mut dyn Backend) {
        self.ran.push(ran);
    }

    fn events(&mut self) -> Vec<Effect<u8>> {
        std::mem::take(&mut self.asks)
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = self.theme.clone();
        let view = ui.window();
        ui.place(&AROUND, view);
        let over = self.over;
        let at = |id: u8| match id {
            LAST => over + ALL - ROOM,
            _ => over + ROOM * f32::from(id),
        };
        let look = native_components::look(&theme, view.width());
        let focus = ui.focus().map(|id| (at(*id), at(*id) + ROOM));
        let came = self.came.map(|down| (down, down + self.high));
        self.list.show_one(
            ui,
            view,
            &look,
            (over + ALL, focus),
            (came, |_, _| None),
            |ui, top| {
                let place = |id| Rect::new(20.0, top + at(id), 280.0, top + at(id) + ROOM - 10.0);
                check(ui, &theme, &BOX, (place(BOX), "Always"));
                choice(ui, &theme, &CHOICE, place(CHOICE));
                for id in [BUTTON, LAST] {
                    button(ui, &theme, Plain, &id, |_, _| place(id).corner());
                }
            },
        );
    }
}

/// With the keyboard on one of them.
fn on<D: Driver<Sheet>>(id: u8) -> D {
    let mut window = D::open((WIDTH, HEIGHT), Watched::new(Sheet::new()));
    window.rest();
    arrive(&mut window);
    for _ in 0..8 {
        if window.app().focus() == Some(&id) {
            return window;
        }
        window.tab(false);
        window.frame();
        window.rest();
    }
    panic!("Tab doesn't come to {id}");
}

fn scroll<D: Driver<Sheet>>(window: &mut D, points: f32) {
    scroll_at(window, 150.0, points);
}

/// With the pointer this far down, which is to be in the view.
fn scroll_at<D: Driver<Sheet>>(window: &mut D, y: f32, points: f32) {
    window.point(Point::new(290.0, y));
    window.frame();
    window.wheel(Wheel { points, lines: 0.0 });
    window.frame();
    window.rest();
}

/// As where a text over it grows. A person who has scrolled away is reading something else.
fn what_has_the_focus_stays_in_view_as_it_moves_and_away_where_a_person_left_it<
    D: Driver<Sheet>,
>() {
    for is_left in [false, true] {
        let mut window = on::<D>(BUTTON);
        if is_left {
            scroll(&mut window, -900.0);
        }
        for over in [200.0, 700.0] {
            window.app_mut().app.over = over;
            window.frame();
            window.rest();
            let app = &window.app().app;
            let down = over + ROOM * f32::from(BUTTON);
            assert_eq!(app.shows(down), !is_left, "{over} over it, left: {is_left}");
        }
    }
}

fn a_press_on_what_was_scrolled_away_brings_it_into_view_and_the_next_one_presses_it<
    D: Driver<Sheet>,
>() {
    for (id, key) in [
        (BOX, Key::Space),
        (CHOICE, Key::Space),
        (CHOICE, Key::Down),
        (BUTTON, Key::Space),
        (BUTTON, Key::Enter),
    ] {
        let mut window = on::<D>(id);
        assert!(window.app().app.list.top(0) > -1.0);
        scroll(&mut window, -900.0);
        assert!(window.app().app.list.top(0) < -800.0, "it is out of view");
        window.press(key, Modifiers::NONE);
        window.rest();
        let app = &window.app().app;
        assert_eq!(app.ran, [0; 0], "{key:?} on {id} does something unseen");
        let top = app.list.top(0) + ROOM * f32::from(id);
        assert!(
            (0.0..HEIGHT - ROOM + 1.0).contains(&top),
            "{id} is at {top}"
        );
        assert_eq!(window.app().focus(), Some(&id));
        window.press(key, Modifiers::NONE);
        window.rest();
        assert_eq!(window.app().app.ran, [id], "{key:?} on {id}");
    }
}

/// With the keyboard on Send, which can't be taken back, in a window this high.
fn on_final<D: Driver<Sheet>>(high: f32) -> D {
    let mut window = on::<D>(BUTTON);
    window.app_mut().app.is_final = true;
    window.resize((WIDTH, high));
    window.stand();
    window
}

/// Where Send is, and what of it shows.
fn send<D: Driver<Sheet>>(window: &D) -> (Rect, Rect) {
    let app = window.app();
    let shows = app.places().find(|it| *it.0 == BUTTON).map(|it| it.1);
    let Some(own) = app.extent(&BUTTON).zip(shows) else {
        panic!("Send isn't drawn");
    };
    own
}

/// How much of its height is cut as the view stands, and how high all of it is.
fn cut<D: Driver<Sheet>>(window: &D) -> (f32, f32) {
    let (all, shows) = send(window);
    (all.height() - shows.height().max(0.0), all.height())
}

/// A person sees all of what they approve by a key, but for the point that a view at half of one cuts by rounding. What can be
/// taken back is pressed as soon as any of it shows, and so is either by the pointer, where that is on what shows.
fn a_key_on_what_can_t_be_taken_back_brings_the_whole_of_it_first<D: Driver<Sheet>>() {
    for (by, is_pressed) in [(0.5, true), (0.9, true), (1.5, false), (20.0, false)] {
        for is_final in [true, false] {
            let case = format!("{by}, {is_final}");
            let mut window = on_final::<D>(HEIGHT);
            window.app_mut().app.is_final = is_final;
            let down = window.app().app.list.top(0) + ROOM * f32::from(BUTTON);
            scroll(&mut window, -(down + by));
            window.stand();
            let (is_cut, high) = cut(&window);
            assert!((is_cut - by).abs() < 0.6, "{case}: {is_cut} of {high}");
            window.press(Key::Enter, Modifiers::NONE);
            window.stand();
            let at_once = usize::from(is_pressed || !is_final);
            assert_eq!(window.app().app.ran.len(), at_once, "{case}");
            assert!(
                cut(&window).0 < 1.1 || at_once == 1,
                "{case}: it isn't back"
            );
            window.press(Key::Enter, Modifiers::NONE);
            window.stand();
            assert_eq!(window.app().app.ran.len(), at_once + 1, "{case}");
        }
    }
}

fn a_click_on_what_shows_of_a_control_counts_though_the_rest_is_cut<D: Driver<Sheet>>() {
    let mut window = on_final::<D>(HEIGHT);
    let down = window.app().app.list.top(0) + ROOM * f32::from(BUTTON);
    scroll(&mut window, -(down + 20.0));
    window.stand();
    let shows = send(&window).1;
    window.click(shows.center());
    window.frame();
    assert_eq!(window.app().app.ran, [BUTTON]);
}

/// Also in one that has no room for all of it: what brings it back shows as much of it as the next key asks for.
fn a_key_presses_what_can_t_be_taken_back_in_a_view_of_any_height<D: Driver<Sheet>>() {
    let mut lower = 0;
    for high in (1..=60).chain([100, 300]) {
        let mut window = on_final::<D>(high as f32);
        scroll_at(&mut window, high as f32 / 2.0, -900.0);
        window.stand();
        let (is_cut, all) = cut(&window);
        assert!(
            is_cut >= all,
            "{high}: {is_cut} of {all}, it isn't out of view"
        );
        window.press(Key::Enter, Modifiers::NONE);
        window.stand();
        assert_eq!(window.app().app.ran, [0; 0], "{high}: unseen");
        lower += usize::from(cut(&window).0 > 1.0);
        window.press(Key::Enter, Modifiers::NONE);
        window.stand();
        assert_eq!(window.app().app.ran, [BUTTON], "{high}: {:?}", cut(&window));
    }
    assert!(lower > 10, "{lower} of them had no room for it");
}

/// What a program makes just as high as the view comes a hair higher out of its own sums. One that is truly higher has room for the
/// ring of what has the focus over its beginning.
fn a_part_as_high_as_the_view_shows_whole_however_its_places_are_rounded<D: Driver<Sheet>>() {
    for (more, over) in [(0.0, 0.0), (0.04, 0.0), (1.0, 5.0)] {
        let mut window = on::<D>(BOX);
        let app = &mut window.app_mut().app;
        app.high = HEIGHT + more;
        app.brings(600.0);
        window.frame();
        window.rest();
        let top = window.app().app.list.top(0) + 600.0;
        assert!((top - over).abs() < 0.1, "{more} higher, it is at {top}");
    }
}

/// A slow frame may bring many presses, of which the first brings the control back and no other acts unseen.
fn a_key_held_on_what_was_scrolled_away_does_nothing_until_that_is_drawn<D: Driver<Sheet>>() {
    for (id, key) in [(CHOICE, Key::Down), (BOX, Key::Space), (BUTTON, Key::Enter)] {
        let mut window = on::<D>(id);
        scroll(&mut window, -900.0);
        for is_down in [true, true, true, false, true] {
            window.key(key, Modifiers::NONE, is_down);
        }
        window.frame();
        assert_eq!(window.app().app.ran, [0; 0], "{key:?} on {id}, unseen");
        window.rest();
        window.key(key, Modifiers::NONE, false);
        window.press(key, Modifiers::NONE);
        window.rest();
        assert_eq!(window.app().app.ran, [id], "{key:?} on {id}, seen");
    }
}

/// Whoever knows a page by heart is quicker than a frame. The press is meant for where Tab goes, which is brought anyway.
fn a_press_that_comes_with_the_tab_before_it_acts<D: Driver<Sheet>>() {
    let mut window = on::<D>(BUTTON);
    window.tab(false);
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    assert_eq!(window.app().app.ran, [LAST]);
}

/// It was in view before the wheel took it away, or was out of view and the wheel turns the other way.
fn what_tab_goes_to_shows_though_the_wheel_turns_in_that_frame<D: Driver<Sheet>>() {
    for (from, to, points) in [
        (BOX, CHOICE, -900.0),
        (CHOICE, BUTTON, -300.0),
        (BUTTON, LAST, 900.0),
        (BUTTON, LAST, -300.0),
    ] {
        let mut window = on::<D>(from);
        window.point(Point::new(290.0, 150.0));
        window.frame();
        window.tab(false);
        window.wheel(Wheel { points, lines: 0.0 });
        window.frame();
        assert_eq!(window.app().focus(), Some(&to));
        assert!(
            window.app().whole(&to).is_some(),
            "a turn by {points} leaves {to} out of view"
        );
    }
}

fn a_click_acts_on_what_is_under_it_wherever_the_keyboard_is<D: Driver<Sheet>>() {
    let mut window = on::<D>(BOX);
    scroll(&mut window, -3000.0);
    let top = window.app().app.list.top(0) + ALL - ROOM;
    window.click(Point::new(30.0, top + 10.0));
    window.rest();
    assert_eq!(window.app().app.ran, [LAST]);
}

/// The focus was sent there by the program, between two frames, so the letter of the frame before has no part in it. Enter was
/// pressed by somebody who hasn't seen where it went.
fn a_press_on_what_the_program_went_to_out_of_view_does_nothing_unseen<D: Driver<Sheet>>() {
    let mut window = on::<D>(BUTTON);
    window.text("x");
    window.frame();
    window.app_mut().app.asks.push(Effect::Focus(LAST));
    window.press(Key::Enter, Modifiers::NONE);
    window.rest();
    let app = &window.app().app;
    assert_eq!(app.ran, [0; 0], "it does something unseen");
    let top = app.list.top(0) + ALL - ROOM;
    assert!((0.0..HEIGHT - ROOM + 1.0).contains(&top), "it is at {top}");
    assert_eq!(window.app().focus(), Some(&LAST));
}

/// Where nothing is to press.
const BARE: Point = Point { x: 290.0, y: 150.0 };

fn what_comes_waits_for_who_scrolls_and_is_brought_once<D: Driver<Sheet>>() {
    let mut window = on::<D>(BOX);
    window.app_mut().app.brings(600.0);
    window.frame();
    window.rest();
    assert!(window.app().app.shows(600.0), "nobody scrolls");
    window.finger(BARE, true);
    window.frame();
    window.app_mut().app.brings(1200.0);
    for _ in 0..5 {
        window.frame();
    }
    assert!(!window.app().app.shows(1200.0), "under a finger");
    // What is over it changes meanwhile.
    window.app_mut().app.came = Some(900.0);
    window.frame();
    window.finger(BARE, false);
    window.frame();
    window.rest();
    assert!(window.app().app.shows(900.0), "where it is by now");
    scroll(&mut window, 3000.0);
    for _ in 0..5 {
        window.frame();
    }
    assert!(window.app().app.shows(0.0), "it is brought once");
}

/// The wheel glides on after its turn, for a tenth of a second and more.
fn what_comes_gives_way_to_where_a_person_goes_as_it_waits<D: Driver<Sheet>>() {
    type Act<D> = fn(&mut D);
    let acts: [(&str, Act<D>, f32); 4] = [
        ("nothing", |_| {}, 1200.0),
        ("Tab", |window| window.tab(false), ROOM * 2.0),
        (
            "a click",
            |window| {
                let top = window.app().app.list.top(0) + ROOM * f32::from(BUTTON);
                window.click(Point::new(30.0, top + 10.0));
            },
            ROOM * f32::from(BUTTON),
        ),
        (
            "another that comes",
            |window| window.app_mut().app.brings(700.0),
            700.0,
        ),
    ];
    for (what, act, shows) in acts {
        let mut window = on::<D>(BOX);
        window.point(BARE);
        window.wheel(Wheel {
            points: 0.0,
            lines: -1.0,
        });
        window.frame();
        window.app_mut().app.brings(1200.0);
        window.frame();
        assert!(!window.app().app.shows(1200.0), "{what}: it waits");
        act(&mut window);
        window.frame();
        window.rest();
        for down in [1200.0, shows] {
            let is_shown = window.app().app.shows(down);
            assert_eq!(
                is_shown,
                down.to_bits() == shows.to_bits(),
                "{what}: {down}"
            );
        }
    }
}

/// Such as why something failed, which the same answer brings that moves the focus.
fn a_part_that_comes_as_the_focus_goes_elsewhere_is_seen<D: Driver<Sheet>>() {
    let mut window = on::<D>(BOX);
    window.app_mut().app.brings(1200.0);
    window.tab(false);
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(&CHOICE));
    assert!(window.app().app.shows(1200.0));
}

/// As where a line comes under what scrolls, or a phone's keyboard does. A person who has scrolled away is reading something else.
fn what_has_the_focus_stays_in_view_as_the_view_gets_lower<D: Driver<Sheet>>() {
    for is_left in [false, true] {
        let mut window = on::<D>(BUTTON);
        if is_left {
            scroll(&mut window, -900.0);
        }
        let low = 2.0 * ROOM;
        window.resize((WIDTH, low));
        window.frame();
        window.rest();
        let top = window.app().app.list.top(0) + ROOM * f32::from(BUTTON);
        let shows = (0.0..low - ROOM + 1.0).contains(&top);
        assert_eq!(shows, !is_left, "at {top}, left: {is_left}");
    }
}
