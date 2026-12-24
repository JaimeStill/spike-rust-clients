//! Where the parts of a layout go: the rules of CSS that a screen counts on, and a whole view as one would declare it.

use native_design::layout::{Align, Breadth, Justify, Length, Measure, Part, Places, Room, Track};
use native_toolkit::{Color, Job, Laid, Line, Rect, Shaped, Style};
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

/// CSS's own surprise: in a row nothing is narrower than its longest word, unless it is told that it may be.
#[test]
fn a_part_of_a_row_is_as_wide_as_its_longest_word_at_the_least() {
    let row = |least: Length| {
        let text = words("extraordinarily long").key("text").min_width(least);
        let row = Part::row().with([text, Part::sized("end", (60.0, 20.0)).shrink(0.0)]);
        at(&lay(row, 100.0), &"text").width()
    };
    assert_eq!(row(Length::Auto), 120.0);
    assert_eq!(row(Length::Px(0.0)), 40.0);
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
        let stack = Part::stack(parts.map(|(index, high)| {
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

/// The signal-flow view: seven lanes, each with a label, a track and a summary, in columns that all share.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Signals {
    Heading,
    Events,
    Job,
    Status,
    File,
    Queue,
    Retries,
    Waterfall,
    Axis,
    Label(usize),
    Track(usize),
    Summary(usize),
}

const LANES: [(&str, &str); 7] = [
    ("upload", "1.2 s"),
    ("queue", "0.4 s"),
    ("docproc", "12.8 s"),
    ("docinfer", "48.1 s"),
    ("model calls", "31 calls, 44.0 s"),
    ("batch commit", "avg 18 ms"),
    ("relay to browser", "p50 12 ms, p95 40 ms"),
];

/// The view as a screen would declare it, this high. The waterfall scrolls, so what is in it is a layout of its own.
fn signals(height: f32) -> Part<Signals> {
    use Signals::*;
    let (gap, close) = (8.0, 4.0);
    let head = Part::row().gap(gap).align_items(Align::Center);
    let head = head.justify_content(Justify::SpaceBetween).with([
        words("Signals").key(Heading),
        Part::sized(Events, (80.0, 32.0)).shrink(0.0),
    ]);
    let job = Part::row()
        .wrap()
        .gap(gap)
        .align_items(Align::Center)
        .with([
            Part::sized(Job, (48.0 * LETTER.0, 32.0)).min_width(0.0),
            words("212 events read").key(Status),
            words("vlf-channel-notes.pdf")
                .key(File)
                .width(Length::Share(1.0)),
        ]);
    let pressure = Part::column().gap(close).with([
        words("Queue: no job waiting").key(Queue),
        words("Retries: none").key(Retries),
    ]);
    Part::column().height(height).gap(gap).with([
        head.shrink(0.0),
        job.shrink(0.0),
        pressure.shrink(0.0),
        Part::open(Waterfall).flex_share(1.0),
    ])
}

/// Its lanes: three columns, or where it is narrow each lane's label and summary over its track.
fn waterfall(breadth: Breadth) -> Part<Signals> {
    use Signals::*;
    let track = |lane| Part::sized(Track(lane), (0.0, 12.0));
    let label = |lane: usize| words(LANES[lane].0).key(Label(lane));
    let summary = |lane: usize| words(LANES[lane].1).key(Summary(lane));
    if breadth == Breadth::Narrow {
        let lanes = (0..LANES.len()).map(|lane| {
            let said = Part::row().justify_content(Justify::SpaceBetween).gap(8.0);
            Part::column().with([said.with([label(lane), summary(lane)]), track(lane)])
        });
        return Part::column()
            .gap(8.0)
            .with([Part::sized(Axis, (0.0, 20.0))])
            .with(lanes);
    }
    let columns = [
        self::Track::FitContent(0.33),
        self::Track::Fr(1.0),
        self::Track::Px(192.0),
    ];
    let axis = [words(""), Part::sized(Axis, (0.0, 20.0)), words("")];
    let lanes = (0..LANES.len()).flat_map(|lane| {
        [
            label(lane),
            track(lane).align_self(Align::Center),
            summary(lane),
        ]
    });
    Part::grid(columns).gap(8.0).with(axis).with(lanes)
}

#[test]
fn a_waterfall_of_seven_lanes_has_its_labels_tracks_and_summaries_in_columns() {
    use Signals::*;
    let places = lay(waterfall(Breadth::of(1000.0)), 1000.0);
    let own = |key| at(&places, &key);
    let axis = own(Axis);
    // The first column is as wide as the longest label.
    assert_eq!(
        (axis.left, axis.right),
        (16.0 * 8.0 + 8.0, 1000.0 - 192.0 - 8.0)
    );
    for lane in 0..LANES.len() {
        let (label, track, summary) = (own(Label(lane)), own(Track(lane)), own(Summary(lane)));
        assert_eq!((track.left, track.right), (axis.left, axis.right), "{lane}");
        assert_eq!(
            (label.left, summary.left),
            (0.0, axis.right + 8.0),
            "{lane}"
        );
        assert_eq!(track.center().y, label.center().y, "{lane}");
        assert!(
            lane == 0 || label.top >= own(Label(lane - 1)).bottom,
            "{lane}"
        );
    }
}

/// The rows over the waterfall keep their heights, and it has the rest.
#[test]
fn the_rows_of_the_view_wrap_and_the_waterfall_has_what_they_leave() {
    use Signals::*;
    for (width, status) in [(1000.0, 48.0 * 8.0 + 8.0), (358.0, 0.0)] {
        let places = lay(signals(600.0), width);
        let own = |key| at(&places, &key);
        assert_eq!((own(Events).right, own(Status).left), (width, status));
        assert!(own(File).top >= own(Status).bottom, "{width}");
        assert_eq!(own(Queue).bottom + 4.0, own(Retries).top, "{width}");
        assert_eq!(own(Waterfall).top, own(Retries).bottom + 8.0, "{width}");
        assert_eq!(own(Waterfall).bottom, 600.0, "{width}");
    }
}

#[test]
fn where_it_is_narrow_each_lane_has_its_words_over_its_track() {
    use Signals::*;
    let places = lay(waterfall(Breadth::of(358.0)), 358.0);
    let own = |key| at(&places, &key);
    for lane in 0..LANES.len() {
        let (label, track, summary) = (own(Label(lane)), own(Track(lane)), own(Summary(lane)));
        assert_eq!((track.left, track.right), (0.0, 358.0), "{lane}");
        assert_eq!((label.left, summary.right), (0.0, 358.0), "{lane}");
        assert_eq!(track.top, label.bottom, "{lane}");
    }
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
        (*key == "save").then_some((60.0, 30.0))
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
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "no part is called \"sevd\"")
)]
fn a_place_asked_for_by_a_name_that_no_part_has_is_said() {
    let _ = lay_for(&[], Part::column().with([Part::named("save")])).get(&"sevd");
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "words holds no parts, and was given some")
)]
fn a_part_put_in_what_holds_none_is_said() {
    let _ = lay_for(&[], words("a text").with([Part::named("save")]));
}

/// A text goes on in another line, unless it is told to stay on one: it ends in an ellipsis then, and gives way in a row.
#[test]
fn a_text_wraps_unless_it_is_told_to_stay_on_one_line() {
    let said = |text: Part<&'static str>, width| {
        let row = Part::row().with([
            text.key("text"),
            Part::sized("end", (60.0, 20.0)).shrink(0.0),
        ]);
        let places = lay(row, width);
        let shown: Vec<_> = places.words().map(|it| it.1.job.text.clone()).collect();
        (at(&places, &"text"), shown)
    };
    let long = || words("one two three");
    let (place, shown) = said(long(), 124.0);
    assert_eq!((place.width(), place.height()), (64.0, 40.0));
    assert_eq!(shown, ["one two three"]);
    let (place, shown) = said(long().nowrap(), 136.0);
    // A letter more would fit without the ellipsis.
    assert_eq!((place.width(), place.height()), (76.0, 20.0));
    assert_eq!(shown, ["one two\u{2026}"]);
    let (place, shown) = said(long().nowrap(), 400.0);
    assert_eq!((place.width(), place.height()), (104.0, 20.0));
    assert_eq!(shown, ["one two three"]);
}
