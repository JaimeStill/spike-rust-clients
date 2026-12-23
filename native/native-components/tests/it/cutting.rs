//! A block that is cut for its length is one to a person who reads, selects and copies it, and to a tool.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{CONTROL, Window, change, copied, frames, open, painted, shown};
use native_components::{Command, Scroll};
use native_markdown::{Citations, Content, Form, Speaker};
use native_toolkit::contract::{Driver, Heard, Ink};
use native_toolkit::controls::Key;
use native_toolkit::controls::aria::{Node, NodeId, Role};
use native_toolkit::{Point, ROOT, Rect};

on_each_backend!(
    what_is_cut_is_highlighted_and_copied_as_it_is,
    text_from_the_right_that_is_cut_is_copied_and_told_as_it_is,
    a_second_press_takes_a_word_that_is_cut,
    a_link_that_is_cut_is_one_link_in_both_pieces,
    code_that_is_cut_stands_in_one_box,
    a_table_that_is_cut_has_the_same_columns_in_every_piece,
    a_tool_is_told_of_one_paragraph_one_code_block_and_one_table,
    a_line_of_a_file_that_is_cut_is_told_whole,
    a_tool_hears_of_a_block_as_it_grows_past_a_cut,
    a_tool_hears_of_a_block_that_grows_while_much_has_moved,
    an_answer_that_arrives_stays_where_it_is_as_it_passes_a_cut,
    other_letters_set_what_shows_anew,
);

const SIZE: (f32, f32) = (820.0, 600.0);
/// Tall enough to show all of what these tests write.
const TALL: (f32, f32) = (820.0, 9000.0);

/// How many bytes stay together.
const MOST: usize = 4096;

fn words(bytes: usize) -> String {
    let mut text = String::new();
    for number in 0.. {
        let word = format!("word{number} ");
        if text.len() + word.len() > bytes {
            break;
        }
        text += &word;
    }
    text + "end"
}

fn said<D: Driver<Window>>(size: (f32, f32), text: &str) -> D {
    let mut transcript = reading::transcript();
    transcript.add(Speaker::Answer);
    let mut reading = open::<D>(size, transcript);
    say(&mut reading, text);
    frames(&mut reading, 3);
    reading
}

fn say(reading: &mut impl Driver<Window>, text: &str) {
    let citations: Citations = [("h1", "/one")].into_iter().collect();
    let content = Content {
        speaker: Speaker::Answer,
        title: None,
        text: (Form::Markdown, text),
        citations: &citations,
    };
    change(reading).transcript.set(0, &content);
}

/// How many pieces the first block of what is said is in.
fn pieces(reading: &impl Driver<Window>) -> usize {
    let blocks = shown(reading).transcript.conversation().messages()[0].blocks();
    let first = blocks.iter().skip(1).take_while(|it| it.piece.number > 0);
    1 + first.count()
}

fn all(reading: &mut impl Driver<Window>) {
    reading.press(Key::Char('a'), CONTROL);
    reading.frame();
}

fn what_is_cut_is_highlighted_and_copied_as_it_is<D: Driver<Window>>() {
    let word = "x".repeat(9000);
    let code = "let a = 1;\n".repeat(70);
    for (text, whole) in [
        (words(10_000), words(10_000)),
        (word.clone(), word),
        (format!("```\n{code}```"), code.trim_end().to_owned()),
    ] {
        let mut reading = said::<D>(TALL, &text);
        assert!(pieces(&reading) > 1);
        all(&mut reading);
        let lit = painted(&reading).highlighted();
        assert_eq!(lit, whole, "no break is lit that isn't there");
        assert_eq!(copied(&mut reading), whole);
    }
}

/// What is lit of such text is wrong on both backends, cut or not: question A2.
fn text_from_the_right_that_is_cut_is_copied_and_told_as_it_is<D: Driver<Window>>() {
    let words = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd} ".repeat(500);
    let text = words.trim_end();
    let mut reading = said::<D>(TALL, text);
    assert!(pieces(&reading) > 1);
    let told = blocks(&reading);
    assert_eq!(told, [(Role::Paragraph, None, 0, text.to_owned())]);
    all(&mut reading);
    assert_eq!(copied(&mut reading), text);
}

