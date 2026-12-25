//! What stays in place in a body as something in it opens, closes, grows or goes.

use crate::reading::usual;
use native_components::{
    Body, Command, Kind, Names, Scrolled, Sheet, Theme, Transcript, button_within,
};
use native_contract::{Driver, Watched, go_to};
use native_frame::App;
use native_interface::Control;
use native_interface::aria::Role;
use native_markdown::Speaker;
use native_surface::{Backend, Point, Rect, Wheel};
use native_view::{Around, Focused, Page, Ui};

on_each_backend!(
    what_a_person_sees_stays_as_what_is_above_it_changes,
    at_the_very_top_what_comes_is_seen,
    what_is_pressed_stays_under_the_pointer,
    room_that_a_press_left_goes_as_a_person_scrolls_back,
    once_a_person_scrolls_what_they_pressed_holds_nothing,
    the_wheel_and_a_finger_go_on_as_something_above_changes,
    the_focus_and_what_comes_win_over_what_is_held,
    a_body_that_says_no_pieces_is_a_fault,
    what_stands_over_a_text_stays_as_it_opens_and_the_text_where_it_is_read,
);

/// The region.
const BODY: u8 = 0;
/// From here on a piece is a button.
const PRESSED: u8 = 100;
const VIEW: Rect = Rect::new(0.0, 0.0, 300.0, 200.0);

/// Pieces under each other, each so high. A press on any button puts others in their place.
struct Stack {
    theme: Theme,
    body: Body<u8>,
    pieces: Vec<(u8, f32)>,
    next: Vec<(u8, f32)>,
    came: Option<u8>,
    /// Whether the body is told where its pieces are.
    says: bool,
}

impl App for Stack {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.open(BODY, Control::inert("Body", Role::Region), Vec::new());
        self.body.declare(&mut page);
        for (id, _) in &self.pieces {
            let name = format!("Piece {id}");
            let control = if *id < PRESSED {
                Control::inert(name, Role::Paragraph)
            } else {
                Control::button(name, ())
            };
            page.add(*id, control);
        }
        page.close();
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {
        self.pieces = self.next.clone();
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = &self.theme;
        ui.place(&BODY, VIEW);
        let mut top = 0.0;
        let places = self.pieces.iter().map(|(id, high)| {
            let place = Rect::new(0.0, top, 200.0, top + high);
            top += high;
            (*id, place)
        });
        let places: Vec<_> = places.collect();
        let focus = places.iter().find(|(id, _)| ui.focus() == Some(id));
        let focus = focus.map(|(_, it)| (it.top, it.bottom));
        let pieces = |each: &mut dyn FnMut(&u8, (f32, f32))| {
            if self.says {
                places
                    .iter()
                    .for_each(|(id, it)| each(id, (it.top, it.bottom)));
            }
        };
        let scrolled = Scrolled {
            came: self.came.take().map(|id| vec![id]),
            find: &|id| {
                let mut places = places.iter();
                let found = places.find(|(own, _)| own == id);
                found.map(|(_, it)| (it.top, it.bottom))
            },
            ..Scrolled::still(top, focus, &pieces)
        };
        let place = (&BODY, VIEW, (0.0, 0.0));
        self.body.show(ui, theme, place, scrolled, |ui, top| {
            for (id, place) in &places {
                let place = place.moved(0.0, top);
                if *id < PRESSED {
                    ui.place(id, place);
                } else {
                    button_within(ui, theme, Kind::Plain, id, 200.0, |_, _| place.corner());
                }
            }
        });
    }
}

fn open<D: Driver<Stack>>(pieces: &[(u8, f32)]) -> D {
    let mut window = D::open(
        (VIEW.right, VIEW.bottom),
        Watched::new(Stack {
            theme: usual(false),
            body: Body::new("body"),
            pieces: pieces.to_vec(),
            next: Vec::new(),
            came: None,
            says: true,
        }),
    );
    window.frame();
    window.rest();
    window
}

/// Turns the wheel down by this much over the body.
fn turn<D: Driver<Stack>>(window: &mut D, by: f32) {
    window.point(Point::new(250.0, 100.0));
    window.wheel(Wheel {
        points: -by,
        ..Wheel::default()
    });
    window.frame();
    window.rest();
}

