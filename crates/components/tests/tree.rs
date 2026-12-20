//! What an accessibility tool and the keyboard reach, with a long conversation mostly out of view.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod reading;

use eframe::egui::accesskit::Role;
use eframe::egui::{Context, FullOutput, Key, Modifiers, Plugin, Rect, Vec2, vec2};
use egui_kittest::kittest::NodeT as _;
use native_components::{Theme, Transcript};
use native_markdown::Speaker;
use reading::{ANSWER, Reading, key, move_to, open, painted, press};

const SIZE: Vec2 = vec2(820.0, 500.0);
const COPIES: usize = 200;

fn written(copies: usize, split: bool) -> Transcript {
    let mut transcript = Transcript::new("test");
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
    let linked = ANSWER.replace("(item:", &format!("(copy-{copy}:"));
    assert_ne!(linked, ANSWER);
    linked
}

/// The messages' parts as a tool reads them, each with its depth, role, words, and place.
fn read(reading: &Reading) -> Vec<(usize, Role, String, Option<Rect>)> {
    let root = reading.root();
    let nodes: Vec<_> = root.children_recursive().collect();
    let log = nodes
        .iter()
        .find(|node| node.accesskit_node().role() == Role::Log);
    let mut read = Vec::new();
    walk(log.unwrap(), 0, &mut read);
    read
}

fn walk(
    node: &egui_kittest::Node<'_>,
    depth: usize,
    read: &mut Vec<(usize, Role, String, Option<Rect>)>,
) {
    for child in node.children() {
        let inner = child.accesskit_node();
        let words = inner.label().or_else(|| inner.value()).unwrap_or_default();
        let place = inner.bounding_box().map(|_| child.rect());
        read.push((depth, inner.role(), words, place));
        walk(&child, depth + 1, read);
    }
}

fn words(reading: &Reading) -> Vec<(usize, Role, String)> {
    let read = read(reading).into_iter();
    read.map(|(depth, role, words, _)| (depth, role, words))
        .collect()
}

#[test]
fn every_block_of_two_hundred_answers_is_in_the_tree() {
    for split in [false, true] {
        let reading = open(SIZE, written(COPIES, split));
        let all = words(&reading);
        for (depth, role, _) in all.iter().filter(|(depth, ..)| *depth < 3) {
            assert_eq!(*role, [Role::Section, Role::Article, Role::Section][*depth]);
        }
        let blocks: Vec<_> = all
            .iter()
            .filter(|(depth, ..)| *depth >= 3)
            .cloned()
            .collect();
        assert_eq!(blocks.len() % COPIES, 0);
        let each = blocks.len() / COPIES;
        for copy in blocks.chunks(each) {
            assert_eq!(copy, &blocks[..each]);
        }
        let first: Vec<String> = blocks[..each]
            .iter()
            .map(|(depth, role, words)| {
                format!("{}{role:?} {words}", "  ".repeat(depth - 3))
                    .trim_end()
                    .to_owned()
            })
            .collect();
        assert_eq!(first.join("\n"), TREE);
    }
}

const TREE: &str = "Heading Retention of shipment records
Paragraph
  Label The three contracts agree on the minimum period but differ on when it starts. The short version: keep every record for seven years, counted from the date of delivery.
Heading What each contract says
ListItem
  Label 1. The carrier agreement counts from the date of delivery.
ListItem
  Label 2. The warehouse agreement counts from the date of invoice, which is usually later.
ListItem
  Label • It excludes damaged goods.
ListItem
  Label • It includes returns, see section 4.2.
ListItem
  Label 3. The customs agreement names no starting date.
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
  Label Records shall be retained in a form that permits their reproduction without loss.
Paragraph
  Label A query that finds the affected records:
Code
  Label SELECT id, delivered_at
FROM shipments
WHERE delivered_at < now() - interval '7 years'
ORDER BY delivered_at; -- the oldest first, with a comment long enough that this line must wrap or scroll
Paragraph
  Label The warehouse text also covers accented and non-Latin names, such as Müller, Øresund, 東京倉庫, and Владивосток. See
  Link the carrier agreement
  Label  for the full wording.";

#[test]
fn a_tree_told_in_parts_is_the_one_told_whole() {
    let mut reading = open(SIZE, written(3, true));
    let text: Vec<char> = linked(3).chars().collect();
    let message = reading.state_mut().transcript.add(Speaker::Answer);
    for (count, piece) in text.chunks(12).enumerate() {
        let piece: String = piece.iter().collect();
        reading.state_mut().transcript.push(message, &piece);
        if count % 5 == 0 {
            // egui throws this pass away.
            reading.ctx.request_discard("a test");
        }
        match count {
            20 => reading.state_mut().theme.text = 18.0,
            30 => drop(reading.set_size(vec2(400.0, 500.0))),
            40 => reading.state_mut().theme = Theme::new(true),
            50 => drop(reading.set_pixels_per_point(1.5)),
            _ => {}
        }
        reading.step();
    }
    reading.state_mut().transcript.push(message, "\n");
    reading.run_steps(150);
    let mut fresh = open(vec2(400.0, 500.0), written(4, true));
    fresh.state_mut().theme = Theme::new(true);
    fresh.set_pixels_per_point(1.5);
    fresh.run_steps(150);
    let parts = read(&reading);
    let whole = read(&fresh);
    assert_eq!(parts.len(), whole.len());
    for (a, b) in parts.iter().zip(&whole) {
        assert_eq!((a.0, a.1, &a.2), (b.0, b.1, &b.2));
        // A part of a block has a place once it was in view; a block always has one.
        if (1..4).contains(&a.0) {
            let (a, b) = (a.3.unwrap(), b.3.unwrap());
            assert!(
                (a.min - b.min).length() < 0.6 && (a.max - b.max).length() < 0.6,
                "{a:?} {b:?}"
            );
        }
    }
}

