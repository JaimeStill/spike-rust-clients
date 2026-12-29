//! That what a person or a tool does is for the very control it was meant for, and not for another of the same name that has
//! taken its place since: in a region of a new generation, or with another meaning.

use crate::reading::{arrive, usual};
use native_components::{Kind, button};
use native_contract::{Driver, PAST, WITHIN, Watched};
use native_frame::App;
use native_interface::aria::{Action, Role};
use native_interface::{Control, Key, Modifiers, node_id};
use native_surface::{Backend, Point};
use native_view::{Page, Ui};

on_egui!(
    a_click_ends_on_the_control_that_it_began_on,
    a_press_that_ends_on_another_control_is_for_neither,
    a_press_on_what_has_gone_is_not_for_what_nobody_was_shown,
    a_tool_acts_on_what_it_was_told_of,
    a_key_is_for_what_it_meant_as_a_frame_showed_it,
    the_press_after_one_for_nothing_is_a_first_one,
    a_press_as_another_takes_its_place_is_for_nothing,
    a_double_click_is_never_for_both_that_take_turns,
    what_stops_what_it_started_is_for_nothing_at_first_though_no_page_names_it,
    a_stop_that_turns_all_the_time_takes_a_press_all_the_same,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    View,
    In,
    /// The one that takes its place.
    Then,
    Out,
    /// One that is never there, which would take the place of the one outside.
    Never,
}

/// A button in a view, which is another in each generation and with each meaning, and one outside of it.
struct Views {
    generation: u64,
    meaning: u64,
    /// Whether a press on the one in the view starts something that the next would stop.
    starts: bool,
    /// Whether the two of them take turns, by what the first means.
    takes_turns: bool,
    has_button: bool,
    /// Whether what has the focus is marked.
    is_marked: bool,
    /// Which were pressed, and which of their name.
    did: Vec<(Id, u64)>,
}

/// How the button in the view becomes another.
const RENEW: [fn(&mut Views); 2] = [|it| it.generation += 1, |it| it.meaning += 1];

impl Views {
    fn one(&self) -> Id {
        match self.takes_turns && self.meaning % 2 == 1 {
            true => Id::Then,
            false => Id::In,
        }
    }

    fn number(&self) -> u64 {
        self.generation + self.meaning
    }
}

impl App for Views {
    type Id = Id;
    type Command = (Id, u64);

