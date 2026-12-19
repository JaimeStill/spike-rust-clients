//! What is copied is what is highlighted.

mod common;

use bakeoff_own::{Options, Screen};
use common::{ANSWER, Dice, Person, read};
use kurbo::Point;
use own_components::Theme;
use std::time::Duration;

/// Compares the clipboard with the picture, in a window tall enough to show all of it.
fn check(person: &mut Person, what: &str) -> String {
    let copied = person.copy();
    let (width, height) = person.size;
    person.resize(width, 12_000);
    let picture = read(&person.look(), &Theme::LIGHT);
    person.resize(width, height);
    if let Err(difference) = picture.shows(&copied) {
        panic!("{what}:\n{difference}");
    }
    copied
}

#[test]
fn random_drags_copy_what_they_highlight() {
    let mut dice = Dice(0x5eed_2026_1219);
    let mut full = 0;
    for (width, height, count) in [(1280, 720, 500), (820, 600, 500), (390, 720, 500)] {
        let options = Options {
            screen: Screen::Main,
            ..Options::default()
        };
        let mut person = Person::at(options, (width, height));
        let (wide, tall) = (f64::from(width), f64::from(height));
        for round in 0..count {
            let middle = Point::new(wide / 2.0, tall / 2.0);
            person.scroll(middle, (dice.roll(40.0) - 20.0) as f32);
            let from = dice.point(wide, tall - 170.0) + (0.0, 56.0);
            let to = dice.point(wide + 80.0, tall + 80.0) - kurbo::Vec2::new(40.0, 40.0);
            let presses = 1 + (dice.roll(6.0) as u8).saturating_sub(3);
            person.press(from, presses);
            person.move_to(dice.point(wide, tall));
            person.move_to(to);
            // Past the edge, the view scrolls on while the pointer rests there.
            for _ in 0..dice.roll(4.0) as u32 {
                std::thread::sleep(Duration::from_millis(1));
                person.look();
            }
            person.release(to);
            let what = format!("{width}: drag {round} of {presses} from {from:?} to {to:?}");
            full += usize::from(!check(&mut person, &what).is_empty());
        }
    }
    assert!(full > 1200, "only {full} drags selected anything");
}

#[test]
fn everything_is_copied_in_order_with_its_shape() {
    let mut person = Person::on(Screen::Main);
    person.click(Point::new(40.0, 300.0));
    person.command("a");
    let copied = check(&mut person, "all");
    let expected = "Retention of shipment records\n\nThe three contracts agree on the minimum period \
        but differ on when it starts. The short version: keep every record for seven years, counted \
        from the date of delivery.\n\nWhat each contract says\n\n1. The carrier agreement counts from \
        the date of delivery.\n2. The warehouse agreement counts from the date of invoice, which is \
        usually later.\n  • It excludes damaged goods.\n  • It includes returns, see section 4.2.\n\
        3. The customs agreement names no starting date.\n\nContract\tPeriod\tStarts\nCarrier\t7 \
        years\tDelivery\nWarehouse\t7 years\tInvoice\nCustoms\t5 years\tNot stated\n\nRecords shall \
        be retained in a form that permits their reproduction without loss.\n\nA query that finds \
        the affected records:\n\nSELECT id, delivered_at\nFROM shipments\nWHERE delivered_at < now() \
        - interval '7 years'\nORDER BY delivered_at; -- the oldest first, with a comment long enough \
        that this line must wrap or scroll\n\nThe warehouse text also covers accented and non-Latin \
        names, such as Müller, Øresund, 東京倉庫, and Владивосток. See the carrier agreement for the \
        full wording.";
    assert_eq!(copied, expected);
}

/// The point at the bar in some words, or at their start without one, from the picture.
fn before(person: &mut Person, words: &str) -> Point {
    let bar = words.find('|').unwrap_or(0);
    let words = words.replace('|', "");
    let picture = read(&person.look(), &Theme::LIGHT);
    let words: Vec<char> = words.chars().collect();
    let fits = |drawn: &[common::Drawn]| {
        let mut pairs = drawn.iter().zip(&words);
        pairs.all(|(drawn, letter)| drawn.letters.contains(letter))
    };
    let found = picture
        .letters
        .windows(words.len())
        .find(|drawn| fits(drawn));
    found.unwrap_or_else(|| panic!("{words:?} isn't shown"))[bar].at - kurbo::Vec2::new(0.0, 4.0)
}

#[test]
fn drags_from_hard_places() {
    let cases = [
        (
            "upward, from a list",
            "warehouse",
            "1.",
            "1. The carrier agreement counts from the date of delivery.\n2. The ",
        ),
        (
            "from inside a cell",
            "Ware|house",
            "Not stated",
            "house\t7 years\tInvoice\nCustoms\t5 years",
        ),
        (
            "to a block's very start",
            "from the date of delivery",
            "What each",
            "from the date of delivery.",
        ),
        (
            "upward from a block's very start",
            "What each",
            "from the date of delivery",
            "from the date of delivery.",
        ),
        (
            "to a cell's very start",
            "Carrier",
            "Delivery",
            "Carrier\t7 years",
        ),
        ("within a line", "minimum", "but", "minimum period "),
    ];
    for (what, from, to, expected) in cases {
        let mut person = Person::on(Screen::Main);
        let (from, to) = (before(&mut person, from), before(&mut person, to));
        person.drag(from, to);
        assert_eq!(check(&mut person, what), expected, "{what}");
    }
}

