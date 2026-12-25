//! A long text as an accessibility tool is told of it: a share in each frame, from the view outwards, with a word where
//! more follows, so that no tool takes the end of what it was told for the end of the text.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{Window, change, fingers, frames, open, painted, shown};
use native_components::{Command, Scroll};
use native_headless::Window as Headless;
use native_markdown::{Citations, Content, Document, Form, Speaker, Title, Tone};
use native_toolkit::adapter::HeardNode;
use native_toolkit::contract::{Driver, Heard};
use native_toolkit::controls::aria::{Action, Node, NodeId, Role};
use native_toolkit::{Point, ROOT};
use std::sync::Arc;

on_each_backend!(
    a_long_text_is_told_a_share_a_frame_from_the_view_outwards,
    what_a_tool_hears_first_is_where_a_person_goes,
    what_a_tool_asks_to_have_in_view_is_brought_there_once,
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

/// The person at the wheel goes where they like after that.
fn what_a_tool_asks_to_have_in_view_is_brought_there_once<D: Driver<Window>>() {
    let mut reading = said::<D>(&texts(200)[0]);
    rest(&mut reading);
    let is_there = |reading: &D| {
        let lines = painted(reading).lines;
        lines.iter().any(|line| line.words() == "n20")
    };
    assert!(!is_there(&reading), "it opens at its end");
    let node = reading.told(|heard| {
        let says = |it: &HeardNode| it.label.as_deref().or(it.value.as_deref()) == Some("n20");
        let mut all = heard.nodes.iter();
        let own = all.find(|(_, it)| says(it)).map(|(id, _)| *id).unwrap();
        let around = heard
            .nodes
            .iter()
            .find(|(_, it)| it.children.contains(&own));
        let around = around.filter(|(_, it)| it.role == Role::Paragraph);
        around.map_or(own, |(id, _)| *id)
    });
    reading.ask(Action::ScrollIntoView, node);
    frames(&mut reading, 2);
    assert!(is_there(&reading), "it is brought into view");
    reading.point(Point::new(400.0, 200.0));
    reading.wheel(fingers(-1500.0));
    frames(&mut reading, 3);
    assert!(!is_there(&reading), "it is brought back");
}

/// What a window says: a text, words that arrive after it in a group of their own, and a step that a title folds.
#[derive(Clone, Default)]
struct Says {
    text: String,
    arrived: Option<String>,
    is_open: Option<bool>,
}

impl Says {
    /// Adds the group with the words so far, and the step after them, folded.
    fn add_groups(&mut self, reading: &mut impl Driver<Window>) {
        let transcript = &mut change(reading).transcript;
        let words = self.arrived.get_or_insert_default();
        let (title, citations) = (step_title(), Citations::default());
        for (speaker, title, text) in [
            (Speaker::Answer, None, (Form::Markdown, words.as_str())),
            (Speaker::Step, Some(&title), (Form::Code, "a = 1\nb = 2\n")),
        ] {
            let message = transcript.add(speaker);
            let content = Content {
                speaker,
                title,
                text,
                citations: &citations,
            };
            transcript.set(message, &content);
        }
        self.is_open = Some(false);
    }

    /// Opens the step, or folds it.
    fn fold(&mut self, reading: &mut impl Driver<Window>) {
        if let Some(is_open) = &mut self.is_open {
            *is_open = !*is_open;
            change(reading).asked.push(Command::Fold(2));
            // It is done in the next frame, and is for the step that is there now.
            reading.frame();
        }
    }

    /// A window that says all of it from the start.
    fn fresh(&self) -> Headless<Window> {
        let mut fresh = said::<Headless<_>>(&self.text);
        let mut again = self.clone();
        if self.arrived.is_some() {
            again.add_groups(&mut fresh);
        }
        if self.is_open == Some(true) {
            again.fold(&mut fresh);
        }
        fresh
    }
}

fn step_title() -> Title {
    Title {
        pieces: vec![(Tone::Name, "A step".to_owned())],
        folds: true,
    }
}

/// That a tool knows the same nodes, once all is at rest, as one does that comes to the same texts in the same window.
fn assert_as_fresh(reading: &mut Headless<Window>, says: &Says, size: (f32, f32), at: Scroll) {
    let mut fresh = says.fresh();
    fresh.resize(size);
    change(&mut fresh).theme = shown(reading).theme.clone();
    for window in [&mut *reading, &mut fresh] {
        rest(window);
        change(window).asked.push(Command::Scroll(at));
        rest(window);
    }
    let fresh = fresh.told(|heard| heard.nodes.clone());
    reading.told(|heard| {
        let missing: Vec<_> = fresh
            .iter()
            .filter(|(id, _)| !heard.nodes.contains_key(id))
            .collect();
        assert!(missing.is_empty(), "missing: {missing:?}");
        let more: Vec<_> = heard
            .nodes
            .iter()
            .filter(|(id, _)| !fresh.contains_key(id))
            .collect();
        assert!(more.is_empty(), "more: {more:?}");
        for (id, node) in &fresh {
            let own = &heard.nodes[id];
            let says = |it: &HeardNode| {
                (
                    it.role,
                    it.label.clone(),
                    it.value.clone(),
                    it.expanded,
                    it.children.clone(),
                )
            };
            assert_eq!(says(own), says(node));
            // What is in a row has places only once it was in view.
            let is_inside = node.offset.is_none();
            if is_inside && (own.bounds.is_none() || node.bounds.is_none()) {
                continue;
            }
            let stands = |it: &Node| (it.offset, it.bounds);
            assert_eq!(stands(own), stands(node), "{:?}", node.value);
        }
    });
}

/// In a narrower window a line far above the view wraps, and is measured after a tool was told of all: the rows after it
/// move. Where none wraps, the groups are narrower still.
#[test]
fn what_moves_out_of_view_is_told_where_it_stands_then() {
    let long = "words to go on with ".repeat(6);
    let [each, ..] = texts(700);
    let texts = [
        each.clone(),
        each.replacen("n9\n", &format!("n9 {long}\n"), 1),
    ];
    for text in texts {
        let mut reading = said::<Headless<_>>(&text);
        rest(&mut reading);
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::End));
        rest(&mut reading);
        let narrow = (500.0, SIZE.1);
        reading.resize(narrow);
        // At its end still: what comes into view is looked at anyway.
        let says = Says {
            text,
            ..Says::default()
        };
        assert_as_fresh(&mut reading, &says, narrow, Scroll::End);
    }
}

