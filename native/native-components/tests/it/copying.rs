//! What is copied is what is highlighted, letter by letter and line break by line break.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{
    ANSWER, CONTROL, Id, Random, Transcript, Window, change, copied, fingers, frames, open,
    painted, shown, usual,
};
use native_components::Command;
use native_markdown::{Citations, Content, Form, Speaker};
use native_toolkit::contract::Driver;
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{App, Point};

on_each_backend!(
    fifty_drags_in_a_wide_window,
    fifty_drags_in_a_middling_window,
    fifty_drags_in_a_narrow_window,
    everything_copies_as_it_reads,
    a_selection_starts_and_ends_at_the_letters_pointed_at,
    a_selection_after_letters_of_several_code_points_is_what_is_pointed_at,
    a_click_and_a_copy_take_the_passage_clicked_and_show_it,
    a_drag_past_the_edge_scrolls_while_the_answer_grows,
    a_program_sends_the_commands_that_keys_do,
    lines_that_are_not_laid_out_are_copied_too,
);

/// A window tall enough to show everything at once.
const TALL: f32 = 14_000.0;

/// Reads the highlight in all of the conversation, with nothing out of view. What shows at the size it has
/// must be highlighted as it is there. Returns how many letters that are, too.
fn highlighted(reading: &mut impl Driver<Window>, size: (f32, f32), told: &str) -> (String, usize) {
    // A copy of what was only clicked shows in the next frame.
    reading.frame();
    let before = painted(reading);
    reading.resize((size.0, TALL));
    frames(reading, 2);
    let height = painted(reading)
        .lines
        .last()
        .map_or(0.0, |line| line.rect.bottom);
    assert!(height < TALL, "not everything is in view");
    let whole = painted(reading);
    let shown = before.assert_part_of(&whole, told);
    let read = whole.highlighted();
    reading.resize(size);
    frames(reading, 2);
    (read, shown)
}

/// The fixture, told from its other copies by a number in its blocks.
fn numbered(copy: usize) -> String {
    let mut text = ANSWER.to_owned();
    for word in [
        "Retention",
        "What",
        "The",
        "Carrier",
        "Warehouse",
        "Customs",
        "Records",
        "SELECT",
        "It",
    ] {
        text = text.replace(word, &format!("{word}{copy}"));
    }
    text
}

fn written(copies: usize, split: bool) -> Transcript {
    let mut transcript = reading::transcript();
    let mut message = transcript.add(Speaker::Answer);
    for copy in 0..copies {
        if split && copy > 0 {
            message = transcript.add(Speaker::Answer);
        }
        let text = if copy == 0 {
            ANSWER.to_owned()
        } else {
            numbered(copy)
        };
        transcript.push(message, &text);
        transcript.push(message, "\n");
    }
    transcript
}

/// An answer that arrives a few letters at each step.
struct Arriving {
    letters: Vec<char>,
    sent: usize,
}

impl Arriving {
    fn step(&mut self, reading: &mut impl Driver<Window>) {
        let to = (self.sent + 12).min(self.letters.len());
        if to > self.sent {
            let more: String = self.letters[self.sent..to].iter().collect();
            let messages = shown(reading).transcript.conversation().messages().len();
            change(reading).transcript.push(messages - 1, &more);
            self.sent = to;
        }
        reading.frame();
    }
}

