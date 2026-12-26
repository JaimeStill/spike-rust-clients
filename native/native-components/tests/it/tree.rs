//! What an accessibility tool and the keyboard reach, with a long conversation mostly out of view.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{
    ANSWER, Id, Transcript, Window, arrive, change, frames, open, painted, shown, usual,
};
use egui::{Context, FullOutput, Plugin};
use native_contract::{Driver, Heard};
use native_egui::testing::Contract;
use native_interface::aria::{Bounds, NodeId, ROOT, Role};
use native_interface::{Key, Modifiers};
use native_markdown::Speaker;
use native_surface::{Point, Rect, Wheel};

on_each_backend!(
    every_block_of_two_hundred_answers_is_in_the_tree,
    what_arrives_while_much_has_moved_is_told_too,
    tab_reaches_every_link_and_back,
    a_link_that_tab_goes_to_shows_though_the_wheel_turns_in_that_frame,
    a_link_with_the_focus_stays_in_view_while_more_arrives,
    a_link_opens_by_a_click_and_not_by_a_drag,
    a_link_opens_once_while_its_key_is_held,
);

on_each_system!(escape_lets_go_of_the_selection_and_keeps_the_keyboard);

const SIZE: (f32, f32) = (820.0, 500.0);
const COPIES: usize = 200;

fn written(copies: usize, split: bool) -> Transcript {
    let mut transcript = reading::transcript();
    let mut message = transcript.add(Speaker::Answer);
    for copy in 0..copies {
        if split && copy > 0 {
            message = transcript.add(Speaker::Answer);
        }
        transcript.push(message, &linked(copy));
        transcript.push(message, "\n");
    }
    transcript
}

/// The fixture, with a link of its own.
fn linked(copy: usize) -> String {
    let linked = ANSWER.replace("(/doc/", &format!("(/copy-{copy}/"));
    assert_ne!(linked, ANSWER);
    linked
}

/// A node as a tool reads it: how deep in the messages it is, its role, words, and box in the window.
type Read = (usize, Role, String, Option<Bounds>);

/// The messages' parts, in order.
fn read(heard: &Heard) -> Vec<Read> {
    let mut read = Vec::new();
    walk(heard, ROOT, (0.0, 0.0), None, &mut read);
    read
}

/// Reads what is in a node, with its depth in the messages where it's in them.
fn walk(heard: &Heard, id: NodeId, around: (f64, f64), depth: Option<usize>, read: &mut Vec<Read>) {
    let node = &heard.nodes[&id];
    let (x, y) = node.offset.unwrap_or_default();
    let within = (around.0 + x, around.1 + y);
    if let Some(depth) = depth {
        let words = node
            .label
            .as_deref()
            .or(node.value.as_deref())
            .unwrap_or_default();
        let place = node.bounds.map(|it| Bounds {
            left: it.left + within.0,
            top: it.top + within.1,
            right: it.right + within.0,
            bottom: it.bottom + within.1,
        });
        read.push((depth, node.role, words.to_owned(), place));
    }
    let inner = match depth {
        Some(depth) => Some(depth + 1),
        None => (node.role == Role::Log).then_some(0),
    };
    for child in &node.children {
        walk(heard, *child, within, inner, read);
    }
}

fn words(reading: &impl Driver<Window>) -> Vec<(usize, Role, String)> {
    let read = reading.told(read).into_iter();
    read.map(|(depth, role, words, _)| (depth, role, words))
        .collect()
}

fn every_block_of_two_hundred_answers_is_in_the_tree<D: Driver<Window>>() {
    for split in [false, true] {
        let mut reading = open::<D>(SIZE, written(COPIES, split));
        frames(&mut reading, 60);
        let all = words(&reading);
        // Sections stand in larger ones where there are many: a block's depth is counted from the one it is in.
        let mut within = 0;
        let mut blocks = Vec::new();
        for (index, (depth, role, words)) in all.into_iter().enumerate() {
            assert_eq!(index == 0, depth == 0);
            match role {
                Role::Article => assert_eq!(depth, 1),
                Role::Section => within = depth + 1,
                _ => blocks.push((depth - within, role, words)),
            }
        }
        assert_eq!(blocks.len() % COPIES, 0);
        let each = blocks.len() / COPIES;
        for copy in blocks.chunks(each) {
            assert_eq!(copy, &blocks[..each]);
        }
        let first: Vec<String> = blocks[..each]
            .iter()
            .map(|(depth, role, words)| {
                format!("{}{role:?} {words}", "  ".repeat(*depth))
                    .trim_end()
                    .to_owned()
            })
            .collect();
        assert_eq!(first.join("\n"), TREE);
    }
}

const TREE: &str = "Heading Retention of shipment records
Paragraph
  Text The three contracts agree on the minimum period but differ on when it starts. The short version: keep every record for seven years, counted from the date of delivery.
Heading What each contract says
ListItem
  Text 1. The carrier agreement counts from the date of delivery.
ListItem
  Text 2. The warehouse agreement counts from the date of invoice, which is usually later.
ListItem
  Text • It excludes damaged goods.
