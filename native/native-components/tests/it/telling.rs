//! A long text as an accessibility tool is told of it: a share in each frame, from the view outwards, with a word where
//! more follows, so that no tool takes the end of what it was told for the end of the text.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{Window, change, frames, open, shown};
use native_components::{Command, Scroll};
use native_markdown::{Document, Form, Speaker};
use native_own::Window as Own;
use native_toolkit::ROOT;
use native_toolkit::contract::{Driver, Heard};
use native_toolkit::controls::aria::{Node, NodeId, Role};
use std::sync::Arc;

on_each_backend!(
    a_long_text_is_told_a_share_a_frame_from_the_view_outwards,
    what_a_tool_hears_first_is_where_a_person_goes,
);

const SIZE: (f32, f32) = (820.0, 500.0);
const MORE: &str = "More of it follows in a moment.";
/// The most nodes that stand in one, as the system's library counts them, which sees through a plain one and compares each
/// with every other: 32 of a block's own, as many parts of the rest of it, and words on what follows.
const MOST: usize = 72;

/// Texts of this many numbered lines: as many paragraphs, one block of code, one paragraph, and one table.
fn texts(lines: usize) -> [String; 4] {
    let each = |line: &dyn Fn(usize) -> String| (0..lines).map(line).collect::<String>();
    [
        each(&|line| format!("n{line}\n\n")),
        format!("```\n{}```\n", each(&|line| format!("n{line}\n"))),
        each(&|line| format!("n{line} and other words to go on with\n")),
        "|a|b|\n|-|-|\n".to_owned() + &each(&|line| format!("|n{line}|x|\n")),
    ]
}

fn say(reading: &mut impl Driver<Window>, text: &str) {
    let document = Document::read_all(Form::Markdown, text.to_owned(), usize::MAX, || true);
    let document = Arc::new(document.unwrap());
    change(reading).transcript.show_document(0, document);
}

fn said<D: Driver<Window>>(text: &str) -> D {
    let mut transcript = reading::transcript();
    transcript.add(Speaker::Nobody);
    let mut reading = open::<D>(SIZE, transcript);
    say(&mut reading, text);
    reading
}

fn seen_in(heard: &Heard, id: NodeId) -> usize {
    let children = heard.nodes[&id].children.iter();
    let each = children.map(|child| match heard.nodes[child].role {
        Role::Generic => seen_in(heard, *child),
        _ => 1,
    });
    each.sum()
}

/// Shows frames until nothing is left to measure or to tell.
fn rest(reading: &mut impl Driver<Window>) {
    for _ in 0..3000 {
        reading.frame();
        if reading.is_resting() {
            return;
        }
    }
    panic!("it never rests");
}

/// The numbers a tool reads on from one to the next, `None` where it is told that more follows.
fn told(heard: &Heard) -> Vec<Option<usize>> {
    fn walk(heard: &Heard, id: NodeId, told: &mut Vec<Option<usize>>) {
        let node = &heard.nodes[&id];
        let count = seen_in(heard, id);
        assert!(count <= MOST, "{count} in a {:?}", node.role);
        let words = node.label.as_deref().or(node.value.as_deref());
        let words = words.unwrap_or_default();
        if words == MORE {
            told.push(None);
        }
        let words = words.split_whitespace();
        let numbers = words.filter_map(|word| word.strip_prefix('n')?.parse().ok());
        told.extend(numbers.map(Some));
        for child in &node.children {
            walk(heard, *child, told);
        }
    }
    let mut all = Vec::new();
    walk(heard, ROOT, &mut all);
    all
}

/// That wherever a number is followed by another than the next, a tool is told that more follows. Returns how many it knows.
fn assert_no_false_end(told: &[Option<usize>], lines: usize) -> usize {
    let mut next = Some(0);
    for number in told {
        if let (Some(next), Some(number)) = (next, number) {
            assert_eq!(*number, next, "a tool isn't told what is missing");
        }
        next = number.map(|number| number + 1);
    }
    assert!(next.is_none_or(|next| next == lines), "it ends at {next:?}");
    told.iter().flatten().count()
}

fn a_long_text_is_told_a_share_a_frame_from_the_view_outwards<D: Driver<Window>>() {
    const LINES: usize = 40_000;
    for text in texts(LINES) {
        let mut reading = said::<D>(&text);
        let (mut known, mut count) = (0, 0);
        while known < LINES {
            let before = reading.told(|heard| heard.sent);
            reading.frame();
            let sent = reading.told(|heard| heard.sent) - before;
            assert!(sent < 1200, "{sent} nodes in a frame");
            if count % 40 == 0 || known > LINES - 2000 {
                let now = assert_no_false_end(&reading.told(told), LINES);
                assert!(now > known || now == LINES, "it stays at {now}");
                known = now;
            }
            count += 1;
        }
        assert!(reading.told(told).iter().all(Option::is_some), "{count}");
    }
}

