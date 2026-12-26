//! Where the parts of a layout go, by the rules of CSS that a screen counts on, and what is made of a faulty declaration.

use native_design::layout::{Align, Breadth, Measure, Part, Places, Room};
use native_surface::{Color, Job, Laid, Line, Point, Rect, Shaped, Style, TextAlign};
use std::any::Any;
use std::fmt::Debug;
use std::rc::Rc;

/// How wide each letter of the made-up texts is, and how high a line.
const LETTER: (f32, f32) = (8.0, 20.0);

/// Lays out texts of letters that are all as wide, and counts how often it was asked.
#[derive(Default)]
struct Letters {
    asked: usize,
}

struct Words(f32);

impl Shaped for Words {
    /// One line, as wide as its letters.
    fn lines(&self, text: &str) -> Vec<Line> {
        let ends = text.char_indices().map(|it| it.0).chain([text.len()]);
        vec![Line {
            top: 0.0,
            bottom: LETTER.1,
            stops: ends
                .enumerate()
                .map(|(count, at)| (at, count as f32 * LETTER.0))
                .collect(),
            hard: false,
        }]
    }

    fn longest_word(&self) -> f32 {
        self.0
    }

    fn any(&self) -> &dyn Any {
        self
    }
}

impl<K> Measure<K> for Letters {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        let wide = |word: &str| word.chars().count() as f32 * LETTER.0;
        let (mut widest, mut across, mut count) = (0.0_f32, 0.0, 1);
        for word in job.text.split(' ') {
            if across > 0.0 && across + LETTER.0 + wide(word) > job.width {
                (across, count) = (0.0, count + 1);
            }
            across += wide(word) + if across > 0.0 { LETTER.0 } else { 0.0 };
            widest = widest.max(across);
        }
        let longest = job.text.split(' ').map(wide).fold(0.0, f32::max);
        // A word that is wider than its place breaks.
        let size = (widest.min(job.width.max(LETTER.0)), count as f32 * LETTER.1);
        Rc::new(Laid::new(job, size, count, Box::new(Words(longest))))
    }

    /// What has a name here is a running text, 400 wide on one line.
    fn size(&mut self, _: &K, room: Room) -> Option<(f32, f32)> {
        self.asked += 1;
        let lines = (400.0 / room.width()).ceil().max(1.0);
        Some((room.width().min(400.0), lines * LETTER.1))
    }
}

fn words<K>(text: &str) -> Part<K> {
    Part::words(Job::new(text, style()))
}

fn style() -> Style {
    Style {
        line: LETTER.1,
        ..Style::new(16.0, Color::new(0, 0, 0))
    }
}

fn lay<K: Clone + PartialEq + Debug>(part: Part<K>, width: f32) -> Places<K> {
    part.lay(&[], &mut Letters::default(), width)
}

fn at<K: PartialEq + Debug>(places: &Places<K>, key: &K) -> Rect {
    places.get(key).unwrap_or_else(|| panic!("no {key:?}"))
}

/// A conversation over the messages that wait and the one to write, by how high the view is and how high those messages
/// are: the shape of a session.
fn session(view: f32, waiting: f32) -> [Rect; 3] {
    let page = Part::column().min_height(view).with([
        Part::open("talk").flex_share(1.0).min_height(100.0),
        Part::open("waiting")
            .flex_share(1.0)
            .min_height(waiting.min(80.0))
            .max_height(waiting),
        Part::sized("message", (0.0, 40.0)),
    ]);
    let places = lay(page, 300.0);
    ["talk", "waiting", "message"].map(|key| at(&places, &key))
}

#[test]
fn two_that_scroll_share_what_the_rest_leaves_and_neither_has_more_than_it_needs() {
    let heights = |view, waiting| session(view, waiting).map(|it| it.height());
    assert_eq!(heights(640.0, 100.0), [500.0, 100.0, 40.0]);
    assert_eq!(heights(640.0, 900.0), [300.0, 300.0, 40.0]);
    // Where one has its least, the other takes what is left.
    assert_eq!(heights(230.0, 900.0), [100.0, 90.0, 40.0]);
    // Where all have their least the page is higher than the view, and nothing gives way.
    assert_eq!(heights(150.0, 900.0), [100.0, 80.0, 40.0]);
}

/// The fault of 2026-12-24: one part gave way, and what stood under it stayed where it was. A part has no place of its own to
/// forget here.
#[test]
fn whatever_gives_way_no_part_lies_over_another() {
    for view in (0..80).map(|it| it as f32 * 10.0) {
        for waiting in [0.0, 30.0, 80.0, 333.0, 5000.0] {
            let [talk, beside, message] = session(view, waiting);
            assert_eq!(talk.bottom, beside.top, "{view}, {waiting}");
            assert_eq!(beside.bottom, message.top, "{view}, {waiting}");
        }
    }
}