    fn page(&self) -> Page<'_, Id, (Id, u64)> {
        let mut page = Page::default();
        page.open(Id::View, Control::inert("View", Role::Main), Vec::new());
        page.generation(Id::View, self.generation);
        if self.takes_turns {
            page.alternate([Id::In, Id::Then]);
            page.alternate([Id::Out, Id::Never]);
        }
        if self.has_button {
            let is_on = self.starts && self.meaning > 0;
            let name = if is_on { "Stop" } else { "Send" };
            let button = Control {
                meaning: Some(self.meaning),
                is_stop: is_on,
                ..Control::button(name, (self.one(), self.number()))
            };
            page.add(self.one(), button);
        }
        page.close();
        page.add(Id::Out, Control::button("Out", (Id::Out, self.number())));
        page
    }

    fn run(&mut self, pressed: (Id, u64), _backend: &mut dyn Backend) {
        self.did.push(pressed);
        if self.starts && pressed.0 == Id::In {
            self.meaning = 1 - self.meaning;
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        self.is_marked = ui.focus().cloned().is_some_and(|id| ui.is_marked(&id));
        for (id, top) in [(self.one(), 20.0), (Id::Out, 100.0)] {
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
        meaning: 0,
        starts: false,
        takes_turns: false,
        has_button: true,
        is_marked: false,
        did: Vec::new(),
    };
    let mut window = D::open((300.0, 200.0), Watched::new(app));
    window.frame();
    window.rest();
    arrive(&mut window);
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
            for renew in [None, Some(RENEW[0]), Some(RENEW[1])] {
                let is_new = renew.is_some();
                for frames in 0..3 {
                    let mut window: D = open();
                    half(&mut window, at, is_finger, true);
                    window.frame();
                    if let Some(renew) = renew {
                        renew(&mut window.app_mut().app);
                    }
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

/// The person goes there with the button down, or the other comes to stand where they hold it.
fn a_press_that_ends_on_another_control_is_for_neither<D: Driver<Views>>() {
    let [(_, one), (_, other)] = PLACES;
    for is_finger in [false, true] {
        for takes_its_place in [false, true] {
            let mut window: D = open();
            window.app_mut().app.takes_turns = takes_its_place;
            (0..PAST).for_each(|_| window.frame());
            half(&mut window, one, is_finger, true);
            window.frame();
            if takes_its_place {
                window.app_mut().app.meaning = 1;
            }
            (0..PAST).for_each(|_| window.frame());
            let at = if takes_its_place { one } else { other };
            window.point(at);
            half(&mut window, at, is_finger, false);
            window.frame();
            let did = std::mem::take(&mut window.app_mut().app.did);
            assert_eq!(did, [], "finger: {is_finger}, {takes_its_place}");
            (0..PAST).for_each(|_| window.frame());
            for is_down in [true, false] {
                half(&mut window, at, is_finger, is_down);
                window.frame();
            }
            let did = window.app().app.did.len();
            assert_eq!(did, 1, "finger: {is_finger}, {takes_its_place}: the next");
        }
    }
}

fn a_press_on_what_has_gone_is_not_for_what_nobody_was_shown<D: Driver<Views>>() {
    for ((id, at), renew) in PLACES.into_iter().flat_map(|it| RENEW.map(|by| (it, by))) {
        let mut window: D = open();
        renew(&mut window.app_mut().app);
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
        for renew in [None, Some(RENEW[0]), Some(RENEW[1])] {
            let is_gone = renew.is_none();
            let mut window: D = open();
            window.ask(Action::Click, node_id(&id));
            window.frame();
            assert_eq!(window.app().app.did, [(id, 0)], "{id:?}: as it was told");
            window.app_mut().app.did.clear();
            if let Some(renew) = renew {
                renew(&mut window.app_mut().app);
            } else {
                window.app_mut().app.has_button = false;
                window.frame();
                window.app_mut().app.has_button = true;
            }
            let now = window.app().app.number();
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

/// The focus stays with a button that means something else by now, and is marked there still, and the key that was on its way
/// does nothing.
fn a_key_is_for_what_it_meant_as_a_frame_showed_it<D: Driver<Views>>() {
    for key in [Key::Enter, Key::Space] {
        for frames in 0..2 {
            let mut window: D = open();
            window.tab(false);
            window.tab(true);
            window.frame();
            assert_eq!(window.app().focus(), Some(&Id::In));
            window.app_mut().app.meaning += 1;
            for _ in 0..frames {
                window.frame();
            }
            window.press(key, Modifiers::NONE);
            let due: &[_] = if frames == 0 { &[] } else { &[(Id::In, 1)] };
            assert_eq!(window.app().app.did, due, "{key:?}, {frames}");
            assert_eq!(window.app().focus(), Some(&Id::In), "{key:?}, {frames}");
            assert!(window.app().app.is_marked, "{key:?}, {frames}");
            window.app_mut().app.did.clear();
            window.press(key, Modifiers::NONE);
            assert_eq!(window.app().app.did, [(Id::In, 1)], "{key:?}: the next");
        }
    }
}

/// Of three quick presses the second comes before a frame has shown what the first started, so it is for nothing, and the third
/// is for what shows, though that stops it, and though it comes as soon after as that of a double click.
fn the_press_after_one_for_nothing_is_a_first_one<D: Driver<Views>>() {
    let (_, at) = PLACES[0];
    let mut window: D = open();
    window.app_mut().app.starts = true;
    for _ in 0..2 {
        half(&mut window, at, false, true);
        half(&mut window, at, false, false);
    }
    window.frame();
    assert_eq!(window.app().app.did, [(Id::In, 0)]);
    // What has just come to stop it takes no press for 120 ms.
    stay(&mut window, 8);
    half(&mut window, at, false, true);
    half(&mut window, at, false, false);
    window.frame();
    assert_eq!(window.app().app.did, [(Id::In, 0), (Id::In, 1)]);
}

/// Two take turns at one place, and by the pointer, a finger or a key a press on either does nothing within 120 ms of the
/// frame that shows it there. After that it does, and what stands beside them is for a press at once.
fn a_press_as_another_takes_its_place_is_for_nothing<D: Driver<Views>>() {
    for by in ["the pointer", "a finger", "a key"] {
        for from in [0, 1] {
            // A frame takes a sixtieth of a second.
            for ((_, at), frames, acts) in [
                (PLACES[0], 1, false),
                (PLACES[0], 7, false),
                (PLACES[0], 8, true),
                (PLACES[1], 1, true),
            ] {
                let mut window: D = open();
                let app = &mut window.app_mut().app;
                (app.takes_turns, app.meaning) = (true, from);
                window.frame();
                window.tab(false);
                window.frame();
                while window.app().focus() != Some(&Id::Out) {
                    window.tab(false);
                    window.frame();
                }
                window.app_mut().app.meaning = 1 - from;
                window.frame();
                if by == "a key" && at == PLACES[0].1 {
                    window.tab(true);
                }
                for _ in 1..frames {
                    window.frame();
                }
                if by == "a key" {
                    window.key(Key::Enter, Modifiers::NONE, true);
                } else {
                    half(&mut window, at, by == "a finger", true);
                    half(&mut window, at, by == "a finger", false);
                }
                window.frame();
                let on = if at == PLACES[0].1 {
                    window.app().app.one()
                } else {
                    Id::Out
                };
                let due = acts.then_some((on, 1 - from));
                let case = format!("{on:?} by {by}, {frames} frames");
                assert_eq!(window.app().app.did, Vec::from_iter(due), "{case}");
            }
        }
    }
}

/// By the second press of a double click on one of two that take turns the other does nothing, whichever it is, and however long
/// it has shown by then: also where the first press was for nothing, since they had turned and no frame showed that. The third
/// is for it, and so is a second that comes later than a double click's.
fn a_double_click_is_never_for_both_that_take_turns<D: Driver<Views>>() {
    let (_, at) = PLACES[0];
    for from in [0, 1] {
        for is_unseen in [false, true] {
            for (frames, is_double) in [(12, true), (WITHIN, true), (PAST, false)] {
                let mut window: D = open();
                let app = &mut window.app_mut().app;
                (app.takes_turns, app.meaning) = (true, from);
                stay(&mut window, PAST);
                let mut done = Vec::new();
                if is_unseen {
                    window.app_mut().app.meaning = 1 - from;
                } else {
                    done.push(window.app().app.one());
                }
                click_once(&mut window, at);
                window.app_mut().app.meaning = 1 - from;
                stay(&mut window, frames);
                let case = format!("from {from}, unseen: {is_unseen}, {frames} frames");
                let other = window.app().app.one();
                click_once(&mut window, at);
                done.extend((!is_double).then_some(other));
                assert_eq!(did(&window), done, "{case}");
                click_once(&mut window, at);
                done.push(other);
                assert_eq!(did(&window), done, "{case}, the third");
            }
        }
    }
}

fn stay<D: Driver<Views>>(window: &mut D, frames: usize) {
    for _ in 0..frames {
        window.frame();
    }
}

fn click_once<D: Driver<Views>>(window: &mut D, at: Point) {
    half(window, at, false, true);
    half(window, at, false, false);
    window.frame();
}

fn did<D: Driver<Views>>(window: &D) -> Vec<Id> {
    window.app().app.did.iter().map(|it| it.0).collect()
}

/// The same button starts and stops it, or stops what then ends by itself. A button that is neither is for a press as soon as a
/// frame has shown what it means now.
fn what_stops_what_it_started_is_for_nothing_at_first_though_no_page_names_it<D: Driver<Views>>() {
    let (id, at) = PLACES[0];
    for by in ["the pointer", "a finger", "a key"] {
        for from in [0, 1] {
            for (starts, frames, acts) in [
                (true, 1, false),
                (true, 7, false),
                (true, 8, true),
                (false, 1, true),
            ] {
                let mut window: D = open();
                assert_eq!(window.app().focus(), Some(&id));
                let app = &mut window.app_mut().app;
                (app.starts, app.meaning) = (starts, from);
                stay(&mut window, PAST);
                window.app_mut().app.meaning = 1 - from;
                stay(&mut window, frames);
                if by == "a key" {
                    window.key(Key::Enter, Modifiers::NONE, true);
                } else {
                    half(&mut window, at, by == "a finger", true);
                    half(&mut window, at, by == "a finger", false);
                }
                window.frame();
                let due = acts.then_some((id, 1 - from));
                let case = format!("{starts}, from {from} by {by}, {frames} frames");
                assert_eq!(window.app().app.did, Vec::from_iter(due), "{case}");
            }
        }
    }
}

/// It turns by itself in every other frame, and a press comes in each frame between. The first is held for 120 ms and no longer,
/// though it never stands still that long; and once one gets through, what comes of that is held for as long again.
fn a_stop_that_turns_all_the_time_takes_a_press_all_the_same<D: Driver<Views>>() {
    let (_, at) = PLACES[0];
    for by_key in [false, true] {
        let mut window: D = open();
        window.app_mut().app.starts = true;
        stay(&mut window, PAST);
        let mut acted = Vec::new();
        for frame in 0..60 {
            if frame % 2 == 0 {
                let meaning = window.app().app.meaning;
                window.app_mut().app.meaning = 1 - meaning;
            } else if by_key {
                window.key(Key::Enter, Modifiers::NONE, true);
                window.key(Key::Enter, Modifiers::NONE, false);
            } else {
                half(&mut window, at, false, true);
                half(&mut window, at, false, false);
            }
            let before = window.app().app.did.len();
            window.frame();
            if window.app().app.did.len() > before {
                acted.push(frame);
            }
        }
        assert!(acted.len() >= 5, "by a key: {by_key}: {acted:?}");
        let mut last = 0;
        for frame in &acted {
            assert!(
                (8..=10).contains(&(frame - last)),
                "by a key: {by_key}: {acted:?}"
            );
            last = *frame;
        }
    }
}
