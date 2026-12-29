//! Why something couldn't be done is told over the page: where that stands, and what ends it.

use crate::client::{Client, Id, Open, Options};
use crate::session::Talk;
use mikoshi_state::focus::InView;
use mikoshi_state::settings::{Setting, Settings, TextSize};
use native_contract::{Driver, PAST, WITHIN, Watched};
use native_frame::App as _;
use native_interface::{Key, Kind, Modifiers};
use native_surface::{Files, NoFiles, Point, Rect, Wheel};

on_egui!(
    what_is_told_lies_over_no_control,
    where_there_is_no_room_it_lies_over_none_of_the_message,
    it_stays_where_it_is_until_it_would_lie_over_something,
    a_press_on_what_is_told_only_ends_it,
    what_came_as_a_press_was_on_its_way_stays,
    escape_takes_it_before_what_it_lies_over,
);

const SIZES: [(f32, f32); 4] = [
    (1280.0, 720.0),
    (844.0, 390.0),
    (390.0, 720.0),
    (320.0, 568.0),
];

/// A conversation, one with calls that wait for a decision, messages that weren't sent beside the one that is written, the
/// pane over all of a narrow window, and a dialog.
const SCREENS: [(Open, Talk); 5] = [
    (Open::Nothing, Talk::Some),
    (Open::Nothing, Talk::Asking),
    (Open::Unsent, Talk::Some),
    (Open::Drawer, Talk::Some),
    (Open::Dialog, Talk::Some),
];

fn open<D: Driver<Client>>(size: (f32, f32), text: TextSize, open: Open, talk: Talk) -> D {
    let options = Options {
        open,
        talk,
        is_wide: size.0 > 768.0,
        settings: Settings::default().with(Setting::TextSize(text)),
        ..Options::default()
    };
    let client = Client::new(options, crate::client::shipped(), "none");
    let mut window = D::open(size, Watched::new(client));
    window.rest();
    window
}

/// Does what can't be done, whatever is open.
fn refuse<D: Driver<Client>>(window: &mut D) {
    let files = Err(NoFiles::TooMany);
    window.files(Files::Dropped { files, at: None });
    window.frame();
    window.rest();
}

/// Lets it stand for longer than a second press takes to follow a first. A frame takes a sixtieth of a second.
fn stand<D: Driver<Client>>(window: &mut D, frames: usize) {
    for _ in 0..frames {
        window.frame();
    }
}

fn is_told(id: &Id) -> bool {
    matches!(id, Id::Refused(_))
}

fn told<D: Driver<Client>>(window: &D) -> Option<Rect> {
    let mut places = window.app().places();
    let own = places.find(|(id, ..)| is_told(id));
    own.map(|it| it.1)
}

/// What a press here is on: the topmost, if it is for something.
fn under<D: Driver<Client>>(window: &D, at: Point) -> Option<Id> {
    let places = window.app().places();
    let (id, ..) = places.filter(|it| it.1.contains(at)).last()?;
    let page = window.app().page();
    let is_used = |kind: Kind<_>| !matches!(kind, Kind::Inert);
    let is_for_something = page.find(id).is_some_and(|it| is_used(it.kind)) && !page.covers(id);
    is_for_something.then(|| id.clone())
}

/// What a person can press, by points close enough together that no control is between them, nor cut by the edges: it may reach in by
/// a tenth of a point.
fn pressed<D: Driver<Client>>(window: &D, within: Rect) -> Vec<(Id, Point)> {
    let steps = |from: f32, to: f32| {
        let steps = std::iter::successors(Some(from), |at| Some(at + 6.0));
        steps.take_while(move |at| *at < to).chain([to - 0.5])
    };
    let points = steps(within.top + 0.01, within.bottom)
        .flat_map(|y| steps(within.left + 0.01, within.right).map(move |x| Point::new(x, y)));
    points
        .filter_map(|at| Some((under(window, at)?, at)))
        .collect()
}

/// It takes no press that is meant for something: not in the conversation, on a call that waits for a decision, in the pane
/// or in a dialog. The next press, on what it was meant for, ends it.
fn what_is_told_lies_over_no_control<D: Driver<Client>>() {
    for (open_, talk) in SCREENS {
        for size in SIZES {
            let case = format!("{open_:?}, {talk:?}, {size:?}");
            let mut window: D = open(size, TextSize::default(), open_, talk);
            let before = pressed(&window, Rect::sized(Point::ZERO, size.0, size.1));
            refuse(&mut window);
            let place = told(&window).unwrap_or_else(|| panic!("nothing is told: {case}"));
            let over = before.iter().find(|(_, at)| place.contains(*at));
            assert_eq!(over, None, "{place:?}, {case}");
            let far = |at: Point| {
                let from = place.center();
                (at.x - from.x).hypot(at.y - from.y)
            };
            let near = before.iter();
            let near = near.min_by(|one, two| far(one.1).total_cmp(&far(two.1)));
            let (id, at) = near.unwrap_or_else(|| panic!("nothing can be pressed: {case}"));
            assert_eq!(under(&window, *at).as_ref(), Some(id), "{case}");
            stand(&mut window, PAST);
            window.click(*at);
            window.rest();
            assert_eq!(told(&window), None, "{id:?}, {case}");
        }
    }
}