/// `rounds` drags at random, in batches of 25 on one transcript each.
fn drags<D: Driver<Window>>(size: (f32, f32), seed: u64, rounds: usize) {
    let mut random = Random(seed);
    let (mut copies, mut broken, mut beyond, mut seen) = (0, 0, 0, 0);
    let mut round = 0;
    while round < rounds {
        let split = random.below(2) == 0;
        let mut transcript = written(random.below(3), split);
        if split {
            transcript.add(Speaker::Answer);
        }
        let mut reading: D = open(size, transcript);
        let mut arriving = Arriving {
            letters: (7..10).map(numbered).collect::<String>().chars().collect(),
            sent: 0,
        };
        for _ in 0..40 {
            arriving.step(&mut reading);
        }
        for _ in 0..25 {
            round += 1;
            match random.below(20) {
                0 => {
                    let dark = !shown(&reading).theme.dark;
                    change(&mut reading).theme = usual(dark);
                }
                1 => {
                    let theme = shown(&reading).theme.clone();
                    change(&mut reading).theme = theme.with_text(13.0 + random.below(6) as f32);
                }
                _ => {
                    let theme = shown(&reading).theme.clone();
                    change(&mut reading).theme = theme.with_text(15.0);
                }
            }
            let what = drag(&mut random, &mut reading, &mut arriving, size);
            // Off any link, whose hint would cover what is read.
            reading.point(Point::new(1.0, 1.0));
            let text = copied(&mut reading);
            let told = format!("round {round}: {what}");
            let (read, lit) = highlighted(&mut reading, size, &told);
            if shown(&reading).theme.text == 15.0 {
                assert_eq!(text, read, "{told}");
            } else {
                // Distances differ there, so only the letters can be read.
                let bare = |text: &str| text.split_whitespace().collect::<String>();
                assert_eq!(bare(&text), bare(&read), "{told}");
            }
            copies += usize::from(!text.is_empty());
            broken += usize::from(text.contains('\n'));
            beyond += usize::from(lit < read.chars().filter(|it| !it.is_whitespace()).count());
            seen += usize::from(lit > 0);
        }
    }
    println!(
        "{round} drags: {copies} copied something, {seen} in view, {broken} a line break, {beyond} from \
         out of view"
    );
    assert!(seen > rounds / 2);
    assert!(copies > rounds * 3 / 4 && broken > rounds / 2 && beyond > rounds / 8);
}

/// Draws a selection at random while the answer arrives. Returns what it did.
fn drag(
    random: &mut Random,
    reading: &mut impl Driver<Window>,
    arriving: &mut Arriving,
    size: (f32, f32),
) -> String {
    let from = point(random, reading, size, 0.0);
    let to = point(random, reading, size, 60.0);
    let presses = [1, 1, 1, 1, 2, 3][random.below(6)];
    let shift = random.below(8) == 0;
    for _ in 0..40 {
        // Far enough apart to count as presses of their own.
        arriving.step(reading);
    }
    reading.point(from);
    arriving.step(reading);
    for count in 0..presses {
        reading.button(from, shift, true);
        arriving.step(reading);
        if count + 1 < presses {
            reading.button(from, false, false);
            arriving.step(reading);
        }
    }
    let wheels = random.below(3) == 0;
    for part in [0.3, 0.6, 1.0] {
        let (x, y) = (to.x - from.x, to.y - from.y);
        reading.point(from.moved(x * part, y * part));
        arriving.step(reading);
        if wheels {
            reading.wheel(fingers(random.within(-500.0, 500.0)));
            arriving.step(reading);
        }
    }
    for _ in 0..random.below(20) {
        arriving.step(reading);
    }
    reading.button(to, false, false);
    arriving.step(reading);
    if random.below(3) == 0 {
        reading.wheel(fingers(random.within(-1500.0, 1500.0)));
        for _ in 0..10 {
            arriving.step(reading);
        }
    }
    format!("{from:?} to {to:?}, {presses} presses, shift {shift}, wheel {wheels}")
}

