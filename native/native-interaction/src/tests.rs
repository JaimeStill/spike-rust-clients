//! What a round gives back, by values alone: no backend, no view and no window is needed to ask.

use super::places::{Drawn, Part};
use super::rooms::Room;
use super::scroll::Stroke;
use super::{Acting, Changed, Followed, Interaction, Next, Over, Rested, Round, ToldIn, Wrote};
use crate::{Page, Pressing};
use native_interface::aria::Role;
use native_interface::{Control, Key, Press};
use native_surface::DOUBLE_CLICK;
use native_surface::{Event, Input, Point, Rect};
use std::time::Duration;

const PLACE: Rect = Rect {
    left: 0.0,
    top: 0.0,
    right: 100.0,
    bottom: 100.0,
};
const AT: Point = Point { x: 10.0, y: 10.0 };

/// A list with a button in it and one after it, which something may cover. Letters stand for arrows.
fn page<'a>(is_covered: bool) -> Page<'a, &'static str, ()> {
    let mut page = Page::default();
    page.cover(is_covered.then(|| "covered".to_owned()));
    page.open("part", Control::inert("Part", Role::Region), Vec::new());
    page.scrolls("list");
    page.add("button", Control::button("Button", ()));
    page.close();
    page.add("after", Control::button("After", ()));
    page.steers = true;
    page
}

/// Goes through all that happened in a frame.
fn rest<'a>(
    mut changed: Round<'a, &'static str, Changed<Acting>>,
    is_covered: bool,
) -> Round<'a, &'static str, Rested> {
    loop {
        let acting = match changed.follow(page(is_covered), Vec::new()) {
            Followed::Landed((), round) => {
                changed = round;
                continue;
            }
            Followed::Stays(round) => round,
        };
        match acting.next(page(is_covered)) {
            Next::Command((), round) | Next::Focus(round) => changed = round,
            Next::Rest(round) => break round,
        }
    }
}

/// One frame at a time, with what happened in it. The button has a hint that waits. Gives what was done to the list, and in
/// what time another frame is wanted.
fn frame(
    own: &mut Interaction<&'static str>,
    (time, events): (f64, Vec<Event>),
    (is_covered, drags): (bool, bool),
) -> (Option<Vec<Stroke>>, Option<Duration>) {
    let input = Input {
        size: (100.0, 100.0),
        time,
        held: true,
        events,
        ..Input::default()
    };
    let rested = rest(own.begin(input), is_covered);
    let mut strokes = None;
    let seen = rested.show(|lent, scene| {
        strokes = lent.strokes("list", PLACE, PLACE);
        scene.place(Drawn {
            id: "button",
            rect: PLACE,
            shown: PLACE,
            part: Part::Whole,
            drags,
            handle: drags,
        });
        scene.show_room(Room {
            list: "list",
            rect: PLACE,
            above: 0.0,
            below: 50.0,
            by_hand: 0.0,
        });
        let over = lent.over(scene, [(&"button", true)].into_iter());
        assert!(!matches!(over, Over::List(_)));
    });
    let wrote = seen.tell(page(is_covered), |_, _| panic!("no tool listens"));
    let Wrote::Nothing(told) = wrote else {
        panic!("nothing was written");
    };
    (strokes, told.end(page(is_covered)))
}

fn down() -> Event {
    Event::Down {
        at: AT,
        touch: true,
        shift: false,
    }
}

#[test]
fn a_hint_that_waits_asks_for_the_frame_that_it_shows_in() {
    let mut own = Interaction::default();
    frame(&mut own, (0.0, Vec::new()), (false, false));
    let (_, wanted) = frame(&mut own, (1.0, vec![Event::Moved(AT)]), (false, false));
    assert_eq!(wanted, Some(Duration::from_millis(500)));
    let (_, wanted) = frame(&mut own, (1.25, Vec::new()), (false, false));
    assert_eq!(wanted, Some(Duration::from_millis(250)));
    let (_, wanted) = frame(&mut own, (1.5, Vec::new()), (false, false));
    assert_eq!(wanted, None);
}

#[test]
fn a_finger_scrolls_a_list_but_where_it_drags_something_in_it() {
    for drags in [false, true] {
        let mut own = Interaction::default();
        frame(&mut own, (0.0, Vec::new()), (false, drags));
        let (strokes, _) = frame(&mut own, (1.0, vec![down()]), (false, drags));
        let strokes = strokes.unwrap_or_default();
        let scrolls = !drags;
        assert!(
            strokes.contains(&Stroke::Down { at: AT, scrolls }),
            "{strokes:?}"
        );
    }
}