#[test]
fn a_row_goes_on_beneath_where_there_is_no_room_and_a_text_in_it_breaks() {
    let row = |width| {
        let row = Part::row().wrap().gap(8.0).align_items(Align::Center);
        let row = row.with([
            Part::sized("one", (100.0, 40.0)),
            Part::sized("two", (100.0, 20.0)),
            words("a text that is long").key("text").min_width(0.0),
        ]);
        let places = lay(row, width);
        ["one", "two", "text"].map(|key| at(&places, &key))
    };
    let [one, two, text] = row(400.0);
    assert_eq!((one.left, two.left, text.left), (0.0, 108.0, 216.0));
    assert_eq!((one.top, two.top, text.top), (0.0, 10.0, 10.0));
    let [one, two, text] = row(120.0);
    assert_eq!((one.left, two.left, text.left), (0.0, 0.0, 0.0));
    assert_eq!((one.top, two.top, text.top), (0.0, 48.0, 76.0));
    assert_eq!((text.width(), text.height()), (120.0, 40.0));
}

#[test]
fn the_lines_that_a_row_wraps_into_stand_as_far_apart_as_its_row_gap_says() {
    let row = |width| {
        let row = Part::row().wrap().gap(8.0).row_gap(2.0);
        let row = row.with(["one", "two"].map(|key| Part::sized(key, (100.0, 20.0))));
        at(&lay(row, width), &"two").corner()
    };
    assert_eq!((row(300.0).x, row(300.0).y), (108.0, 0.0));
    assert_eq!((row(120.0).x, row(120.0).y), (0.0, 22.0));
}

/// CSS's own surprise: in a row nothing is narrower than its longest word, unless it is told that it may be.
#[test]
fn a_part_of_a_row_is_as_wide_as_its_longest_word_at_the_least() {
    let row = |least: Option<f32>| {
        let text = words("extraordinarily long").key("text");
        let text = match least {
            Some(least) => text.min_width(least),
            None => text,
        };
        let row = Part::row().with([text, Part::sized("end", (60.0, 20.0)).shrink(0.0)]);
        at(&lay(row, 100.0), &"text").width()
    };
    assert_eq!(row(None), 120.0);
    assert_eq!(row(Some(0.0)), 40.0);
}

#[test]
fn parts_that_share_a_row_are_as_wide_whatever_is_in_them() {
    let share = |key, text| words(text).key(key).flex_share(1.0);
    let places = lay(
        Part::row().with([share("a", "one"), share("b", "fourteen")]),
        200.0,
    );
    assert_eq!(["a", "b"].map(|it| at(&places, &it).width()), [100.0; 2]);
}

#[test]
fn what_shares_a_place_has_room_for_the_largest_whichever_shows() {
    for shown in 0..3 {
        let parts = [20.0, 70.0, 40.0].into_iter().enumerate();
        let stack = Part::stack().with(parts.map(|(index, high)| {
            Part::sized(index, (0.0, high))
                .align_self(Align::Start)
                .hidden(index != shown)
        }));
        let page = Part::column().with([stack, Part::sized(9, (0.0, 10.0))]);
        let places = lay(page, 200.0);
        assert_eq!(at(&places, &9).top, 70.0, "{shown}");
        let seen: Vec<usize> = places.keyed().map(|it| *it.0).collect();
        assert_eq!(seen, [shown, 9]);
    }
}

/// A declaration holds nothing of a screen, so one is held to another as any other value is.
#[test]
fn what_is_declared_is_a_value() {
    let page = |gap| {
        Part::column()
            .gap(gap)
            .with([Part::named("one"), words("two")])
    };
    assert_eq!(page(8.0), page(8.0).clone());
    assert_ne!(page(8.0), page(4.0));
}

/// The rules try a part in several widths, and in the same one again for each part around it.
#[test]
fn what_is_measured_is_asked_once_for_each_width_however_deep_it_lies() {
    for depth in [1, 6, 16] {
        let mut part = Part::named("deep");
        for level in 0..depth {
            let around = if level % 2 == 0 {
                Part::row()
            } else {
                Part::column()
            };
            part = around.with([part]);
        }
        let mut letters = Letters::default();
        let _ = part.lay(&[], &mut letters, 300.0);
        assert!(letters.asked <= 5, "{} at {depth}", letters.asked);
    }
}

