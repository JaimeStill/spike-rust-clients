//! Selecting by touch: a finger held still selects a word, its handles move each end, and the menu copies.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;

use crate::reading::{Id, Transcript, Window, change, open, painted, shown};
use native_components::Grip;
use native_markdown::{Command, Scroll, Speaker};
use native_toolkit::Point;
use native_toolkit::contract::Driver;

on_each_backend!(
    a_finger_held_still_selects_a_word_and_a_tap_does_not,
    the_handles_move_each_end_and_copy_takes_exactly_that,
);

const SIZE: (f32, f32) = (420.0, 800.0);

/// Opens it at the start of the answer.
fn opened<D: Driver<Window>>() -> D {
    let mut reading: D = open(SIZE, written());
    let start = Command::Scroll(Scroll::Start);
    change(&mut reading).asked.push(start);
    reading.frame();
    reading.rest();
    reading
}

fn written() -> Transcript {
    let mut transcript = reading::transcript();
    let message = transcript.add(Speaker::Answer);
    transcript.push(message, reading::ANSWER);
    transcript
}

/// Holds a finger still until it selects, and lifts it. Returns how many frames that took.
fn hold<D: Driver<Window>>(reading: &mut D, at: Point) -> usize {
    reading.finger(at, true);
    reading.frame();
    let mut frames = 0;
    while shown(reading).transcript.selected().is_none() && frames < 100 {
        reading.frame();
        frames += 1;
    }
    reading.finger(at, false);
    reading.frame();
    frames
}

/// Drags with a finger, in steps.
fn slide<D: Driver<Window>>(reading: &mut D, from: Point, to: Point) {
    reading.finger(from, true);
    reading.frame();
    for step in 1..=8 {
        let part = step as f32 / 8.0;
        let at = Point::new(
            from.x + (to.x - from.x) * part,
            from.y + (to.y - from.y) * part,
        );
        reading.point(at);
        reading.frame();
    }
    reading.finger(to, false);
    reading.frame();
}

/// Where a part is placed, from what an accessibility tool is told.
fn place<D: Driver<Window>>(reading: &D, grip: Grip) -> Point {
    let node = native_toolkit::node_id(&Id::Grip(grip));
    let rect = reading.told(|heard| heard.nodes[&node].bounds).unwrap();
    let middle = |from: f64, to: f64| ((from + to) / 2.0) as f32;
    Point::new(middle(rect.left, rect.right), middle(rect.top, rect.bottom))
}

fn a_finger_held_still_selects_a_word_and_a_tap_does_not<D: Driver<Window>>() {
    let mut reading: D = opened();
    let at = painted(&reading).find("three con|tracts");
    reading.finger(at, true);
    reading.frame();
    reading.finger(at, false);
    reading.frame();
    reading.rest();
    assert_eq!(shown(&reading).transcript.selected(), None);
    let frames = hold(&mut reading, at);
    assert!(frames > 0, "it selected at once");
    let selected = shown(&reading).transcript.selected();
    assert_eq!(selected.as_deref(), Some("contracts"));
}

fn the_handles_move_each_end_and_copy_takes_exactly_that<D: Driver<Window>>() {
    let mut reading: D = opened();
    let word = painted(&reading).find("three con|tracts");
    hold(&mut reading, word);
    let end = place(&reading, Grip::End);
    let to = painted(&reading).find("agree| on");
    slide(&mut reading, end, Point::new(to.x, end.y));
    let selected = shown(&reading).transcript.selected();
    assert_eq!(selected.as_deref(), Some("contracts agree"));
    let start = place(&reading, Grip::Start);
    let to = painted(&reading).find("|three con");
    slide(&mut reading, start, Point::new(to.x, start.y));
    let selected = shown(&reading).transcript.selected();
    assert_eq!(selected.as_deref(), Some("three contracts agree"));
    let before = painted(&reading).find("|three con");
    let copy = place(&reading, Grip::Copy);
    reading.copied();
    for is_down in [true, false] {
        reading.finger(copy, is_down);
        reading.frame();
    }
    assert_eq!(reading.copied().as_deref(), Some("three contracts agree"));
    assert_eq!(shown(&reading).transcript.selected(), None);
    reading.rest();
    assert_eq!(
        painted(&reading).find("|three con"),
        before,
        "the view moved"
    );
}