/// With the largest text a low or a narrow window can have no place that is clear of all. It is clear then of what a person
/// writes in and sends with, and of what is done with a message that wasn't sent. What it does lie over is there for the next
/// press.
fn where_there_is_no_room_it_lies_over_none_of_the_message<D: Driver<Client>>() {
    let mut covered = 0;
    for (open_, talk) in SCREENS {
        for size in SIZES {
            let case = format!("{open_:?}, {talk:?}, {size:?}");
            let mut window: D = open(size, TextSize::Largest, open_, talk);
            let before = pressed(&window, Rect::sized(Point::ZERO, size.0, size.1));
            refuse(&mut window);
            let place = told(&window).unwrap_or_else(|| panic!("nothing is told: {case}"));
            let over: Vec<_> = before.iter().filter(|it| place.contains(it.1)).collect();
            let is_message = |id: &Id| {
                let own = [InView::Message, InView::Send, InView::Stop].map(Id::View);
                own.contains(id) || matches!(id, Id::View(InView::Unsent(..)))
            };
            let on = over.iter().find(|it| is_message(&it.0));
            assert_eq!(on, None, "{place:?}, {case}");
            if let Some((id, at)) = over.first() {
                stand(&mut window, PAST);
                window.click(*at);
                window.rest();
                assert_eq!(told(&window), None, "{case}");
                assert_eq!(under(&window, *at).as_ref(), Some(id), "{case}");
                covered += 1;
            }
        }
    }
    assert!(
        covered > 0,
        "there is room everywhere, and nothing was tried"
    );
}

/// As the page moves under it, it doesn't go to and fro.
fn it_stays_where_it_is_until_it_would_lie_over_something<D: Driver<Client>>() {
    let mut moved = 0;
    for size in [SIZES[1], SIZES[2]] {
        let mut window: D = open(size, TextSize::default(), Open::Nothing, Talk::Asking);
        refuse(&mut window);
        window.point(Point::new(size.0 * 0.7, size.1 * 0.5));
        for step in 0..120 {
            let was = told(&window).unwrap();
            window.wheel(Wheel {
                points: if step < 60 { 12.0 } else { -12.0 },
                ..Wheel::default()
            });
            window.frame();
            let is = told(&window).unwrap();
            if is != was {
                assert!(
                    !pressed(&window, was).is_empty(),
                    "{size:?}, {step}: {was:?} to {is:?}"
                );
                moved += 1;
            }
        }
    }
    assert!(moved > 0, "nothing came under it");
}

/// A press on it does nothing to what is under it, which nobody can see. It goes, and the next press there is for that. The
/// same told again is another, for a tool to hear.
fn a_press_on_what_is_told_only_ends_it<D: Driver<Client>>() {
    for is_finger in [false, true] {
        let mut window: D = open(SIZES[0], TextSize::default(), Open::Nothing, Talk::Asking);
        window.point(Point::new(1.0, 1.0));
        window.rest();
        let before = window.screen();
        let mut names = Vec::new();
        for _ in 0..2 {
            refuse(&mut window);
            stand(&mut window, PAST);
            let at = told(&window).unwrap().center();
            names.extend(window.app().places().map(|it| it.0.clone()).filter(is_told));
            for is_down in [true, false] {
                if is_finger {
                    window.finger(at, is_down);
                } else {
                    window.button(at, false, is_down);
                }
                window.frame();
            }
            window.point(Point::new(1.0, 1.0));
            window.rest();
            assert_eq!(told(&window), None);
            assert!(
                window.screen() == before,
                "it did something else: {is_finger}"
            );
        }
        assert_ne!(names[0], names[1], "a tool hears nothing of the second");
    }
}

/// A press that was on its way as it came can't be by who has read it.
fn what_came_as_a_press_was_on_its_way_stays<D: Driver<Client>>() {
    for (frames, stays) in [(1, true), (WITHIN, true), (PAST, false)] {
        let mut window: D = open(SIZES[0], TextSize::default(), Open::Nothing, Talk::Some);
        let files = Err(NoFiles::TooMany);
        window.files(Files::Dropped { files, at: None });
        window.frame();
        assert!(told(&window).is_some());
        stand(&mut window, frames - 1);
        window.button(Point::new(1.0, 1.0), false, true);
        window.frame();
        assert_eq!(told(&window).is_some(), stays, "{frames} frames");
    }
}

/// Escape takes what is on top and came last: what is told, once it has stood, and then the dialog. One that came as Escape was
/// on its way leaves it to the dialog. Where nothing is open it is for what is told at once.
fn escape_takes_it_before_what_it_lies_over<D: Driver<Client>>() {
    for (of, frames, stays) in [
        (Open::Nothing, 1, false),
        (Open::Nothing, PAST, false),
        (Open::Dialog, WITHIN, false),
        (Open::Dialog, PAST, true),
    ] {
        let mut window: D = open(SIZES[0], TextSize::default(), of, Talk::Some);
        let is_open = |window: &D| window.app().app.state().dialog().is_some();
        let files = Err(NoFiles::TooMany);
        window.files(Files::Dropped { files, at: None });
        window.frame();
        stand(&mut window, frames - 1);
        assert_eq!(
            (told(&window).is_some(), is_open(&window)),
            (true, of == Open::Dialog)
        );
        for stays in [stays, false] {
            window.press(Key::Escape, Modifiers::NONE);
            window.rest();
            let now = (told(&window), is_open(&window));
            assert_eq!(now, (None, stays), "{of:?}, {frames} frames");
        }
    }
}