/// Parts that are put in a stack one after the other are in its one place, as those are that come at once.
#[test]
fn a_part_added_to_a_stack_shares_its_place() {
    let stack = Part::stack().with([Part::sized("one", (0.0, 20.0))]);
    let places = lay(stack.with([Part::sized("two", (0.0, 40.0))]), 100.0);
    assert_eq!(
        (at(&places, &"one").top, at(&places, &"two").top),
        (0.0, 0.0)
    );
    assert_eq!(places.height(), 40.0);
}

/// What grows has its own width first, so it goes to another line where it has no room, and there it fills the line.
#[test]
fn what_grows_fills_the_line_that_it_comes_to_stand_in() {
    let row = |width| {
        let row = Part::row().wrap().with([
            Part::sized("name", (100.0, 20.0)),
            Part::sized("end", (60.0, 20.0)).grow(1.0),
        ]);
        let places = lay(row, width);
        let end = at(&places, &"end");
        (end.left, end.top, end.right)
    };
    assert_eq!(row(200.0), (100.0, 0.0, 200.0));
    assert_eq!(row(150.0), (0.0, 20.0, 150.0));
}

#[test]
fn a_width_is_wide_from_the_web_client_s_break_on() {
    let of = [767.9, 768.0].map(Breadth::of);
    assert_eq!(of, [Breadth::Narrow, Breadth::Wide]);
}

/// What an inspector writes of the boxes, each in the one around it.
#[test]
fn the_boxes_of_a_layout_can_be_read_with_their_names() {
    let page = Part::column().key("page").gap(4.0).with([
        Part::row().with([words("one").key("text")]),
        Part::sized("gone", (10.0, 10.0)).hidden(true),
    ]);
    let tree = "\
column \"page\" at 0,0 100x34
  row row at 0,0 100x20
    words \"text\" at 0,0 24x20
  sized \"gone\" at 0,24 100x10, hidden
";
    assert_eq!(lay(page, 100.0).tree(), tree);
}

/// CSS lets a margin be less than nothing, which draws a part over the one before it. Here only a `stack` does that.
#[test]
fn a_margin_below_nothing_moves_no_part_over_another() {
    let page = Part::column().with([
        Part::sized("first", (100.0, 40.0)),
        Part::sized("second", (100.0, 40.0)).margin_top(-20.0),
    ]);
    assert_eq!(lay(page, 300.0).get(&"second").map(|it| it.top), Some(40.0));
}

/// Knows how large one part is, and no other.
struct One(Letters);

impl Measure<&'static str> for One {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        Measure::<&'static str>::lay(&mut self.0, job)
    }

    fn size(&mut self, key: &&'static str, _: Room) -> Option<(f32, f32)> {
        match *key {
            "save" => Some((60.0, 30.0)),
            "folded" => Some((0.0, 0.0)),
            _ => None,
        }
    }
}

fn lay_for(page: &[&'static str], parts: Part<&'static str>) -> Places<&'static str> {
    parts.lay(page, &mut One(Letters::default()), 300.0)
}

#[test]
fn what_the_page_has_and_the_layout_places_is_no_fault() {
    let parts = Part::column().with([Part::named("save"), words("beside it").key("note")]);
    let places = lay_for(&["save"], parts);
    assert_eq!(at(&places, &"save"), Rect::new(0.0, 0.0, 300.0, 30.0));
    assert_eq!(at(&places, &"note").top, 30.0);
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "the page has \"send\", and the layout shows it nowhere")
)]
fn a_control_that_was_given_no_place_is_said() {
    let _ = lay_for(
        &["save", "send"],
        Part::column().with([Part::named("save")]),
    );
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "the page has \"save\", and the layout shows it nowhere")
)]
fn a_control_of_the_page_that_is_hidden_has_no_place() {
    let _ = lay_for(
        &["save"],
        Part::column().with([Part::row().hidden(true).with([Part::named("save")])]),
    );
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "\"sevd\" is laid out, and the screen knows nothing of it")
)]
fn a_part_that_the_screen_knows_nothing_of_is_said() {
    let _ = lay_for(&[], Part::column().with([Part::named("sevd")]));
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "two parts are called \"save\"")
)]
fn a_name_that_two_parts_have_is_said() {
    let _ = lay_for(
        &[],
        Part::column().with([Part::named("save"), Part::named("save")]),
    );
}