#[test]
fn what_arrives_while_much_has_moved_is_told_too() {
    let mut reading = open(SIZE, written(60, false));
    for width in [700.0, 420.0, 900.0] {
        reading.set_size(vec2(width, 500.0));
        for piece in linked(60).split_inclusive(' ') {
            reading.state_mut().transcript.push(0, piece);
            reading.step();
        }
        reading.state_mut().transcript.push(0, "\n\n");
    }
    let links = words(&reading)
        .into_iter()
        .filter(|(_, role, _)| *role == Role::Link);
    assert_eq!(links.count(), 63);
}

/// The words of what has the keyboard, and what it leads to.
fn focused(reading: &Reading) -> Option<(String, Option<String>)> {
    let root = reading.root();
    let focus = root
        .children_recursive()
        .find(|node| node.accesskit_node().is_focused())?;
    let node = focus.accesskit_node();
    Some((
        node.label().unwrap_or_default(),
        node.data().url().map(str::to_owned),
    ))
}

#[test]
fn tab_reaches_every_link_and_back() {
    for split in [false, true] {
        let mut reading = open(SIZE, written(COPIES, split));
        key(&mut reading, Key::Tab, Modifiers::NONE);
        assert_eq!(focused(&reading).unwrap().0, "Conversation");
        key(&mut reading, Key::Home, Modifiers::NONE);
        for copy in 0..COPIES {
            key(&mut reading, Key::Tab, Modifiers::NONE);
            let (words, target) = focused(&reading).unwrap();
            assert_eq!(words, "the carrier agreement");
            let target = target.unwrap();
            assert!(
                target.starts_with(&format!("copy-{copy}:")),
                "{target} at {copy}"
            );
            let view = Rect::from_min_size(eframe::egui::Pos2::ZERO, SIZE);
            let at = painted(&reading).find("the carrier agreement");
            assert!(view.contains(at), "{at:?}");
            key(&mut reading, Key::Enter, Modifiers::NONE);
            assert_eq!(reading.state().opened.last(), Some(&target));
            assert_eq!(reading.state().opened.len(), copy + 1);
        }
        for copy in (0..COPIES - 1).rev() {
            key(&mut reading, Key::Tab, Modifiers::SHIFT);
            let (_, target) = focused(&reading).unwrap();
            assert!(target.unwrap().starts_with(&format!("copy-{copy}:")));
        }
        key(&mut reading, Key::Tab, Modifiers::SHIFT);
        assert_eq!(focused(&reading).unwrap().0, "Conversation");
    }
}

#[test]
fn a_link_opens_by_a_click_and_not_by_a_drag() {
    let mut reading = open(SIZE, written(2, false));
    let at = painted(&reading).find("carrier agr|eement for");
    press(&reading, at, Modifiers::NONE);
    reading.step();
    reading::let_go(&reading, at);
    reading.step();
    assert_eq!(reading.state().opened.len(), 1);
    assert_eq!(focused(&reading).unwrap().0, "the carrier agreement");
    press(&reading, at, Modifiers::NONE);
    reading.step();
    move_to(&reading, at + vec2(-40.0, 0.0));
    reading::let_go(&reading, at + vec2(-40.0, 0.0));
    reading.step();
    assert_eq!(reading.state().opened.len(), 1);
}

#[test]
fn escape_lets_go_of_the_selection_and_keeps_the_keyboard() {
    let mut reading = open(SIZE, written(2, false));
    key(&mut reading, Key::Tab, Modifiers::NONE);
    key(&mut reading, Key::A, Modifiers::COMMAND);
    assert!(reading.state().transcript.selected().is_some());
    key(&mut reading, Key::Escape, Modifiers::NONE);
    assert_eq!(reading.state().transcript.selected(), None);
    assert_eq!(focused(&reading).unwrap().0, "Conversation");
}

#[test]
fn a_link_opens_once_while_its_key_is_held() {
    let mut reading = open(SIZE, written(2, false));
    key(&mut reading, Key::Tab, Modifiers::NONE);
    key(&mut reading, Key::Tab, Modifiers::NONE);
    for (held, name) in [(false, Key::Space), (true, Key::Space), (true, Key::Space)] {
        reading.event(eframe::egui::Event::Key {
            key: name,
            physical_key: None,
            pressed: true,
            repeat: held,
            modifiers: Modifiers::NONE,
        });
        reading.step();
    }
    assert_eq!(reading.state().opened.len(), 1);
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
    let mut reading = open(SIZE, written(COPIES, false));
    let ctx = reading.ctx.clone();
    ctx.add_plugin(Counting::default());
    for text in [15.0, 18.0] {
        let dark = !reading.state().theme.dark;
        reading.state_mut().theme = Theme {
            text,
            ..Theme::new(dark)
        };
        for frame in 0..3 {
            if frame == 1 {
                // As panels do that come out at another size than they had.
                ctx.request_discard("a test");
            }
            reading.step();
        }
    }
    let told = ctx.plugin::<Counting>().lock().0.clone();
    assert!(told.len() >= 6, "{told:?}");
    assert!(
        told.iter().all(|nodes| (1..400).contains(nodes)),
        "{told:?}"
    );
}