#[test]
fn a_list_that_is_covered_is_told_of_no_stroke() {
    let mut own = Interaction::default();
    frame(&mut own, (0.0, Vec::new()), (false, false));
    let (strokes, _) = frame(&mut own, (1.0, vec![Event::Moved(AT)]), (true, false));
    assert_eq!(strokes, None);
}

/// A frame in which a tool listens and one list tells of itself, `last` being when it did. Gives whether the list was to tell
/// anew, and how many nodes the tool was told of: none where the frame is dropped once it was shown.
fn told(
    own: &mut Interaction<&'static str>,
    last: &mut Option<ToldIn>,
    is_dropped: bool,
) -> (Option<bool>, usize) {
    let input = Input {
        size: (100.0, 100.0),
        listener: Some(1),
        ..Input::default()
    };
    let (mut is_anew, mut count) = (None, 0);
    let seen = rest(own.begin(input), false).show(|lent, _| is_anew = lent.tells_anew(last));
    if !is_dropped {
        let Wrote::Nothing(end) = seen.tell(page(false), |nodes, _| count = nodes.len()) else {
            panic!("nothing was written");
        };
        assert_eq!(end.end(page(false)), None, "nothing asks for another frame");
    }
    (is_anew, count)
}

#[test]
fn a_tool_that_a_frame_never_came_to_is_told_all_again_with_the_lists_rows() {
    let (mut own, mut last) = (Interaction::default(), None);
    let mut frame = |is_dropped| told(&mut own, &mut last, is_dropped);
    let (is_anew, whole) = frame(false);
    assert!(is_anew == Some(true) && whole > 0, "the first tells all");
    assert_eq!(frame(false), (Some(false), 0), "nothing changed");
    assert_eq!(frame(true), (Some(false), 0));
    assert_eq!(frame(false), (Some(true), whole));
    assert_eq!(frame(false), (Some(false), 0));
}

#[test]
fn a_region_that_became_a_stop_stays_one_and_the_window_rests() {
    let mut own = Interaction::default();
    let mut wanted = || {
        let input = Input::default();
        let seen = rest(own.begin(input), false).show(|_, scene| scene.show_end("list", 50.0));
        let Wrote::Nothing(end) = seen.tell(page(false), |_, _| {}) else {
            panic!("nothing was written");
        };
        end.end(page(false))
    };
    assert_eq!(
        wanted(),
        Some(Duration::ZERO),
        "it is shown as a stop in the next frame"
    );
    assert_eq!((wanted(), wanted()), (None, None));
}

#[test]
fn a_list_under_the_pointer_is_told_to_show_what_is_in_it_larger_but_not_where_it_is_covered() {
    let zoom = Event::Zoom { by: 2.0, at: AT };
    let told = Stroke::Zoom { by: 2.0, at: AT };
    let mut own = Interaction::default();
    frame(&mut own, (0.0, vec![Event::Moved(AT)]), (false, false));
    let (strokes, _) = frame(&mut own, (1.0, vec![zoom.clone()]), (false, false));
    assert!(strokes.unwrap().contains(&told));
    let (strokes, _) = frame(&mut own, (2.0, vec![zoom.clone()]), (true, false));
    assert_eq!(strokes, None);
    let away = Event::Moved(Point::new(500.0, 500.0));
    let (strokes, _) = frame(&mut own, (3.0, vec![away, zoom]), (false, false));
    assert!(!strokes.unwrap().contains(&told));
}

/// How a press stands in a frame at this time, in which this happened.
fn pressing(
    own: &mut Interaction<&'static str>,
    (time, held): (f64, bool),
    events: Vec<Event>,
) -> Pressing {
    let input = Input {
        time,
        held,
        events,
        ..Input::default()
    };
    own.begin(input).pressing()
}