ListItem
  Text • It includes returns, see section 4.2.
ListItem
  Text 3. The customs agreement names no starting date.
Table
  Row
    ColumnHeader Contract
    ColumnHeader Period
    ColumnHeader Starts
  Row
    Cell Carrier
    Cell 7 years
    Cell Delivery
  Row
    Cell Warehouse
    Cell 7 years
    Cell Invoice
  Row
    Cell Customs
    Cell 5 years
    Cell Not stated
Blockquote
  Text Records shall be retained in a form that permits their reproduction without loss.
Paragraph
  Text A query that finds the affected records:
Code
  Text SELECT id, delivered_at
FROM shipments
WHERE delivered_at < now() - interval '7 years'
ORDER BY delivered_at; -- the oldest first, with a comment long enough that this line must wrap or scroll
Paragraph
  Text The warehouse text also covers accented and non-Latin names, such as Müller, Øresund, 東京倉庫, and Владивосток. See
  Link the carrier agreement
  Text  for the full wording.";

#[test]
fn a_tree_told_in_parts_is_the_one_told_whole() {
    let mut reading = open::<Contract<_>>(SIZE, written(3, true));
    let text: Vec<char> = linked(3).chars().collect();
    let message = change(&mut reading).transcript.add(Speaker::Answer);
    for (count, piece) in text.chunks(12).enumerate() {
        let piece: String = piece.iter().collect();
        change(&mut reading).transcript.push(message, &piece);
        if count % 5 == 0 {
            // egui throws this pass away.
            reading.window.ctx.request_discard("a test");
        }
        match count {
            20 => {
                let theme = shown(&reading).theme.clone();
                change(&mut reading).theme = theme.with_text(18.0);
            }
            30 => reading.resize((400.0, 500.0)),
            40 => change(&mut reading).theme = usual(true),
            50 => drop(reading.window.set_pixels_per_point(1.5)),
            _ => {}
        }
        reading.frame();
    }
    change(&mut reading).transcript.push(message, "\n");
    frames(&mut reading, 150);
    let mut fresh = open::<Contract<_>>((400.0, 500.0), written(4, true));
    change(&mut fresh).theme = usual(true);
    fresh.window.set_pixels_per_point(1.5);
    frames(&mut fresh, 150);
    let parts = reading.told(read);
    let whole = fresh.told(read);
    assert_eq!(parts.len(), whole.len());
    for (a, b) in parts.iter().zip(&whole) {
        assert_eq!((a.0, a.1, &a.2), (b.0, b.1, &b.2));
        // A part of a block has a place once it was in view; a block always has one.
        if (1..4).contains(&a.0) {
            let (a, b) = (a.3.unwrap(), b.3.unwrap());
            let off = [
                a.left - b.left,
                a.top - b.top,
                a.right - b.right,
                a.bottom - b.bottom,
            ];
            assert!(off.iter().all(|off| off.abs() < 0.6), "{a:?} {b:?}");
        }
    }
}

fn what_arrives_while_much_has_moved_is_told_too<D: Driver<Window>>() {
    let mut reading = open::<D>(SIZE, written(60, false));
    for width in [700.0, 420.0, 900.0] {
        reading.resize((width, 500.0));
        for piece in linked(60).split_inclusive(' ') {
            change(&mut reading).transcript.push(0, piece);
            reading.frame();
        }
        change(&mut reading).transcript.push(0, "\n\n");
    }
    let links = words(&reading)
        .into_iter()
        .filter(|(_, role, _)| *role == Role::Link);
    assert_eq!(links.count(), 63);
}

/// The words of what a tool is told has the keyboard, and what it leads to.
fn focused(reading: &impl Driver<Window>) -> (String, Option<String>) {
    reading.told(|heard| {
        let node = &heard.nodes[&heard.focus.unwrap()];
        let name = node.label.clone().unwrap_or_default().into();
        (name, node.url.clone())
    })
}

fn tab(reading: &mut impl Driver<Window>, back: bool) {
    reading.tab(back);
    reading.frame();
}

fn tab_reaches_every_link_and_back<D: Driver<Window>>() {
    for split in [false, true] {
        let mut reading = open::<D>(SIZE, written(COPIES, split));
        // The first key shows where the focus is, and it is never nowhere from then on.
        reading.press(Key::Home, Modifiers::NONE);
        reading.frame();
        assert_eq!(focused(&reading).0, "Conversation");
        for copy in 0..COPIES {
            tab(&mut reading, false);
            let (words, target) = focused(&reading);
            assert_eq!(words, "the carrier agreement");
            let target = target.unwrap();
            assert!(
                target.starts_with(&format!("/copy-{copy}/")),
                "{target} at {copy}"
            );
            let view = Rect::sized(Point::ZERO, SIZE.0, SIZE.1);
            let at = painted(&reading).find("the carrier agreement");
            assert!(view.contains(at), "{at:?}");
            reading.press(Key::Enter, Modifiers::NONE);
            assert_eq!(shown(&reading).opened.last(), Some(&target));
            assert_eq!(shown(&reading).opened.len(), copy + 1);
        }
        for copy in (0..COPIES - 1).rev() {
            tab(&mut reading, true);
            let (_, target) = focused(&reading);
            assert!(target.unwrap().starts_with(&format!("/copy-{copy}/")));
        }
        tab(&mut reading, true);
        assert_eq!(focused(&reading).0, "Conversation");
    }
}