fn a_second_press_takes_a_word_that_is_cut<D: Driver<Window>>() {
    let word = "x".repeat(6000);
    let mut reading = said::<D>(TALL, &format!("one {word} two"));
    assert_eq!(pieces(&reading), 2);
    let lines = painted(&reading).lines;
    for line in [&lines[1], &lines[lines.len() - 2]] {
        let at = line.rect.center();
        reading.point(at);
        for _ in 0..2 {
            reading.click(at);
        }
        reading.frame();
        assert_eq!(copied(&mut reading), word);
        assert_eq!(painted(&reading).highlighted(), word);
        // The next press is a first one again.
        frames(&mut reading, 120);
    }
}

fn a_link_that_is_cut_is_one_link_in_both_pieces<D: Driver<Window>>() {
    let before = words(MOST - 20);
    let name = "the carrier agreement of this year";
    let text = format!("{before} **[{name}](/doc/7)** after {}", words(500));
    let mut reading = said::<D>(TALL, &text);
    assert_eq!(pieces(&reading), 2);
    let links = reading.told(|heard| {
        let nodes = heard.nodes.values();
        let links = nodes.filter(|node| node.role == Role::Link);
        links
            .map(|node| node.label.clone().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(links, [name]);
    let read = format!("{before} {name} after {}", words(500));
    assert_eq!(blocks(&reading)[0].3, read, "its words are told once");
    // The one link is in both pieces, and each half opens it.
    let ink = shown(&reading).theme.primary.ink;
    let mut halves = Vec::new();
    for out in reading.screen() {
        if let Ink::Letters(letters) = out.what
            && letters.color == ink
        {
            let at = letters.all[1].1;
            halves.push(Point::new(at.x + 1.0, at.y - 2.0));
        }
    }
    let (first, last) = (halves[0], halves[halves.len() - 1]);
    assert!(first.y + 10.0 < last.y, "{halves:?}");
    for at in [first, last] {
        reading.point(at);
        reading.click(at);
        reading.frame();
    }
    assert_eq!(shown(&reading).opened, ["/doc/7", "/doc/7"]);
    // The keyboard comes to it once.
    let mut stops = 0;
    for _ in 0..3 {
        reading.tab(false);
        reading.frame();
        stops += usize::from(matches!(reading.app().focus(), Some(reading::Id::Link(_))));
    }
    assert_eq!(stops, 1);
}

/// Goes to the middle of what is there.
fn reading_middle(reading: &mut impl Driver<Window>) {
    change(reading).asked.push(Command::Scroll(Scroll::PageUp));
    frames(reading, 2);
}

/// The boxes that are filled in a color and stand higher than a line.
fn boxes(reading: &impl Driver<Window>) -> Vec<Rect> {
    let color = shown(reading).theme.bg.raised;
    let screen = reading.screen().into_iter();
    let boxes = screen.filter_map(|out| match out.what {
        Ink::Fill(rect, own) if own == color && rect.height() > 40.0 => Some(rect),
        _ => None,
    });
    boxes.collect()
}

fn code_that_is_cut_stands_in_one_box<D: Driver<Window>>() {
    let code = |lines: usize| {
        format!(
            "Before.\n\n```\n{}```\n\nAfter.",
            "let a = 1;\n".repeat(lines)
        )
    };
    let (few, many) = (said::<D>(TALL, &code(32)), said::<D>(TALL, &code(100)));
    let (one, other) = (boxes(&few), boxes(&many));
    assert_eq!((one.len(), other.len()), (1, 1));
    let line = |reading: &D| {
        let lines = painted(reading).lines;
        lines[2].rect.top - lines[1].rect.top
    };
    assert_eq!(
        (one[0].left, one[0].right, one[0].top),
        (other[0].left, other[0].right, other[0].top)
    );
    let more = other[0].height() - one[0].height();
    assert!((more - 68.0 * line(&few)).abs() < 1.0, "{more}");
    // In a window that shows a part of it, the box goes on beyond.
    let mut low = said::<D>(SIZE, &code(100));
    reading_middle(&mut low);
    let part = boxes(&low);
    assert_eq!(part.len(), 1);
    assert!(part[0].top < 0.0 && part[0].bottom > SIZE.1, "{part:?}");
}

/// Where the cells of each row start.
fn columns(reading: &impl Driver<Window>) -> Vec<Vec<f32>> {
    let mut rows: Vec<(f32, Vec<f32>)> = Vec::new();
    for line in painted(reading).lines {
        match rows.last_mut() {
            Some((top, row)) if (*top - line.rect.top).abs() < 1.0 => row.push(line.rect.left),
            _ => rows.push((line.rect.top, vec![line.rect.left])),
        }
    }
    rows.into_iter().map(|(_, row)| row).collect()
}

fn a_table_that_is_cut_has_the_same_columns_in_every_piece<D: Driver<Window>>() {
    let row = |row: usize| {
        let note = if row == 90 {
            "the widest one of all of them"
        } else {
            "short"
        };
        format!("| {row} | {note} | last |\n")
    };
    let rows: String = (0..100).map(row).collect();
    let reading = said::<D>(TALL, &format!("| n | note | end |\n|---|---|---|\n{rows}"));
    assert_eq!(pieces(&reading), 4);
    let columns = columns(&reading);
    assert_eq!(columns.len(), 101);
    for (row, starts) in columns.iter().enumerate() {
        assert_eq!(starts, &columns[0], "row {row}");
    }
    let lines = painted(&reading).lines;
    let note = lines
        .iter()
        .find(|it| it.words().contains("widest"))
        .unwrap();
    assert!(note.words().ends_with("all of them"), "on one line");
    // A rule under each row but the last, also where a cut is.
    let color = shown(&reading).theme.rule;
    let screen = reading.screen().into_iter();
    let is_rule =
        |ink: &Ink| matches!(ink, Ink::Fill(rect, own) if *own == color && rect.height() < 2.0);
    assert_eq!(screen.filter(|out| is_rule(&out.what)).count(), 100);
}

/// The nodes in a node that a tool reads, each with how deep it is: a plain one is as if it weren't there.
fn read<'a>(heard: &'a Heard, id: NodeId, depth: usize, found: &mut Vec<(usize, &'a Node)>) {
    let node = &heard.nodes[&id];
    let inner = if node.role == Role::Generic {
        depth
    } else {
        found.push((depth, node));
        depth + 1
    };
    for child in &node.children {
        read(heard, *child, inner, found);
    }
}

/// The blocks of the one message that a tool reads: the role of each, how many rows it says it has, and has, and all of
/// its text.
fn blocks(reading: &impl Driver<Window>) -> Vec<(Role, Option<usize>, usize, String)> {
    reading.told(|heard| {
        let mut found = Vec::new();
        read(heard, ROOT, 0, &mut found);
        let article = found
            .iter()
            .position(|(_, it)| it.role == Role::Article)
            .unwrap();
        let depth = found[article].0;
        let own = found[article + 1..].iter().take_while(|it| it.0 > depth);
        let mut blocks = Vec::new();
        for (own_depth, node) in own {
            if *own_depth == depth + 1 {
                assert_eq!(node.role, Role::Section);
            } else if *own_depth == depth + 2 {
                blocks.push((node.role, node.row_count, 0, String::new()));
            } else {
                let (_, _, rows, text) = blocks.last_mut().unwrap();
                if node.role == Role::Row {
                    *rows += 1;
                    assert_eq!(node.row, Some(*rows));
                }
                *text += node
                    .value
                    .as_deref()
                    .or(node.label.as_deref())
                    .unwrap_or("");
            }
        }
        blocks
    })
}

fn long(lines: usize) -> (String, String, String) {
    let words = words(lines * 100);
    let code = "let a = 1;\n".repeat(lines).trim_end().to_owned();
    let rows: String = (0..lines)
        .map(|row| format!("| {row} | cell |\n"))
        .collect();
    (words, code, rows)
}

fn a_tool_is_told_of_one_paragraph_one_code_block_and_one_table<D: Driver<Window>>() {
    let (words, code, rows) = long(100);
    let text = format!(
        "First.\n\n{words}\n\n```\n{code}\n```\n\n| n | what |\n|---|---|\n{rows}\n\nLast."
    );
    for size in [SIZE, TALL] {
        let mut reading = said::<D>(size, &text);
        // It is rest that everything has been measured by.
        frames(&mut reading, 60);
        let blocks = blocks(&reading);
        let roles: Vec<Role> = blocks.iter().map(|it| it.0).collect();
        assert_eq!(
            roles,
            [
                Role::Paragraph,
                Role::Paragraph,
                Role::Code,
                Role::Table,
                Role::Paragraph
            ]
        );
        assert_eq!((&blocks[1].3, &blocks[2].3), (&words, &code));
        assert_eq!((blocks[3].1, blocks[3].2), (Some(101), 101));
        // Each node is as high as all of its pieces, so what is after it starts where it ends.
        reading.told(|heard| {
            let long = heard
                .nodes
                .values()
                .filter(|it| [Role::Code, Role::Table].contains(&it.role));
            for node in long {
                let bounds = node.bounds.unwrap();
                let high = bounds.bottom - bounds.top;
                assert!(high > 1500.0, "{bounds:?}");
                // The pieces that stand in it do so one under another, from its own top.
                let pieces = node.children.iter().map(|id| &heard.nodes[id]);
                let pieces = pieces.filter(|it| [Role::Generic, Role::RowGroup].contains(&it.role));
                let tops: Vec<f64> = pieces.map(|it| it.offset.unwrap().1).collect();
                assert_eq!(tops.len(), 3, "{tops:?}");
                assert!(tops.is_sorted_by(|one, next| next - one > 300.0) && tops[2] < high);
            }
        });
    }
}

/// A tool is told of a file's lines some at a time, and of no line in parts.
fn a_line_of_a_file_that_is_cut_is_told_whole<D: Driver<Window>>() {
    let line = words(10_000);
    let text = format!("{}{line}\nlast", "a line\n".repeat(33));
    let mut reading = said::<D>(TALL, "");
    let content = Content {
        speaker: Speaker::Answer,
        title: None,
        text: (Form::File, &text),
        citations: &Citations::default(),
    };
    change(&mut reading).transcript.set(0, &content);
    frames(&mut reading, 3);
    let told: Vec<String> = blocks(&reading).into_iter().map(|it| it.3).collect();
    let lines = "a line\n".repeat(32);
    let expected = [lines.trim_end(), "a line", &format!("{line}\nlast")];
    assert_eq!(told, expected);
}

fn a_tool_hears_of_a_block_as_it_grows_past_a_cut<D: Driver<Window>>() {
    let (words, code, rows) = long(75);
    let text = format!("{words}\n\n```\n{code}\n```\n\n| n | what |\n|---|---|\n{rows}\nLast.");
    let mut reading = said::<D>(SIZE, "");
    let mut arrived = 0;
    for piece in text.as_bytes().chunks(97) {
        arrived += piece.len();
        say(&mut reading, &text[..arrived]);
        // A tool that is told of a node in no tree, or not of one that is, panics here.
        reading.frame();
    }
    frames(&mut reading, 60);
    let whole = said::<D>(SIZE, &text);
    let mut whole = whole;
    frames(&mut whole, 60);
    assert_eq!(blocks(&reading), blocks(&whole));
    // And as it is replaced by less, and by nothing.
    for less in [&text[..9000], &text[..4000], "", &text] {
        say(&mut reading, less);
        frames(&mut reading, 30);
    }
    assert_eq!(blocks(&reading), blocks(&whole));
}

/// Where there is more to tell than a frame tells, what comes to a block out of view is still told with it.
fn a_tool_hears_of_a_block_that_grows_while_much_has_moved<D: Driver<Window>>() {
    let before = "A paragraph that wraps in a narrow window, of a few words.\n\n".repeat(200);
    let mut text = format!("{before}```\n");
    let mut reading = said::<D>(SIZE, &text);
    change(&mut reading)
        .asked
        .push(Command::Scroll(Scroll::Start));
    reading.frame();
    for step in 0..40 {
        if step % 4 == 0 {
            reading.resize((if step % 8 == 0 { 400.0 } else { 820.0 }, 500.0));
        }
        text += &"let a = 1;\n".repeat(17);
        say(&mut reading, &text);
        reading.frame();
    }
    frames(&mut reading, 400);
    let blocks = blocks(&reading);
    let (role, _, _, code) = blocks.last().unwrap();
    assert_eq!((*role, code.lines().count()), (Role::Code, 680));
}

fn an_answer_that_arrives_stays_where_it_is_as_it_passes_a_cut<D: Driver<Window>>() {
    let cited = words(MOST - 60).replace("word90 ", "word90 [h1] ");
    let code = "let a = 1;\n".repeat(40);
    for text in [
        format!("{cited} and it goes on [h1] with more {}", words(400)),
        format!("```\n{code}```"),
        "\u{6771}\u{4eac}\u{5009}\u{5eab}".repeat(400),
    ] {
        let mut reading = said::<D>((SIZE.0, 3000.0), "");
        let mut before: Vec<(String, Rect)> = Vec::new();
        let is_spaced = text.contains(' ');
        let ends: Vec<usize> = if is_spaced {
            text.match_indices([' ', '\n'])
                .map(|(at, _)| at + 1)
                .collect()
        } else {
            text.char_indices().map(|(at, _)| at).skip(1).collect()
        };
        // From some way before the cut.
        let near = ends
            .iter()
            .filter(|end| **end > 3700 || text.starts_with('`'));
        for end in near.step_by(if is_spaced { 1 } else { 5 }) {
            say(&mut reading, &text[..*end]);
            reading.frame();
            let lines = painted(&reading).lines;
            let now: Vec<_> = lines.iter().map(|line| (line.words(), line.rect)).collect();
            // The last line may still grow, and all above it stand.
            let above = before.len().saturating_sub(1);
            for (was, is) in before[..above].iter().zip(&now) {
                assert_eq!(was.0, is.0, "at {end}");
                let moved = (was.1.top - is.1.top).abs() + (was.1.left - is.1.left).abs();
                assert!(moved < 0.6, "{was:?} moved to {is:?} at {end}");
            }
            assert!(now.len() >= before.len(), "at {end}");
            before = now;
        }
        assert!(pieces(&reading) > 1);
        if text.contains("[h1]") {
            let controls = shown(&reading).transcript.conversation().links(0, 0);
            let leads: Vec<&str> = controls.iter().map(|link| &*link.target).collect();
            assert_eq!(leads, ["/one", "/one"]);
        }
    }
}

/// A person can choose other letters, whose fonts are there from the start: what shows is as it is in a window that had
/// them all along, a table's columns too.
fn other_letters_set_what_shows_anew<D: Driver<Window>>() {
    let row = |row: usize| format!("| {row} | a few narrow illicit words | last |\n");
    let rows: String = (0..100).map(row).collect();
    let text = format!("| n | note | end |\n|---|---|---|\n{rows}\n{}", words(3000));
    let theme = reading::usual(false);
    let mut other = theme.clone();
    other.font.body = other.font.code.clone();
    assert!(other.font != theme.font);
    let opened = |theme: &native_components::Theme| {
        let mut reading = said::<D>(TALL, "");
        change(&mut reading).theme = theme.clone();
        say(&mut reading, &text);
        frames(&mut reading, 30);
        reading
    };
    let places = |reading: &D| -> Vec<(String, Rect)> {
        let lines = painted(reading).lines;
        lines.iter().map(|it| (it.words(), it.rect)).collect()
    };
    let expected = places(&opened(&other));
    let mut reading = opened(&theme);
    assert!(places(&reading) != expected);
    change(&mut reading).theme = other.clone();
    frames(&mut reading, 30);
    assert!(places(&reading) == expected);
}