/// It ends as the pointer lets go, whether the window is told of that, as of a release that lies out of it, or only that the
/// button is no longer down. Where the window lost the pointer, and the system goes on saying that it's down, it has ended too.
#[test]
fn a_press_that_ends_out_of_the_window_ends_there_too() {
    let out = Point { x: -50.0, y: 400.0 };
    let ends = [
        ("a release out of it", false, vec![Event::Up(out)]),
        ("a button that is up", false, Vec::new()),
        ("a pointer that is lost", true, vec![Event::Lost]),
    ];
    for (case, held, events) in ends {
        let mut own = Interaction::default();
        assert!(!pressing(&mut own, (0.0, false), Vec::new()).is_on());
        assert!(pressing(&mut own, (1.0, true), vec![down()]).is_on());
        let left = vec![Event::Moved(out), Event::Left];
        let there = pressing(&mut own, (9.0, true), left);
        assert_eq!((there.is_on(), there.left()), (true, None), "{case}");
        let ended = pressing(&mut own, (10.0, held), events);
        assert!(ended.is_on(), "{case}: a second may follow");
        assert!(
            ended
                .left()
                .is_some_and(|it| it <= Duration::from_secs_f64(DOUBLE_CLICK + 0.002))
        );
        let then = pressing(&mut own, (10.0 + DOUBLE_CLICK - 0.01, held), Vec::new());
        assert!(then.is_on() && then.left() < ended.left(), "{case}");
        let after = pressing(&mut own, (10.0 + DOUBLE_CLICK + 0.01, held), Vec::new());
        assert_eq!((after.is_on(), after.left()), (false, None), "{case}");
    }
}

/// One that begins and ends between two frames is one all the same.
#[test]
fn a_press_within_one_frame_lasts_as_long_as_a_second_can_come() {
    let mut own = Interaction::default();
    let tap = pressing(&mut own, (1.0, false), vec![down(), Event::Up(AT)]);
    assert!(tap.is_on() && tap.left().is_some());
    assert!(pressing(&mut own, (1.0 + DOUBLE_CLICK - 0.01, false), Vec::new()).is_on());
    assert!(!pressing(&mut own, (1.0 + DOUBLE_CLICK + 0.01, false), Vec::new()).is_on());
}

/// Whoever gets about by the keyboard has left the pointer. A letter, a key that was down all along and a press that isn't over
/// say no such thing, and a press after the key counts anew.
#[test]
fn no_second_press_comes_once_a_person_gets_about_by_the_keyboard() {
    let key = |key, repeated| {
        let press = Press::from(key);
        Event::Key(Press { repeated, ..press })
    };
    let tab = || Event::Tab { back: false };
    let cases = [
        ("Tab", vec![tab()], false),
        ("an arrow", vec![key(Key::Down, false)], false),
        ("Enter", vec![key(Key::Enter, false)], false),
        ("Space", vec![key(Key::Space, false)], false),
        ("Escape", vec![key(Key::Escape, false)], true),
        ("a letter", vec![key(Key::Char('a'), false)], true),
        ("an arrow held", vec![key(Key::Down, true)], true),
        (
            "a press after Tab",
            vec![tab(), down(), Event::Up(AT)],
            true,
        ),
    ];
    for (case, events, is_on) in cases {
        let mut own = Interaction::default();
        pressing(&mut own, (1.0, false), vec![down(), Event::Up(AT)]);
        let after = pressing(&mut own, (1.1, false), events);
        assert_eq!(after.is_on(), is_on, "{case}");
    }
    let mut own = Interaction::default();
    pressing(&mut own, (1.0, true), vec![down()]);
    assert!(pressing(&mut own, (1.1, true), vec![tab()]).is_on(), "down");
    // They let go in the frame of the Tab, or in the next: it is the end of a press either way.
    let let_go = vec![tab(), Event::Up(AT)];
    assert!(pressing(&mut own, (1.2, false), let_go).is_on(), "let go");
}

/// Whoever gets about by a letter that stands for an arrow has left the pointer as well.
#[test]
fn no_second_press_comes_once_a_letter_stood_for_an_arrow() {
    let is_on = |key| {
        let mut own = Interaction::default();
        frame(&mut own, (0.0, Vec::new()), (false, false));
        pressing(&mut own, (1.0, false), vec![down(), Event::Up(AT)]);
        pressing(&mut own, (1.1, false), vec![Event::Key(Press::from(key))]).is_on()
    };
    assert!(!is_on(Key::Down));
    assert!(!is_on(Key::Char('j')));
    assert!(is_on(Key::Char('a')));
}

/// The first Tab stays where the focus was put, for nobody has seen it there yet, and an arrow before it changes nothing in that.
/// Neither does a letter that stands for one, though its key types it.
#[test]
fn a_letter_that_stood_for_an_arrow_types_nothing() {
    let key = |key| Event::Key(Press::from(key));
    let after = |mut events: Vec<Event>| {
        let mut own = Interaction::default();
        events.push(Event::Tab { back: false });
        frame(&mut own, (0.0, events), (false, false));
        own.focus().copied()
    };
    assert_eq!(after(vec![key(Key::Down)]), Some("button"));
    let letter = |letter: char| vec![key(Key::Char(letter)), Event::Text(letter.to_string())];
    assert_eq!(after(letter('j')), Some("button"));
    assert_eq!(after(letter('a')), Some("after"));
}