#[test]
fn a_drag_from_blank_space_selects_from_the_nearest_end() {
    let mut person = Person::at(
        Options {
            screen: Screen::Main,
            ..Options::default()
        },
        (1280, 1400),
    );
    let to = before(&mut person, "A query");
    person.drag(Point::new(700.0, 1200.0), to);
    let copied = check(&mut person, "from below everything");
    assert!(
        copied.starts_with("A query") && copied.ends_with("full wording."),
        "{copied:?}"
    );
}

#[test]
fn a_drag_past_the_edge_scrolls_on() {
    let mut person = Person::on(Screen::Main);
    let from = before(&mut person, "minimum");
    person.press(from, 1);
    let below = Point::new(900.0, 719.0);
    person.move_to(below);
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(5));
        person.look();
    }
    person.release(below);
    let copied = check(&mut person, "past the edge");
    assert!(
        copied.starts_with("minimum") && copied.ends_with("full wording."),
        "{copied:?}"
    );
}

#[test]
fn a_selection_made_while_the_answer_streams_neither_grows_nor_goes() {
    let mut dice = Dice(77);
    for round in 0..60 {
        let mut person = Person::on(Screen::Live);
        person.pass(Duration::from_millis(300 + dice.roll(1200.0) as u64));
        let (from, to) = (dice.point(1280.0, 500.0), dice.point(1280.0, 500.0));
        person.drag(from + (0.0, 56.0), to + (0.0, 56.0));
        let before = check(&mut person, "at first");
        for _ in 0..40 {
            person.pass(Duration::from_millis(150));
        }
        let after = check(&mut person, &format!("drag {round}, after more arrived"));
        // Markup that closes later, or a paragraph that proves to be a table, takes signs away.
        let letters = |text: &str| -> String {
            text.chars()
                .filter(|letter| letter.is_alphanumeric())
                .collect()
        };
        assert_eq!(letters(&before), letters(&after), "drag {round}");
    }
}

#[test]
fn a_selection_outlives_the_end_of_the_stream_and_a_drag_holds_the_view() {
    let mut person = Person::on(Screen::Live);
    person.pass(Duration::from_secs(1));
    let from = before(&mut person, "minimum");
    let to = before(&mut person, "differ on");
    person.press(from, 1);
    person.move_to(to);
    person.pass(Duration::from_secs(2));
    assert_eq!(
        before(&mut person, "minimum"),
        from,
        "the view moved under the pointer"
    );
    person.release(to);
    while person.program.is_live() {
        person.pass(Duration::from_millis(160));
    }
    assert_eq!(person.copy(), "minimum period but ");
}

#[test]
fn a_selection_spans_messages() {
    let mut person = Person::at(
        Options {
            screen: Screen::Main,
            earlier: 2,
            split: true,
            ..Options::default()
        },
        (900, 700),
    );
    person.click(Point::new(40.0, 300.0));
    person.command("a");
    let copied = check(&mut person, "three answers");
    assert_eq!(copied.matches("Retention of shipment records").count(), 3);
    assert!(copied.contains("full wording.\n\nRetention"));
    assert_eq!(ANSWER.matches("full wording.").count(), 1);
}

#[test]
fn two_presses_select_a_word_and_three_a_block() {
    let mut person = Person::on(Screen::Main);
    let at = before(&mut person, "minimum") + (12.0, 0.0);
    person.press(at, 2);
    person.release(at);
    assert_eq!(check(&mut person, "a word"), "minimum");
    let mut person = Person::on(Screen::Main);
    person.press(at, 3);
    person.release(at);
    let copied = check(&mut person, "a block");
    assert!(copied.starts_with("The three") && copied.ends_with("delivery."));
}

#[test]
fn a_drag_below_a_growing_answer_keeps_its_start() {
    let mut person = Person::on(Screen::Live);
    person.pass(Duration::from_secs(1));
    person.tab_to("Message");
    person.text("alpha bravo charlie");
    person.key("Enter");
    let start = before(&mut person, "alpha bravo") + (1.0, 0.0);
    person.press(start, 1);
    person.move_to(start + (60.0, 0.0));
    for _ in 0..20 {
        person.pass(Duration::from_millis(50));
    }
    let end = before(&mut person, "charlie") + (1.0, 0.0);
    assert_eq!(start.y, end.y, "the text stays under the pointer");
    person.move_to(end);
    person.release(end);
    assert_eq!(check(&mut person, "below a growing answer"), "alpha bravo ");
}