fn top<D: Driver<Stack>>(window: &D, id: u8) -> f32 {
    window.app().extent(&id).map_or(f32::NAN, |it| it.top)
}

fn change<D: Driver<Stack>>(window: &mut D, pieces: &[(u8, f32)]) {
    window.app_mut().app.pieces = pieces.to_vec();
    window.frame();
}

fn click<D: Driver<Stack>>(window: &mut D, at: Point) {
    window.point(at);
    window.frame();
    window.button(at, false, true);
    window.frame();
    window.button(at, false, false);
    window.frame();
}

type Pieces = &'static [(u8, f32)];
const BASE: Pieces = &[(1, 60.0), (2, 60.0), (3, 400.0), (4, 300.0)];

/// Goes on for some frames, in each of which the piece is within a pixel of there.
#[track_caller]
fn stays<D: Driver<Stack>>(window: &mut D, id: u8, at: f32, what: &str) {
    for frame in 0..4 {
        let now = top(window, id);
        assert!(
            (now - at).abs() <= 1.0,
            "{what}: {id} from {at} to {now}, frame {frame}"
        );
        window.frame();
    }
}

fn what_a_person_sees_stays_as_what_is_above_it_changes<D: Driver<Stack>>() {
    let cases: [(&str, Pieces, u8); 6] = [
        ("grows", &[(1, 160.0), (2, 60.0), (3, 400.0), (4, 300.0)], 3),
        (
            "shrinks",
            &[(1, 20.0), (2, 60.0), (3, 400.0), (4, 300.0)],
            3,
        ),
        ("goes", &[(2, 60.0), (3, 400.0), (4, 300.0)], 3),
        (
            "comes",
            &[(5, 90.0), (1, 60.0), (2, 60.0), (3, 400.0), (4, 300.0)],
            3,
        ),
        (
            "as high as before",
            &[(1, 160.0), (2, 60.0), (3, 400.0), (4, 200.0)],
            3,
        ),
        // What it holds to has gone, and the next is held.
        ("goes itself", &[(1, 160.0), (2, 60.0), (4, 300.0)], 4),
    ];
    for (what, then, held) in cases {
        let mut window = open::<D>(BASE);
        turn(&mut window, if held == 4 { 400.0 } else { 150.0 });
        let before = top(&window, held);
        change(&mut window, then);
        stays(&mut window, held, before, what);
    }
    // What it holds to grows at its end.
    let mut window = open::<D>(BASE);
    turn(&mut window, 150.0);
    change(&mut window, &[(1, 60.0), (2, 60.0), (3, 600.0), (4, 300.0)]);
    stays(&mut window, 3, -30.0, "grows itself");
    // It is lower than how far the person was in it: its end shows, and no more has gone by.
    let mut window = open::<D>(BASE);
    turn(&mut window, 320.0);
    change(&mut window, &[(1, 60.0), (2, 60.0), (3, 50.0), (4, 300.0)]);
    stays(&mut window, 4, 0.0, "closes itself");
}

fn at_the_very_top_what_comes_is_seen<D: Driver<Stack>>() {
    let more: Pieces = &[(5, 90.0), (1, 60.0), (2, 60.0), (3, 400.0), (4, 300.0)];
    let mut window = open::<D>(BASE);
    change(&mut window, more);
    stays(&mut window, 5, 0.0, "at first");
    let mut window = open::<D>(BASE);
    turn(&mut window, 150.0);
    turn(&mut window, -400.0);
    change(&mut window, more);
    stays(&mut window, 5, 0.0, "back there");
    // All of it fits for a while.
    let mut window = open::<D>(BASE);
    turn(&mut window, 150.0);
    change(&mut window, &[(1, 60.0), (2, 60.0)]);
    change(&mut window, more);
    stays(&mut window, 5, 0.0, "it all fitted");
}