/// A point in the window, or past its top or bottom: often right at the edge of a letter or a line.
fn point(random: &mut Random, reading: &impl Driver<Window>, size: (f32, f32), past: f32) -> Point {
    let free = Point::new(
        random.within(0.0, size.0 - 14.0),
        random
            .within(-past, size.1 + past)
            .clamp(-past, size.1 + past),
    );
    if random.below(2) == 0 {
        return Point::new(free.x, free.y.max(if past > 0.0 { -past } else { 0.5 }));
    }
    let painted = painted(reading);
    let inside = |line: &&reading::Line| line.rect.top > 1.0 && line.rect.bottom < size.1 - 1.0;
    let lines: Vec<_> = painted.lines.iter().filter(inside).collect();
    let Some(line) = lines.get(random.below(lines.len().max(1))) else {
        return Point::new(free.x, free.y.max(0.5));
    };
    let letter = line.letters.get(random.below(line.letters.len().max(1)));
    let x = match random.below(4) {
        0 => line.rect.left,
        1 => line.rect.right,
        _ => letter.map_or(line.rect.left, |(_, rect)| rect.left),
    };
    let y = match random.below(3) {
        0 => line.rect.top,
        1 => line.rect.bottom,
        _ => line.rect.center().y,
    };
    Point::new(x, y)
}

fn fifty_drags_in_a_wide_window<D: Driver<Window>>() {
    drags::<D>((1280.0, 600.0), 0x9E37_79B9, 50);
}

fn fifty_drags_in_a_middling_window<D: Driver<Window>>() {
    drags::<D>((820.0, 500.0), 0x5EED, 50);
}

fn fifty_drags_in_a_narrow_window<D: Driver<Window>>() {
    drags::<D>((390.0, 600.0), 0xD1CE, 50);
}

/// The same drags at scale, 500 in each window: a stress test (STANDARDS C10), run by `mise run stress`.
mod stress {
    use super::{Driver, Window, drags};

    crate::on_each_backend!(
        five_hundred_drags_in_a_wide_window,
        five_hundred_drags_in_a_middling_window,
        five_hundred_drags_in_a_narrow_window,
    );

    fn five_hundred_drags_in_a_wide_window<D: Driver<Window>>() {
        drags::<D>((1280.0, 600.0), 0x9E37_79B9, 500);
    }

    fn five_hundred_drags_in_a_middling_window<D: Driver<Window>>() {
        drags::<D>((820.0, 500.0), 0x5EED, 500);
    }

    fn five_hundred_drags_in_a_narrow_window<D: Driver<Window>>() {
        drags::<D>((390.0, 600.0), 0xD1CE, 500);
    }
}

const WHOLE: &str = "Retention of shipment records

The three contracts agree on the minimum period but differ on when it starts. The short version: keep every record for seven years, counted from the date of delivery.

What each contract says

1. The carrier agreement counts from the date of delivery.
2. The warehouse agreement counts from the date of invoice, which is usually later.
  • It excludes damaged goods.
  • It includes returns, see section 4.2.
3. The customs agreement names no starting date.

Contract\tPeriod\tStarts
Carrier\t7 years\tDelivery
Warehouse\t7 years\tInvoice
Customs\t5 years\tNot stated

Records shall be retained in a form that permits their reproduction without loss.

A query that finds the affected records:

SELECT id, delivered_at
FROM shipments
WHERE delivered_at < now() - interval '7 years'
ORDER BY delivered_at; -- the oldest first, with a comment long enough that this line must wrap or scroll

The warehouse text also covers accented and non-Latin names, such as Müller, Øresund, 東京倉庫, and Владивосток. See the carrier agreement for the full wording.";

fn everything_copies_as_it_reads<D: Driver<Window>>() {
    for width in [1280.0, 820.0, 390.0] {
        let size = (width, 600.0);
        let mut reading = open::<D>(size, written(1, false));
        reading.click(Point::new(40.0, 30.0));
        reading.press(Key::Char('a'), CONTROL);
        assert_eq!(copied(&mut reading), WHOLE);
        assert_eq!(highlighted(&mut reading, size, "all").0, WHOLE);
    }
}