/// A slow frame has both. The person who has just gone to it sees it, whichever way they turned.
fn a_link_that_tab_goes_to_shows_though_the_wheel_turns_in_that_frame<D: Driver<Window>>() {
    for points in [-2000.0, -200.0, 200.0, 2000.0] {
        let mut reading = open::<D>(SIZE, written(COPIES, false));
        reading.press(Key::Home, Modifiers::NONE);
        for _ in 0..3 {
            tab(&mut reading, false);
        }
        reading.point(Point::new(SIZE.0 / 2.0, SIZE.1 / 2.0));
        reading.frame();
        reading.tab(false);
        reading.wheel(Wheel { points, lines: 0.0 });
        reading.frame();
        let focus = reading.app().focus().copied();
        assert!(
            focus.is_some_and(|it| reading.app().whole(&it).is_some()),
            "a turn by {points}: it's on {focus:?}, out of view"
        );
        assert!(focused(&reading).1.unwrap().starts_with("/copy-3/"));
    }
}

fn a_link_with_the_focus_stays_in_view_while_more_arrives<D: Driver<Window>>() {
    // One answer that fills the view already, and one that doesn't yet.
    for lines in [30, 1] {
        for by_click in [false, true] {
            let mut transcript = reading::transcript();
            let message = transcript.add(Speaker::Answer);
            let text = "A line.\n\n".repeat(lines) + "See [the agreement](/doc/1).\n\n";
            transcript.push(message, &text);
            let mut reading: D = open(SIZE, transcript);
            frames(&mut reading, 5);
            let at = painted(&reading).find("the agree|ment");
            if by_click {
                reading.click(at);
            } else {
                arrive(&mut reading);
                reading.tab(false);
                reading.frame();
            }
            for _ in 0..40 {
                change(&mut reading)
                    .transcript
                    .push(message, "More of it.\n\n");
                frames(&mut reading, 2);
            }
            let focus = reading.app().focus().copied();
            let link = focus.filter(|it| matches!(it, Id::Link(_)));
            assert!(
                link.is_some_and(|it| reading.app().whole(&it).is_some()),
                "after {lines} lines, by a click: {by_click}, it's on {focus:?}"
            );
        }
    }
}

fn a_link_opens_by_a_click_and_not_by_a_drag<D: Driver<Window>>() {
    let mut reading = open::<D>(SIZE, written(2, false));
    let at = painted(&reading).find("carrier agr|eement for");
    reading.click(at);
    assert_eq!(shown(&reading).opened.len(), 1);
    assert_eq!(focused(&reading).0, "the carrier agreement");
    reading.drag(at, at.moved(-40.0, 0.0));
    assert_eq!(shown(&reading).opened.len(), 1);
}

fn escape_lets_go_of_the_selection_and_keeps_the_keyboard<D: Driver<Window>>() {
    let mut reading = open::<D>(SIZE, written(2, false));
    arrive(&mut reading);
    reading.select_all();
    assert!(shown(&reading).transcript.selected().is_some());
    reading.press(Key::Escape, Modifiers::NONE);
    assert_eq!(shown(&reading).transcript.selected(), None);
    assert_eq!(focused(&reading).0, "Conversation");
}

fn a_link_opens_once_while_its_key_is_held<D: Driver<Window>>() {
    let mut reading = open::<D>(SIZE, written(2, false));
    arrive(&mut reading);
    tab(&mut reading, false);
    for _ in 0..3 {
        reading.key(Key::Enter, Modifiers::NONE, true);
        reading.frame();
    }
    assert_eq!(shown(&reading).opened.len(), 1);
}

/// Counts the nodes that each pass tells.
#[derive(Default)]
struct Counting(Vec<usize>);

impl Plugin for Counting {
    fn debug_name(&self) -> &'static str {
        "counting"
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        let update = output.platform_output.accesskit_update.as_ref();
        self.0.extend(update.map(|update| update.nodes.len()));
    }
}

#[test]
fn a_change_of_look_does_not_tell_everything_anew() {
    let mut reading = open::<Contract<_>>(SIZE, written(COPIES, false));
    let ctx = reading.window.ctx.clone();
    ctx.add_plugin(Counting::default());
    for text in [15.0, 18.0] {
        let dark = !shown(&reading).theme.dark;
        change(&mut reading).theme = usual(dark).with_text(text);
        for frame in 0..3 {
            if frame == 1 {
                // As panels do that come out at another size than they had.
                ctx.request_discard("a test");
            }
            reading.frame();
        }
    }
    let told = ctx.plugin::<Counting>().lock().0.clone();
    assert!(told.len() >= 6, "{told:?}");
    assert!(told.iter().all(|nodes| *nodes < 400), "{told:?}");
    assert!(told.iter().sum::<usize>() > 0, "{told:?}");
}