fn what_is_pressed_stays_under_the_pointer<D: Driver<Stack>>() {
    let shut: Pieces = &[(1, 60.0), (100, 40.0), (2, 260.0)];
    let cases: [(&str, Pieces, Pieces, f32); 5] = [
        (
            "opens beneath",
            shut,
            &[(1, 60.0), (100, 40.0), (3, 300.0), (2, 260.0)],
            50.0,
        ),
        (
            "opens above",
            shut,
            &[(1, 60.0), (3, 300.0), (100, 40.0), (2, 260.0)],
            40.0,
        ),
        (
            "closes above",
            &[(1, 60.0), (3, 90.0), (100, 40.0), (2, 260.0)],
            &[(1, 60.0), (100, 40.0), (2, 260.0)],
            100.0,
        ),
        // Nothing is left to scroll by what there is.
        (
            "closes at the end",
            &[(1, 60.0), (100, 40.0), (3, 300.0)],
            &[(1, 60.0), (100, 40.0)],
            50.0,
        ),
        (
            "opens at the lower edge",
            &[(1, 155.0), (100, 40.0)],
            &[(1, 155.0), (100, 40.0), (3, 300.0)],
            0.0,
        ),
    ];
    for (what, from, to, by) in cases {
        // By a click, by one whose press and release come in one frame, and by a finger.
        for way in 0..3 {
            let what = format!("{what}, {way}");
            let mut window = open::<D>(from);
            window.app_mut().app.next = to.to_vec();
            // Something else has the focus, so that it is the press which brings it here.
            window.app_mut().app.pieces.push((101, 40.0));
            window.frame();
            go_to(&mut window, &101);
            window.app_mut().app.pieces.pop();
            window.frame();
            turn(&mut window, -900.0);
            turn(&mut window, by);
            let before = top(&window, 100);
            let at = Point::new(20.0, before + 20.0);
            match way {
                0 => click(&mut window, at),
                1 => {
                    window.button(at, false, true);
                    window.button(at, false, false);
                    window.frame();
                }
                _ => {
                    window.finger(at, true);
                    window.frame();
                    window.finger(at, false);
                    window.frame();
                }
            }
            assert_eq!(window.app().app.pieces, to, "{what}: it was pressed");
            stays(&mut window, 100, before, &what);
        }
    }
}

/// The room that a press left under everything goes as the person scrolls back, and no turn of the wheel finds it again.
fn room_that_a_press_left_goes_as_a_person_scrolls_back<D: Driver<Stack>>() {
    let mut window = open::<D>(&[(1, 60.0), (100, 40.0), (3, 300.0)]);
    window.app_mut().app.next = vec![(1, 60.0), (100, 40.0)];
    turn(&mut window, 50.0);
    click(&mut window, Point::new(20.0, 30.0));
    stays(&mut window, 100, 10.0, "pressed");
    turn(&mut window, 90.0);
    stays(&mut window, 100, 10.0, "there is no more under it");
    turn(&mut window, -20.0);
    turn(&mut window, 90.0);
    stays(&mut window, 100, 30.0, "scrolled back by some");
    turn(&mut window, -90.0);
    turn(&mut window, 90.0);
    stays(&mut window, 100, 60.0, "scrolled back");
}

fn once_a_person_scrolls_what_they_pressed_holds_nothing<D: Driver<Stack>>() {
    let shut: Pieces = &[(1, 60.0), (2, 60.0), (100, 40.0), (4, 400.0)];
    let more: Pieces = &[(1, 60.0), (2, 60.0), (3, 30.0), (100, 40.0), (4, 400.0)];
    // It shows still, and what comes between it and what is read moves it, not what is read.
    for scrolls in [false, true] {
        let mut window = open::<D>(shut);
        window.app_mut().app.next = shut.to_vec();
        turn(&mut window, 40.0);
        click(&mut window, Point::new(20.0, 100.0));
        if scrolls {
            turn(&mut window, 10.0);
        }
        let (read, pressed) = (top(&window, 1), top(&window, 100));
        change(&mut window, more);
        if scrolls {
            stays(&mut window, 1, read, "it is read");
            stays(&mut window, 100, pressed + 30.0, "it was pressed");
        } else {
            stays(&mut window, 100, pressed, "it was just pressed");
        }
    }
    // Nor once the focus has gone elsewhere.
    let both: Pieces = &[(1, 60.0), (2, 60.0), (100, 40.0), (101, 40.0), (4, 400.0)];
    let mut window = open::<D>(both);
    window.app_mut().app.next = both.to_vec();
    turn(&mut window, 50.0);
    click(&mut window, Point::new(20.0, 90.0));
    window.tab(false);
    window.frame();
    let read = top(&window, 1);
    change(
        &mut window,
        &[
            (1, 60.0),
            (2, 60.0),
            (3, 20.0),
            (100, 40.0),
            (101, 40.0),
            (4, 400.0),
        ],
    );
    stays(&mut window, 1, read, "the focus is elsewhere");
}