fn a_selection_starts_and_ends_at_the_letters_pointed_at<D: Driver<Window>>() {
    let size = (820.0, 1400.0);
    for (from, to, expected) in [
        ("mini|mum", "carr|ier agreement counts", None),
        (
            "Ware|house",
            "Not sta|ted",
            Some("house\t7 years\tInvoice\nCustoms\t5 years\tNot sta"),
        ),
        ("FROM ship|ments", "WHERE| del", Some("ments\nWHERE")),
        ("retained| in", "reta|ined in", Some("ined")),
        (
            "excludes| dam",
            "includes| ret",
            Some(" damaged goods.\n  • It includes"),
        ),
    ] {
        let mut reading = open::<D>(size, written(1, false));
        let (start, end) = (painted(&reading).find(from), painted(&reading).find(to));
        reading.drag(start, end);
        let text = copied(&mut reading);
        assert_eq!(text, painted(&reading).highlighted());
        if let Some(expected) = expected {
            assert_eq!(text, expected);
        } else {
            assert!(
                text.starts_with("mum period") && text.ends_with("1. The carr"),
                "{text}"
            );
        }
    }
}

/// Three thousand lines of a file, of which a view's worth is laid out at a time: from a line at the top to one far below,
/// by Shift and a click, by a press that is held while the wheel turns, and all of them.
fn lines_that_are_not_laid_out_are_copied_too<D: Driver<Window>>() {
    let lines: Vec<_> = (0..3000).map(|at| format!("line {at:04} of it")).collect();
    let text = lines.join("\n");
    let opened = || {
        let mut transcript = reading::transcript();
        let message = transcript.add(Speaker::Nobody);
        let content = Content {
            speaker: Speaker::Nobody,
            title: None,
            text: (Form::File, &text),
            citations: &Citations::default(),
        };
        transcript.set(message, &content);
        let mut reading: D = open((820.0, 600.0), transcript);
        reading.click(Point::new(40.0, 30.0));
        reading.press(Key::Home, Modifiers::NONE);
        frames(&mut reading, 2);
        reading
    };
    let far = |reading: &mut D| {
        for _ in 0..5 {
            reading.wheel(fingers(-2500.0));
            frames(reading, 3);
        }
        let seen: Vec<_> = painted(reading).lines.iter().map(|it| it.words()).collect();
        let seen = seen.join("\n");
        assert!(!seen.contains("line 0003"), "it shows still");
        let there = lines.iter().enumerate().skip(100);
        let mut there = there.filter(|(_, line)| seen.contains(*line));
        there.nth(3).unwrap().0
    };
    for is_held in [false, true] {
        let mut reading = opened();
        let from = painted(&reading).find("line |0003");
        if is_held {
            reading.point(from);
            reading.frame();
            reading.button(from, false, true);
            reading.frame();
        } else {
            reading.click(from);
        }
        let last = far(&mut reading);
        let to = painted(&reading).find(&format!("line |{last:04}"));
        if is_held {
            reading.point(to);
            reading.frame();
        } else {
            reading.point(to);
            reading.frame();
            reading.button(to, true, true);
            reading.frame();
        }
        reading.button(to, false, false);
        reading.frame();
        let expected = lines[3..=last].join("\n");
        let expected = &expected["line ".len()..expected.len() - "0000 of it".len()];
        assert_eq!(copied(&mut reading), expected, "held: {is_held}");
    }
    let mut reading = opened();
    reading.click(Point::new(40.0, 30.0));
    reading.press(Key::Char('a'), CONTROL);
    assert_eq!(copied(&mut reading), text);
}

