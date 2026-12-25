//! What a round gives back, by values alone: no backend, no view and no window is needed to ask.

use super::places::{Drawn, Part};
use super::rooms::Room;
use super::scroll::Stroke;
use super::{
    Acting, Changed, Followed, Interaction, Next, Over, Receipt, Rested, Round, ToldIn, Wrote,
};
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
        });
        let over = lent.over(scene, [(&"button", true)].into_iter());
        assert!(!matches!(over, Over::List(_)));
    });
    let (tree, wrote) = seen.tell(page(is_covered));
    assert!(tree.is_none(), "no tool listens");
    let Wrote::Nothing(told) = wrote else {
        panic!("nothing was written");
    };
    (strokes, told.end(page(is_covered), None))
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

/// How far whoever drives a frame brings it, and what it does with the tree.
#[derive(Clone, Copy, PartialEq)]
enum Drives {
    /// To its end, and hands the tree on.
    Whole,
    /// To its end, and drops the tree.
    DropsTree,
    /// To its end, with the receipt of an earlier frame for a tree that it drops.
    ShowsOldReceipt,
    /// Until it was shown.
    UntilShown,
}

/// A frame in which a tool listens and one list tells of itself, `last` being when it did. Gives whether the list was to tell
/// anew, and how many nodes the tool was told of.
fn told(
    own: &mut Interaction<&'static str>,
    last: &mut Option<ToldIn>,
    kept: &mut Option<Receipt>,
    drives: Drives,
) -> (Option<bool>, usize) {
    let input = Input {
        size: (100.0, 100.0),
        listener: Some(1),
        ..Input::default()
    };
    let mut is_anew = None;
    let seen = rest(own.begin(input), false).show(|lent, _| is_anew = lent.tells_anew(last));
    if drives == Drives::UntilShown {
        return (is_anew, 0);
    }
    let (tree, wrote) = seen.tell(page(false));
    let Wrote::Nothing(end) = wrote else {
        panic!("nothing was written");
    };
    let mut count = 0;
    let receipt = tree.map(|tree| tree.hand(|nodes, _| count = nodes.len()));
    let receipt = match drives {
        Drives::Whole => receipt,
        Drives::ShowsOldReceipt => kept.take(),
        Drives::DropsTree | Drives::UntilShown => {
            *kept = receipt;
            None
        }
    };
    let wanted = end.end(page(false), receipt);
    assert_eq!(wanted, None, "nothing asks for another frame");
    (is_anew, count)
}

#[test]
fn a_tree_that_never_came_to_a_tool_is_told_whole_again_with_the_lists_rows() {
    for drives in [
        Drives::DropsTree,
        Drives::ShowsOldReceipt,
        Drives::UntilShown,
    ] {
        let (mut own, mut last, mut kept) = (Interaction::default(), None, None);
        let mut frame = |drives| told(&mut own, &mut last, &mut kept, drives);
        // One whose tree is dropped, for its receipt to be there in a later one.
        let (_, whole) = frame(Drives::DropsTree);
        assert!(whole > 0, "the first tree has every node");
        assert_eq!(frame(Drives::Whole), (Some(true), whole));
        assert_eq!(frame(Drives::Whole), (Some(false), 0), "nothing changed");
        assert_eq!(frame(drives).0, Some(false));
        assert_eq!(frame(Drives::Whole), (Some(true), whole));
        assert_eq!(frame(Drives::Whole), (Some(false), 0));
    }
}

#[test]
fn a_region_that_became_a_stop_stays_one_and_the_window_rests() {
    let mut own = Interaction::default();
    let mut wanted = || {
        let input = Input::default();
        let seen = rest(own.begin(input), false).show(|_, scene| scene.show_end("list", 50.0));
        let (_, wrote) = seen.tell(page(false));
        let Wrote::Nothing(end) = wrote else {
            panic!("nothing was written");
        };
        end.end(page(false), None)
    };
    assert_eq!(
        wanted(),
        Some(Duration::ZERO),
        "it is shown as a stop in the next frame"
    );
    assert_eq!((wanted(), wanted()), (None, None));
}