fn the_wheel_and_a_finger_go_on_as_something_above_changes<D: Driver<Stack>>() {
    // As far as with nothing changing, by notches, by a slow touchpad, and by a finger.
    for way in 0..3 {
        let go = |changes: bool| {
            let mut window = open::<D>(BASE);
            turn(&mut window, 150.0);
            let at = |step: f32| Point::new(250.0, 150.0 - 4.0 * step);
            if way == 2 {
                window.finger(at(0.0), true);
                window.frame();
            }
            for step in 0..6_u8 {
                let points = if way == 1 { -3.0 } else { 0.0 };
                let lines = if way == 0 && step == 0 { -3.0 } else { 0.0 };
                if way == 2 {
                    window.point(at(f32::from(step + 1)));
                } else {
                    window.wheel(Wheel { points, lines });
                }
                if changes {
                    let high = 60.0 + 25.0 * f32::from(step);
                    window.app_mut().app.pieces[0].1 = high;
                }
                window.frame();
            }
            if way == 2 {
                window.finger(at(6.0), false);
            }
            window.frame();
            window.rest();
            top(&window, 3)
        };
        let (still, changed) = (go(false), go(true));
        assert!(still < -40.0, "{way}: it was scrolled to {still}");
        assert!(
            (still - changed).abs() <= 2.0,
            "{way}: {still} and {changed}"
        );
    }
}

fn the_focus_and_what_comes_win_over_what_is_held<D: Driver<Stack>>() {
    let shut: Pieces = &[(1, 60.0), (2, 60.0), (100, 40.0), (4, 400.0)];
    // The keyboard is on it, and what grows between it and what is read would push it out of view.
    let mut window = open::<D>(shut);
    window.tab(false);
    window.frame();
    turn(&mut window, 20.0);
    go_to(&mut window, &100);
    change(
        &mut window,
        &[(1, 60.0), (2, 160.0), (100, 40.0), (4, 400.0)],
    );
    for _ in 0..3 {
        let place = window.app().whole(&100);
        assert!(place.is_some(), "it is at {}", top(&window, 100));
        window.frame();
    }
    // What comes is brought in the frame in which something above changes.
    let mut window = open::<D>(BASE);
    turn(&mut window, 100.0);
    window.app_mut().app.came = Some(5);
    change(
        &mut window,
        &[(1, 90.0), (2, 60.0), (3, 400.0), (4, 300.0), (5, 40.0)],
    );
    let now = top(&window, 5);
    assert!((0.0..=160.0).contains(&now), "{now}");
}

/// The contract shows every screen, and ends over such a one, as any debug build does.
fn a_body_that_says_no_pieces_is_a_fault<D: Driver<Stack>>() {
    let shown = std::panic::catch_unwind(|| {
        let mut window = open::<D>(BASE);
        window.app_mut().app.says = false;
        window.frame();
    });
    let told = shown
        .err()
        .and_then(|it| it.downcast_ref::<String>().cloned());
    let told = told.unwrap_or_default();
    assert!(told.contains("says none of its pieces"), "{told}");
}

/// The text of [`Paper`].
const TEXT: u8 = 50;

/// A text, and what stands over it in the same view: a press on a button there puts others in their place.
struct Paper {
    theme: Theme,
    text: Transcript<u8>,
    over: Vec<(u8, f32)>,
    next: Vec<(u8, f32)>,
}

impl App for Paper {
    type Id = u8;
    type Command = Option<Command>;