fn what_a_tool_hears_first_is_where_a_person_goes<D: Driver<Window>>() {
    const LINES: usize = 40_000;
    // The others are fewer pieces than a frame or two tell.
    let [paragraphs, _, _, table] = texts(LINES);
    for text in [paragraphs, table] {
        let mut reading = said::<D>(&text);
        reading.frame();
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::Start));
        frames(&mut reading, 2);
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::End));
        frames(&mut reading, 2);
        let told = reading.told(told);
        let known = assert_no_false_end(&told, LINES);
        assert!(known < LINES / 2, "{known}");
        assert_eq!(told.last(), Some(&Some(LINES - 1)));
        assert_eq!(told.first(), Some(&Some(0)));
        // What was passed over is told too.
        for _ in 0..3000 {
            if reading.is_resting() {
                break;
            }
            reading.frame();
        }
        let whole = reading.told(self::told);
        assert_eq!(assert_no_false_end(&whole, LINES), LINES);
    }
}

/// That a tool knows each node, once all is at rest, as one does that comes to the same text in the same window.
fn assert_as_fresh(reading: &mut Own<Window>, text: &str, size: (f32, f32)) {
    let mut fresh = said::<Own<_>>(text);
    fresh.resize(size);
    change(&mut fresh).theme = shown(reading).theme.clone();
    for window in [&mut *reading, &mut fresh] {
        rest(window);
        let start = Command::Scroll(Scroll::Start);
        change(window).asked.push(start);
        rest(window);
    }
    let fresh = fresh.told(|heard| heard.nodes.clone());
    reading.told(|heard| {
        for (id, node) in &fresh {
            let own = &heard.nodes[id];
            // What is in a row has places only once it was in view.
            let is_inside = node.offset.is_none();
            if is_inside && (own.bounds.is_none() || node.bounds.is_none()) {
                continue;
            }
            let stands = |it: &Node| (it.role, it.offset, it.bounds);
            assert_eq!(stands(own), stands(node), "{:?}", node.value);
        }
    });
}

/// In a narrower window one line of many wraps, far above the view, and is measured long after a tool was told of all: the
/// rows after it move, the block it is in ends lower, and where none wraps the groups are narrower still.
#[test]
fn what_moves_out_of_view_is_told_where_it_stands_then() {
    let long = "words to go on with ".repeat(6);
    let [each, code, ..] = texts(700);
    let texts = [
        each.clone(),
        each.replacen("n9\n", &format!("n9 {long}\n"), 1),
        code.replacen("n40\n", &format!("n40 {long}\n"), 1),
    ];
    for text in texts {
        let mut reading = said::<Own<_>>(&text);
        rest(&mut reading);
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::End));
        rest(&mut reading);
        let narrow = (500.0, SIZE.1);
        reading.resize(narrow);
        assert_as_fresh(&mut reading, &text, narrow);
    }
}

/// What a tool wasn't told of yet is still told when something comes after it.
#[test]
fn a_message_that_comes_meanwhile_keeps_nothing_before_it_untold() {
    const LINES: usize = 9000;
    let mut reading = said::<Own<_>>(&texts(LINES)[0]);
    frames(&mut reading, 3);
    assert!(reading.told(told).contains(&None));
    change(&mut reading).transcript.add(Speaker::Nobody);
    rest(&mut reading);
    let whole = reading.told(told);
    assert_eq!(assert_no_false_end(&whole, LINES), LINES);
    assert!(!whole.contains(&None));
}

/// Whatever comes and goes meanwhile, a tool is never told of a node in two places, or of one that isn't there, which the
/// driver sees to, nor of an end that isn't one, and what it knows in the end is what a fresh one is told.
#[test]
fn whatever_shows_meanwhile_a_tool_ends_with_all_of_it() {
    comes_and_goes(3);
}

fn comes_and_goes(rounds: usize) {
    let mut seed = 7_u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for _ in 0..rounds {
        let mut reading = said::<Own<_>>("n0\n");
        let mut lines = 1;
        let mut shows = String::new();
        let mut size = SIZE;
        for _ in 0..25 {
            match next(6) {
                0 | 1 => {
                    lines = [1, 40, 700, 1100, 3000, 9000][next(6)] + next(40);
                    shows = texts(lines)[next(4)].clone();
                    say(&mut reading, &shows);
                }
                2 => change(&mut reading)
                    .asked
                    .push(Command::Scroll(Scroll::End)),
                3 => change(&mut reading)
                    .asked
                    .push(Command::Scroll(Scroll::Start)),
                4 => {
                    size.0 = [400.0, 820.0, 1100.0][next(3)];
                    reading.resize(size);
                }
                _ => {
                    change(&mut reading).theme = shown(&reading)
                        .theme
                        .clone()
                        .with_text(12.0 + next(9) as f32)
                }
            }
            for _ in 0..next(4) {
                reading.frame();
                assert_no_false_end(&reading.told(told), lines);
            }
        }
        if shows.is_empty() {
            continue;
        }
        assert_as_fresh(&mut reading, &shows, size);
        let whole = reading.told(told);
        assert_eq!(assert_no_false_end(&whole, lines), lines);
        assert!(whole.iter().all(Option::is_some));
    }
}

/// The same for longer: a stress test (STANDARDS C10), run in release.
mod stress {
    #[test]
    #[ignore = "long, in release"]
    fn whatever_shows_meanwhile_for_long_a_tool_ends_with_all_of_it() {
        super::comes_and_goes(40);
    }
}
