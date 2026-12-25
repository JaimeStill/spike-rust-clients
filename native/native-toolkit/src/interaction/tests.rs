//! What a round gives back, by values alone: no backend, no view and no window is needed to ask.

use super::places::{Drawn, Part};
use super::rooms::Room;
use super::scroll::Stroke;
use super::{Followed, Interaction, Next, Over, Wrote};
use crate::{Control, Event, Input, Page, Point, Rect};
use native_interface::aria::Role;
use std::time::Duration;

const PLACE: Rect = Rect {
    left: 0.0,
    top: 0.0,
    right: 100.0,
    bottom: 100.0,
};
const AT: Point = Point { x: 10.0, y: 10.0 };

/// A list with a button in it, which something may cover.
fn page<'a>(is_covered: bool) -> Page<'a, &'static str, ()> {
    let mut page = Page::default();
    page.cover(is_covered.then(|| "covered".to_owned()));
    page.open("part", Control::inert("Part", Role::Region), Vec::new());
    page.scrolls("list");
    page.add("button", Control::button("Button", ()));
    page.close();
    page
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
    let mut changed = own.begin(input);
    let rested = loop {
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
    };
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
        });
        let over = lent.over(scene, [(&"button", true)].into_iter());
        assert!(!matches!(over, Over::List(_)));
    });
    let (tree, wrote) = seen.tell(page(is_covered));
    assert!(tree.is_none(), "no tool listens");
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