    fn page(&self) -> Page<'_, u8, Option<Command>> {
        let mut page = Page::default();
        page.open(BODY, Control::inert("Item", Role::Region), Vec::new());
        self.text.declare_around(&mut page);
        for (id, _) in &self.over {
            let name = format!("Piece {id}");
            let control = if *id < PRESSED {
                Control::inert(name, Role::Paragraph)
            } else {
                Control::button(name, None)
            };
            page.add(*id, control);
        }
        self.text.declare(&mut page, Some);
        page.close();
        page
    }

    fn run(&mut self, command: Option<Command>, backend: &mut dyn Backend) {
        match command {
            Some(command) => {
                self.text.run(command, backend);
            }
            None => self.over.clone_from(&self.next),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = &self.theme;
        ui.place(&BODY, VIEW);
        let mut bottom = 0.0;
        let places = self.over.iter().map(|(id, high)| {
            let top = bottom;
            bottom += high;
            (*id, Rect::new(0.0, top, 200.0, bottom))
        });
        let places: Vec<_> = places.collect();
        let focus = places.iter().find(|(id, _)| ui.focus() == Some(id));
        let focus = focus.map(|(_, it)| Focused::Part(it.top, it.bottom));
        let sheet = Sheet {
            over: bottom,
            around: Around {
                height: bottom,
                focus,
            },
            ..Sheet::default()
        };
        let pieces = |each: &mut dyn FnMut(&u8, (f32, f32))| {
            let all = places.iter();
            all.for_each(|(id, it)| each(id, (it.top, it.bottom)));
        };
        let (start, _) = self.text.show_in(ui, theme, VIEW, sheet, &pieces);
        ui.within(VIEW, |ui| {
            for (id, place) in &places {
                let place = place.moved(0.0, start - bottom);
                if *id < PRESSED {
                    ui.place(id, place);
                } else {
                    button_within(ui, theme, Kind::Plain, id, 200.0, |_, _| place.corner());
                }
            }
        });
    }
}

fn what_stands_over_a_text_stays_as_it_opens_and_the_text_where_it_is_read<D: Driver<Paper>>() {
    let shut = [(1, 60.0), (100, 40.0), (2, 30.0)];
    let more = [(1, 60.0), (100, 40.0), (3, 150.0), (2, 30.0)];
    let read = |_: &u8| None;
    let names = Names {
        whole: TEXT,
        link: |_| TEXT + 1,
        fold: |_| TEXT + 2,
        touch: |_| TEXT + 3,
        read,
    };
    let open = |by: f32| {
        let mut text = Transcript::document("text", names, "Text".to_owned());
        let message = text.add(Speaker::Answer);
        text.push(message, &"A line of it.\n\n".repeat(60));
        let paper = Paper {
            theme: usual(false),
            text,
            over: shut.to_vec(),
            next: more.to_vec(),
        };
        let mut window = D::open((VIEW.right, VIEW.bottom), Watched::new(paper));
        window.rest();
        window.point(Point::new(250.0, 100.0));
        window.wheel(Wheel {
            points: -by,
            ..Wheel::default()
        });
        window.frame();
        window.rest();
        window
    };
    let stands = |window: &D, id: u8| window.app().extent(&id).map_or(f32::NAN, |it| it.top);
    // The button that is pressed stays, and what is over it.
    for by in [0.0, 20.0, 70.0] {
        let mut window = open(by);
        let before = stands(&window, 100);
        let at = Point::new(20.0, before + 16.0);
        window.click(at);
        for _ in 0..3 {
            assert_eq!(window.app().app.over, more, "it was pressed");
            let now = stands(&window, 100);
            assert!((now - before).abs() <= 1.0, "{by}: from {before} to {now}");
            window.frame();
        }
        // It shuts by the next press at the same place.
        window.app_mut().app.next = shut.to_vec();
        window.click(at);
        window.frame();
        assert_eq!(window.app().app.over, shut, "it was pressed again");
        let now = stands(&window, 100);
        assert!((now - before).abs() <= 1.0, "{by}: from {before} to {now}");
    }
    // Nobody pressed it. The text stays, whether it is at the view's top or beneath what is over it, and else what is seen.
    for (by, high, id) in [(300.0, 30.0, 2), (20.0, 30.0, 2), (110.0, 400.0, 2)] {
        let mut window = open(0.0);
        window.app_mut().app.over[2].1 = high;
        window.frame();
        window.wheel(Wheel {
            points: -by,
            ..Wheel::default()
        });
        window.frame();
        let before = stands(&window, id);
        window.app_mut().app.over.insert(2, (3, 150.0));
        window.frame();
        let moved = stands(&window, id) - before;
        assert!(moved.abs() <= 1.0, "{by}: {id} moved by {moved}");
    }
}