#[test]
fn a_name_that_no_part_has_is_nowhere() {
    let places = lay_for(&["save"], Part::column().with([Part::named("save")]));
    assert!(places.get(&"save").is_some());
    assert_eq!(places.get(&"send"), None);
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "words holds no parts, and was given some")
)]
fn a_part_put_in_what_holds_none_is_said() {
    let _ = lay_for(&[], words("a text").with([Part::named("save")]));
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "the layout has \"send\" before \"save\", and the page after it")
)]
fn an_order_that_isn_t_the_page_s_is_said() {
    let parts = ["send", "save"].map(|key| Part::sized(key, (10.0, 10.0)));
    let _ = lay_for(&["save", "send"], Part::row().with(parts));
}

#[test]
#[cfg_attr(debug_assertions, should_panic(expected = "it was to be NaN wide"))]
fn a_width_that_is_no_number_is_said() {
    let _ = Part::column().with([Part::named("save")]).lay(
        &["save"],
        &mut One(Letters::default()),
        f32::NAN,
    );
}

/// What is laid out where nothing panics, and what was wrong in it.
fn released(
    page: &[&'static str],
    parts: Part<&'static str>,
    width: f32,
) -> (Places<&'static str>, Vec<String>) {
    let places = parts.lay_as_released(page, &mut One(Letters::default()), width);
    let faults = places.faults().to_vec();
    (places, faults)
}

/// A person has to see it, reach it and press it, whatever the program did wrong.
#[test]
fn in_a_release_a_control_without_a_place_gets_one_beneath_all_others() {
    let parts = || Part::column().with([Part::sized("first", (0.0, 50.0))]);
    let hidden = Part::row().hidden(true).with([Part::named("save")]);
    let nothing = Part::sized("save", (0.0, 0.0));
    for (own, parts) in [
        ("left out", parts()),
        ("hidden", parts().with([hidden])),
        ("of no size", parts().with([nothing])),
    ] {
        let (places, faults) = released(&["first", "save", "lost", "folded"], parts, 300.0);
        let above = at(&places, &"first").bottom;
        let (save, lost) = (at(&places, &"save"), at(&places, &"lost"));
        assert!(save.top >= above, "{own}: {save:?}");
        assert_eq!((save.width(), save.height()), (60.0, 30.0), "{own}");
        // Nobody knows how large this one is: it has the width, and the height that a finger hits.
        assert_eq!(
            (lost.top, lost.width(), lost.height()),
            (save.bottom, 300.0, 24.0),
            "{own}"
        );
        // One that says it is of no size as it stands has that too.
        let folded = at(&places, &"folded");
        let below = Rect::new(0.0, lost.bottom, 300.0, lost.bottom + 24.0);
        assert_eq!(folded, below, "{own}");
        assert_eq!(places.height(), folded.bottom, "{own}");
        assert_eq!(faults.len(), 3, "{own}: {faults:?}");
    }
}

#[test]
fn a_release_keeps_each_fault_and_goes_on() {
    let two = || [Part::named("save"), Part::named("save")];
    let (places, faults) = released(&["save"], Part::column().with(two()), 300.0);
    assert_eq!(faults, ["two parts are called \"save\""]);
    assert!(places.get(&"save").is_some());
    for width in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let (places, faults) = released(&[], Part::column().with([Part::named("save")]), width);
        assert_eq!(faults, [format!("it was to be {width} wide")]);
        assert!(at(&places, &"save").height().is_finite());
    }
    let (_, faults) = released(&["save"], Part::column().with([Part::named("save")]), 300.0);
    assert_eq!(faults, [""; 0]);
}

#[test]
fn a_text_with_its_lines_in_the_middle_stands_in_the_middle_of_a_wider_place() {
    let ink = Color::new(0, 0, 0);
    let mut heading = Job::new("one two three", Style::new(16.0, ink));
    // Broken once, at eight letters, so the widest line is "one two".
    for (align, width, left) in [
        (TextAlign::Start, 100.0, 0.0),
        (TextAlign::Center, 100.0, 22.0),
        // On one line, of thirteen letters.
        (TextAlign::Center, 300.0, 98.0),
    ] {
        heading.align = align;
        let page = Part::column().with([Part::words(heading.clone()).key(1)]);
        let places: Places<u8> = page.lay(&[1], &mut Letters::default(), width);
        let texts: Vec<_> = places.words().map(|(at, _)| at).collect();
        assert_eq!(texts, [Point::new(left, 0.0)], "{align:?} in {width}");
        // Asked for by its key it is the same one.
        let (at, own) = places.laid(&1).unwrap();
        assert_eq!((at, &*own.job.text), (texts[0], "one two three"));
        assert_eq!(places.laid(&2).map(|it| it.0), None);
    }
}