/// Letters of several code points, some of which no font composes, move nothing after them.
fn a_selection_after_letters_of_several_code_points_is_what_is_pointed_at<D: Driver<Window>>() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let marks =
        "A keybox\u{301}rd and a cafe\u{301} are named here, at such a length that it wraps";
    let emoji = format!(
        "then \u{1F44D}\u{1F3FD} goes before {family} and a \u{1F1EB}\u{1F1F7} flag before the end"
    );
    let text = format!("{marks}, {emoji}.");
    for width in [820.0, 300.0] {
        for (from, to) in [
            ("keyb", "ox\u{301}rd"),
            ("keybox\u{301}", "rd and"),
            ("a cafe\u{301}", " are named"),
            ("then \u{1F44D}\u{1F3FD}", " goes before"),
            (family, " and a "),
            ("\u{1F1EB}\u{1F1F7}", " flag before"),
        ] {
            let mut transcript = reading::transcript();
            let message = transcript.add(Speaker::Answer);
            transcript.push(message, &text);
            let mut reading = open::<D>((width, 600.0), transcript);
            let joined = format!("{from}{to}");
            let start = text.find(&joined).unwrap() + from.len();
            let place = |at: usize| painted(&reading).stop(&text, at);
            // From there to the end, and from the start to there.
            let (first, here, last) = (place(0), place(start), place(text.len() - 1));
            reading.drag(here, last);
            assert_eq!(copied(&mut reading), text[start..text.len() - 1], "{width}");
            reading.drag(first, here);
            assert_eq!(copied(&mut reading), text[..start], "{width}");
        }
    }
}

fn a_click_and_a_copy_take_the_passage_clicked_and_show_it<D: Driver<Window>>() {
    let size = (820.0, 1400.0);
    for (at, expected) in [
        ("exc|ludes", "It excludes damaged goods."),
        ("7 ye|ars", "7 years"),
        (
            "in a fo|rm",
            "Records shall be retained in a form that permits their reproduction without loss.",
        ),
    ] {
        let mut reading = open::<D>(size, written(1, false));
        let at = painted(&reading).find(at);
        reading.click(at);
        assert_eq!(painted(&reading).highlighted(), "");
        assert_eq!(copied(&mut reading), expected);
        reading.frame();
        assert_eq!(painted(&reading).highlighted(), expected);
    }
}

fn a_drag_past_the_edge_scrolls_while_the_answer_grows<D: Driver<Window>>() {
    let size = (820.0, 400.0);
    let mut reading = open::<D>(size, written(3, true));
    let mut arriving = Arriving {
        letters: (7..9).map(numbered).collect::<String>().chars().collect(),
        sent: 0,
    };
    let start = Point::new(200.0, 200.0);
    reading.button(start, false, true);
    reading.frame();
    let first = painted(&reading).lines[0].rect.top;
    reading.point(Point::new(200.0, -30.0));
    for _ in 0..400 {
        arriving.step(&mut reading);
    }
    assert_eq!(
        painted(&reading).lines[0].letters[0].0,
        "R",
        "it's at the very top"
    );
    assert!(painted(&reading).lines[0].rect.top > first);
    reading.point(Point::new(200.0, 440.0));
    for _ in 0..600 {
        arriving.step(&mut reading);
    }
    reading.button(Point::new(200.0, 440.0), false, false);
    reading.frame();
    let text = copied(&mut reading);
    assert!(text.ends_with("for the full wording."), "{text}");
    assert_eq!(text, highlighted(&mut reading, size, "past the edge").0);
}

fn a_program_sends_the_commands_that_keys_do<D: Driver<Window>>() {
    let mut reading = open::<D>((820.0, 600.0), written(1, false));
    let mut ask = |command: Command| {
        change(&mut reading).asked.push(command);
        reading.frame();
        let app = shown(&reading);
        (app.transcript.selected(), app.opened.clone())
    };
    assert_eq!(ask(Command::SelectAll).0.as_deref(), Some(WHOLE));
    assert_eq!(ask(Command::ClearSelection).0, None);
    // Where a link leads is the transcript's to say, so a program sends what the link's own control does.
    let is_on_link = |reading: &D| matches!(reading.app().focus(), Some(Id::Link(_)));
    for _ in 0..5 {
        if !is_on_link(&reading) {
            reading.tab(false);
            reading.frame();
        }
    }
    let link = shown(&reading).page().find(reading.app().focus().unwrap());
    let follow = link.unwrap().kind.click().cloned();
    change(&mut reading).asked.extend(follow);
    reading.frame();
    assert_eq!(shown(&reading).opened, ["/doc/carrier"]);
}