/// A table is told in its first piece, whose node goes on to the end of the last. Where a piece far below the view proves
/// higher once that first one was told, it is told again, though it is out of view above.
#[test]
fn a_table_whose_end_moves_is_told_to_its_end() {
    let long = "words to go on with ".repeat(6);
    for lines in [100, 700, 3000, 9000] {
        let far = lines - 40;
        let [.., table] = texts(lines);
        let table = table.replacen(&format!("|n{far}|x|"), &format!("|n{far}|x {long}|"), 1);
        let mut reading = said::<Headless<_>>(&table);
        rest(&mut reading);
        change(&mut reading)
            .asked
            .push(Command::Scroll(Scroll::Start));
        rest(&mut reading);
        for _ in 0..3 {
            change(&mut reading)
                .asked
                .push(Command::Scroll(Scroll::PageDown));
            rest(&mut reading);
        }
        let narrow = (400.0, SIZE.1);
        reading.resize(narrow);
        rest(&mut reading);
        let says = Says {
            text: table,
            ..Says::default()
        };
        assert_as_fresh(&mut reading, &says, narrow, Scroll::End);
    }
}

/// What a tool wasn't told of yet is still told when something comes after it.
#[test]
fn a_message_that_comes_meanwhile_keeps_nothing_before_it_untold() {
    const LINES: usize = 9000;
    let mut reading = said::<Headless<_>>(&texts(LINES)[0]);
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
        let mut reading = said::<Headless<_>>("n0\n");
        let mut lines = 1;
        let mut says = Says {
            text: "n0\n".to_owned(),
            ..Says::default()
        };
        let mut size = SIZE;
        for _ in 0..25 {
            match next(10) {
                0 | 1 => {
                    lines = [1, 40, 700, 1100, 3000, 9000][next(6)] + next(40);
                    // What arrived after the text before counts on from its lines.
                    change(&mut reading).transcript.truncate(1);
                    says = Says {
                        text: texts(lines)[next(4)].clone(),
                        ..Says::default()
                    };
                    say(&mut reading, &says.text);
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
                5 | 6 => {
                    if says.arrived.is_none() {
                        says.add_groups(&mut reading);
                    }
                    let count = [1, 30, 900][next(3)];
                    let end = ["", "\n\n"][next(2)];
                    let words = (lines..lines + count).map(|word| format!("n{word} "));
                    let words = words.collect::<String>() + end;
                    lines += count;
                    change(&mut reading).transcript.push(1, &words);
                    says.arrived.get_or_insert_default().push_str(&words);
                }
                7 => says.fold(&mut reading),
                8 => {
                    let by = next(200_000) as f32 - 100_000.0;
                    reading.wheel(fingers(by));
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
        assert_as_fresh(&mut reading, &says, size, Scroll::Start);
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
        super::comes_and_goes(100);
    }
}
