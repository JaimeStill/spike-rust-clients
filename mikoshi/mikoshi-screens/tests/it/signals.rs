//! The signal flow as a person meets it: what its lanes say, that nothing over them moves as events come, when it asks for a
//! frame, what is told of it, the job a person chooses, and the list of its events.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{
    self, Announced, Shown, extent, open_at, press, rest, says, start, state, tab_to,
};
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::signals::{LaneKind, Signal};
use mikoshi_fixture::relay::{Passed, Run, at, busy, retried};
use mikoshi_screens::screen::{Id, LanePart, Region};
use mikoshi_state::focus::{InDialog, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Source};
use mikoshi_state::settings::TextSize;
use native_contract::{Driver, Mark};
use native_core::error::Error as ServiceError;
use native_interface::aria::Action;
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Point, Rect, Wheel};
use std::time::Duration;

const SIZES: [(f32, f32); 2] = [(1280.0, 720.0), (390.0, 844.0)];
const JOB: Id = Id::View(InView::Job);
const EVENTS: Id = Id::View(InView::Events);

fn silent(_: &Request) -> Option<Answer> {
    None
}

type Window = Shown;

/// The view as it opens, its read not begun.
fn opened(size: (f32, f32), text: TextSize) -> Window {
    let place = Location::read("/signals");
    open_at(start(place, text), silent as support::Answers, size)
}

/// Tells what the relay gives, and shows one frame, as it is on a person's screen when events come one after the other.
fn hear(window: &mut Window, heard: impl IntoIterator<Item = Heard>) {
    let mut listens = state(window).listens().into_iter();
    let read = listens.find(|it| it.source == Source::Signals);
    let read = read.unwrap_or_else(|| panic!("nothing reads the relay"));
    for heard in heard {
        window.app_mut().app.feed_mut().state.hear(&read, heard);
    }
    window.frame();
}

fn tell(window: &mut Window, events: &[Passed]) {
    let each = events.iter().map(|it| {
        let event = Told::Event(Signal::read(&it.json));
        Heard::Signal(event, it.at.parse().unwrap())
    });
    hear(window, each);
}

fn connect(window: &mut Window) {
    let heard = Told::Connected { missed: true };
    hear(window, [Heard::Signal(heard, at(0).parse().unwrap())]);
}

fn time_is(window: &mut Window, ms: i64) {
    window.app_mut().app.feed_mut().now = at(ms).parse().unwrap();
}

/// One that has read these.
fn read(size: (f32, f32), events: &[Passed]) -> Window {
    let mut window = opened(size, TextSize::default());
    connect(&mut window);
    tell(&mut window, events);
    window
}

fn lane(kind: LaneKind) -> Id {
    Id::Region(Region::Lane(kind))
}

fn said(window: &Window, region: Region) -> String {
    let said = support::declared(window, region);
    said.unwrap_or_else(|| panic!("nothing says {region:?}"))
}

#[test]
fn a_job_that_was_cancelled_says_so_beside_its_name() {
    for size in SIZES {
        let run = Run::new(3, "tour.pdf", 0);
        let mut window = read(size, &[run.made(0), run.queued(5), run.started(9, 1)]);
        assert_eq!(said(&window, Region::File), "tour.pdf");
        tell(
            &mut window,
            &[run.bunrei(700, "cancelled", "bunrei", 3, "{}")],
        );
        assert_eq!(said(&window, Region::File), "Cancelled: tour.pdf");
        support::apart(&window, "a cancelled job");
    }
}

#[test]
fn each_lane_is_said_and_drawn_in_its_order_with_when_it_was() {
    use LaneKind::{BatchCommit, Docinfer, Docproc, ModelCalls, Queue, Relay};
    for size in SIZES {
        let window = read(size, &retried());
        let lanes = [Queue, Docproc, Docinfer, ModelCalls, BatchCommit, Relay];
        let mut last = 0.0;
        for kind in lanes {
            let place = extent(&window, &lane(kind));
            assert!(place.top >= last, "{kind} at {size:?}");
            last = place.bottom;
            let track = Id::Region(Region::LanePart(kind, LanePart::Track));
            let track = extent(&window, &track);
            assert!(track.width() > 200.0, "{kind} at {size:?}: {track:?}");
        }
        let queue = said(&window, Region::Lane(Queue));
        assert_eq!(queue, "queue\n300ms, from 100ms to 400ms", "{size:?}");
        let calls = said(&window, Region::Lane(ModelCalls));
        assert!(calls.ends_with("\n8 calls, 860ms total"), "{calls}");
        assert_eq!(said(&window, Region::File), "ghost-tape-3.ogg");
        support::apart(&window, "the signals");
    }
}

/// Where each of what stands over the lanes is, from the top, and the first lane.
fn stands(window: &Window) -> Vec<(f32, f32)> {
    let over = [Region::Queue, Region::Retries].map(Id::Region);
    let all = [EVENTS, JOB].into_iter().chain(over);
    let places = all.map(|id| extent(window, &id));
    places.map(|it| (it.top, it.bottom)).collect()
}

/// Thirteen attempts that failed, of files whose names no line holds.
fn failures() -> Vec<Passed> {
    let name = "a-collection-of-every-intercept-of-the-night-".repeat(4);
    let each = (0..13).flat_map(|number| {
        let run = Run::new(200 + number, &format!("{name}{number}.pdf"), 30_000);
        [
            run.made(0),
            run.queued(10),
            run.started(20, 1),
            run.attempt_failed(30, 1),
            run.started(40, 2),
        ]
    });
    each.collect()
}

#[test]
fn nothing_over_the_lanes_moves_as_events_come_and_seconds_pass() {
    let sizes = [TextSize::default(), TextSize::Largest];
    for (size, text) in SIZES.into_iter().zip(sizes).chain([(SIZES[1], sizes[0])]) {
        let mut window = opened(size, text);
        connect(&mut window);
        let empty = stands(&window);
        let waits = Run::new(1, "one.pdf", 0);
        tell(&mut window, &[waits.made(0), waits.queued(10)]);
        let first = extent(&window, &lane(LaneKind::Queue)).top;
        assert_eq!(stands(&window), empty, "the first job at {size:?}");
        for second in [1, 9, 10, 75, 4_000] {
            time_is(&mut window, second * 1_000);
            window.frame();
            assert_eq!(stands(&window), empty, "after {second} s at {size:?}");
        }
        assert_eq!(said(&window, Region::Retries), "Retries: none");
        tell(&mut window, &busy());
        assert_eq!(stands(&window), empty, "{size:?}");
        tell(&mut window, &failures());
        let retries = said(&window, Region::Retries);
        assert!(retries.starts_with("Retries: 2"), "{retries}");
        assert_eq!(stands(&window), empty, "the retries at {size:?}");
        assert_eq!(extent(&window, &lane(LaneKind::Queue)).top, first);
        // Cut, it ends in an ellipsis, and a tool has it whole.
        let shown = support::text_with(&window, "Retries: 2");
        let shown = &shown.unwrap_or_else(|| panic!("no retries")).text;
        assert!(shown.ends_with('\u{2026}') && retries.len() > shown.len());
    }
}

#[test]
fn before_a_job_is_read_the_choice_says_so_and_nothing_can_be_chosen() {
    for size in SIZES {
        let mut window = opened(size, TextSize::default());
        assert_eq!(said(&window, Region::Reading), "Connecting\u{2026}");
        connect(&mut window);
        assert_eq!(said(&window, Region::Reading), "Reading live");
        assert!(says(&window, "No job read yet"), "{size:?}");
        let choice = support::heard(&window, &JOB).unwrap();
        assert!(choice.disabled, "{choice:?}");
        assert!(support::declared(&window, Region::File).is_none());
    }
}

/// How long until the window asks for a frame.
fn asks(window: &Window) -> Option<Duration> {
    window.wakes()
}

#[test]
fn a_wait_is_counted_a_frame_a_second_and_at_rest_none_is_asked_for() {
    let mut window = read(SIZES[0], &retried());
    time_is(&mut window, 60_000);
    rest(&mut window);
    assert_eq!(asks(&window), None, "all is over");

    let waits = Run::new(1, "one.pdf", 50_000);
    tell(&mut window, &[waits.made(0), waits.queued(0)]);
    rest(&mut window);
    assert_eq!(asks(&window), Some(Duration::from_secs(1)));
    let line = "Queue: 1 job waiting, oldest one.pdf for";
    assert_eq!(said(&window, Region::Queue), format!("{line} 10s"));
    time_is(&mut window, 61_300);
    window.frame();
    assert_eq!(said(&window, Region::Queue), format!("{line} 11s"));
    assert_eq!(asks(&window), Some(Duration::from_millis(700)));

    // Where the relay can't be read, nothing is known to go on.
    let lost = ServiceError::Network("the connection was lost".to_owned());
    let lost = Heard::Signal(Told::Lost(lost.into()), at(61_300).parse().unwrap());
    hear(&mut window, [lost]);
    rest(&mut window);
    assert_eq!(asks(&window), None, "it is lost");
    connect(&mut window);
    tell(&mut window, &[Run::new(2, "two.pdf", 61_300).queued(0)]);
    assert!(asks(&window).is_some());

    // Nor where the reading broke down.
    hear(&mut window, [Heard::Lost]);
    rest(&mut window);
    assert_eq!(asks(&window), None, "it ended");
    let line = said(&window, Region::Queue);
    time_is(&mut window, 90_000);
    window.frame();
    assert_eq!(said(&window, Region::Queue), line);
    let again = mikoshi_state::command::Command::Reload;
    window.app_mut().app.feed_mut().state.run(again).unwrap();
    connect(&mut window);
    tell(&mut window, &[Run::new(3, "three.pdf", 90_000).queued(0)]);
    assert!(asks(&window).is_some());

    // Nor while it doesn't show.
    let home = mikoshi_state::command::Command::Open(Location::HOME);
    window.app_mut().app.feed_mut().state.run(home).unwrap();
    rest(&mut window);
    assert_eq!(asks(&window), None, "it doesn't show");
}

#[test]
fn how_the_read_stands_is_told_once_and_neither_an_event_nor_a_second() {
    let mut window = opened(SIZES[0], TextSize::default());
    let mut told = Announced::default();
    told.hear(&window);
    connect(&mut window);
    told.hear(&window);
    assert_eq!(told.times("Reading live"), 1, "{:?}", told.said);
    // A stream that is opened again says so quietly, and once.
    for _ in 0..2 {
        let again = Heard::Signal(Told::Reconnecting, at(100).parse().unwrap());
        hear(&mut window, [again]);
        rest(&mut window);
        told.hear(&window);
    }
    assert_eq!(said(&window, Region::Reading), "Reconnecting\u{2026}");
    assert_eq!(told.times("Reconnecting\u{2026}"), 1, "{:?}", told.said);
    let before = told.said.len();
    // Each try fails in its own words.
    for why in [
        "the connection was lost",
        "nothing answers",
        "it was refused",
    ] {
        let error = ServiceError::Network(why.to_owned());
        let lost = Told::Lost(error.into());
        hear(&mut window, [Heard::Signal(lost, at(0).parse().unwrap())]);
        told.hear(&window);
    }
    assert_eq!(told.said[before..].len(), 1, "{:?}", told.said);
    connect(&mut window);
    told.hear(&window);
    let before = told.said.len();
    for (index, event) in busy().iter().enumerate() {
        time_is(&mut window, 60_000 + 300 * i64::try_from(index).unwrap());
        tell(&mut window, std::slice::from_ref(event));
        told.hear(&window);
    }
    assert_eq!(told.said[before..], [] as [String; 0]);
}

#[test]
fn the_latest_job_shows_until_a_person_chooses_one_by_the_keyboard_alone() {
    for size in SIZES {
        let run = |number, name| Run::new(number, name, i64::from(number) * 1_000);
        let mut window = read(size, &run(1, "one.pdf").whole(1));
        assert_eq!(said(&window, Region::File), "one.pdf");
        tell(&mut window, &run(2, "two.pdf").whole(1));
        assert_eq!(said(&window, Region::File), "two.pdf");
        rest(&mut window);
        tab_to(&mut window, &JOB);
        press(&mut window, Key::Enter);
        press(&mut window, Key::Down);
        press(&mut window, Key::Enter);
        assert_eq!(said(&window, Region::File), "one.pdf", "{size:?}");
        tell(&mut window, &run(3, "three.pdf").whole(1));
        assert_eq!(said(&window, Region::File), "one.pdf", "it stays");
        assert_eq!(window.app().focus(), Some(&JOB));
    }
}

/// Two jobs of one file have one name, and no room tells more of it than its hint.
#[test]
fn the_file_s_hint_says_which_of_its_jobs_it_is_and_a_lane_s_when_it_was() {
    let run = Run::new(1, "one.pdf", 0);
    let mut window = read(SIZES[0], &run.whole(1));
    rest(&mut window);
    let which = format!("one.pdf \u{b7} {} \u{b7} {}", run.content(), run.job());
    let track = Id::Region(Region::LanePart(LaneKind::Queue, LanePart::Track));
    let when = said(&window, Region::Lane(LaneKind::Queue));
    let when = when.lines().nth(1).unwrap().to_owned();
    assert!(when.contains("ms, from"), "{when}");
    for (id, hint) in [(Id::Region(Region::File), which), (track, when)] {
        assert!(!says(&window, &hint), "{hint}");
        window.point(extent(&window, &id).center());
        rest(&mut window);
        assert!(says(&window, &hint), "{hint}");
        window.point(Point::new(1.0, 1.0));
        rest(&mut window);
    }
}

/// A person points at one, and another comes before the click.
#[test]
fn a_job_that_comes_moves_none_in_the_open_choice() {
    let run = |number, name| Run::new(number, name, i64::from(number) * 1_000);
    for size in SIZES {
        let mut window = read(size, &run(1, "one.pdf").whole(1));
        tell(&mut window, &run(2, "two.pdf").whole(1));
        rest(&mut window);
        tab_to(&mut window, &JOB);
        press(&mut window, Key::Enter);
        let second = window.told(|heard| {
            let list = heard.nodes[&node_id(&JOB)].children[0];
            heard.nodes[&heard.nodes[&list].children[1]].bounds.unwrap()
        });
        let across = f64::midpoint(second.left, second.right);
        let down = f64::midpoint(second.top, second.bottom);
        let at = Point::new(across as f32, down as f32);
        window.point(at);
        window.frame();
        tell(&mut window, &run(3, "three.pdf").whole(1));
        window.click(at);
        rest(&mut window);
        assert_eq!(said(&window, Region::File), "one.pdf", "{size:?}");
    }
}

/// The name gives way before the time does.
#[test]
fn the_closed_choice_shows_the_whole_time_whatever_the_name() {
    let name = "a-collection-of-every-intercept-of-the-night.pdf";
    for size in SIZES {
        let window = read(size, &Run::new(1, name, 0).whole(1));
        let shown = support::text_with(&window, "\u{b7} 4:03:00\u{a0}PM");
        let shown = &shown.unwrap_or_else(|| panic!("no time at {size:?}")).text;
        assert!(shown.contains('\u{2026}'), "{shown}");
        assert!(shown.starts_with("a-c") || size.0 < 400.0, "{shown}");
        let heard = support::heard(&window, &JOB).unwrap().value;
        let heard = heard.map(|it| it.to_string()).unwrap_or_default();
        assert_eq!(
            heard,
            format!("{name} \u{b7} Dec 19, 2026, 4:03:00\u{a0}PM")
        );
    }
}

/// Where only a letter of it was left, the time would tell nobody which file it is.
#[test]
fn with_the_largest_text_on_a_phone_the_closed_choice_keeps_the_name() {
    let name = "a-collection-of-every-intercept-of-the-night.pdf";
    let mut window = opened(SIZES[1], TextSize::Largest);
    connect(&mut window);
    tell(&mut window, &Run::new(1, name, 0).whole(1));
    assert!(!says(&window, "4:03:00\u{a0}PM"));
    let shown = support::text_with(&window, "\u{2026}").unwrap();
    assert!(shown.text.starts_with("a-co"), "{}", shown.text);
    assert!(shown.text.ends_with(".pdf"), "{}", shown.text);
}

/// Opens the list of events by its button.
fn open_events(window: &mut Window) {
    rest(window);
    window.click(support::whole(window, &EVENTS).center());
    rest(window);
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Top)));
}

/// What a tool is told of an event besides its type.
fn about(window: &Window, number: u64) -> String {
    let heard = support::heard(window, &Id::Event(number));
    let about = heard.and_then(|it| it.description);
    about.unwrap_or_else(|| panic!("nothing is said of {number}"))
}

fn numbered(count: i64, from: i64) -> Vec<Passed> {
    let run = Run::new(5, "tape.ogg", 0);
    (from..from + count).map(|at| run.part(at)).collect()
}

#[test]
fn the_events_are_read_and_opened_by_the_keyboard_alone_and_escape_goes_back() {
    for size in SIZES {
        let mut window = read(size, &retried());
        rest(&mut window);
        tab_to(&mut window, &EVENTS);
        press(&mut window, Key::Enter);
        let count = u64::try_from(retried().len()).unwrap();
        assert_eq!(
            said(&window, Region::EventsRead),
            format!("{count} events read")
        );
        assert!(
            says(&window, "bunrei.job.queued"),
            "{size:?}: from the oldest"
        );
        support::apart(&window, "the events");

        support::tab_until(&mut window, |id| matches!(id, Id::Event(_)));
        press(&mut window, Key::Home);
        assert_eq!(window.app().focus(), Some(&Id::Event(1)));
        press(&mut window, Key::Down);
        assert_eq!(window.app().focus(), Some(&Id::Event(2)));
        support::in_view(&window, &Id::Event(2));
        let closed = extent(&window, &Id::Event(2)).height();
        press(&mut window, Key::Enter);
        assert!(extent(&window, &Id::Event(2)).height() > closed + 20.0);
        assert!(about(&window, 2).contains(", data {"));
        press(&mut window, Key::Space);
        assert_eq!(extent(&window, &Id::Event(2)).height(), closed);
        assert!(about(&window, 2).ends_with(", data hidden"));
        press(&mut window, Key::End);
        assert_eq!(window.app().focus(), Some(&Id::Event(count)));
        press(&mut window, Key::Escape);
        assert_eq!(window.app().focus(), Some(&EVENTS));
    }
}

/// The fill of a row that the pointer is on covers none of the ring of the row before it.
#[test]
fn the_ring_of_an_event_is_whole_while_the_pointer_is_on_the_next() {
    let mut window = read(SIZES[0], &retried());
    open_events(&mut window);
    support::tab_until(&mut window, |id| matches!(id, Id::Event(_)));
    press(&mut window, Key::Home);
    window.point(extent(&window, &Id::Event(2)).center());
    rest(&mut window);
    let own = extent(&window, &Id::Event(1));
    let marks = window.app().marks();
    let ring = marks.iter().position(|mark| match mark {
        Mark::Edge(at, ..) => at.contains(own.center()) && at.height() < own.height() + 20.0,
        _ => false,
    });
    let ring = ring.expect("a ring");
    let next = extent(&window, &Id::Event(2));
    let is_lit = |mark: &Mark| matches!(mark, Mark::Fill(at, _) if at.top == next.top && at.height() == next.height());
    let lit = marks.iter().rposition(is_lit).expect("the next is lit");
    assert!(lit < ring, "{lit} {ring}");
}

#[test]
fn the_events_open_at_the_top_and_follow_their_end_only_while_a_person_is_there() {
    let mut window = read(SIZES[0], &numbered(40, 0));
    open_events(&mut window);
    let top = extent(&window, &Id::Event(1)).top;
    tell(&mut window, &numbered(5, 100));
    assert_eq!(extent(&window, &Id::Event(1)).top, top, "it stays");

    let comes = |window: &mut Window, from: i64| {
        tell(window, &numbered(1, from));
        rest(window);
        let newest = state(window).signals().unwrap().flow().log().read();
        window.app().whole(&Id::Event(newest)).is_some()
    };
    to_the_end(&mut window);
    support::in_view(&window, &Id::Event(45));
    assert!(comes(&mut window, 200));
    let read = said(&window, Region::EventsRead);
    assert_eq!(read, "46 events read");

    support::tab_until(&mut window, |id| matches!(id, Id::Event(_)));
    press(&mut window, Key::Home);
    assert!(!comes(&mut window, 300));
    press(&mut window, Key::End);
    assert!(comes(&mut window, 400), "by the keyboard too");
    assert!(comes(&mut window, 500), "though the focus is on another");
    // Whoever opens one reads it, and goes on as they close it.
    press(&mut window, Key::End);
    press(&mut window, Key::Up);
    let on = window.app().focus().unwrap().clone();
    let stood = extent(&window, &on).top;
    press(&mut window, Key::Enter);
    assert_eq!(extent(&window, &on).top, stood);
    assert!(!comes(&mut window, 600));
    assert_eq!(extent(&window, &on).top, stood);
    press(&mut window, Key::Enter);
    assert!(comes(&mut window, 700), "another came while it was open");
    // End goes there also from the last one itself, once that is scrolled away, and Home to the first.
    press(&mut window, Key::End);
    for (key, points) in [(Key::End, 1_500.0), (Key::Home, -1_500.0)] {
        press(&mut window, key);
        let on = window.app().focus().unwrap().clone();
        window.point(Point::new(SIZES[0].0 / 2.0, SIZES[0].1 / 2.0));
        window.wheel(Wheel {
            points,
            ..Wheel::default()
        });
        rest(&mut window);
        assert!(support::is_away(&window, &on), "{key:?}");
        press(&mut window, key);
        support::in_view(&window, &on);
    }
    press(&mut window, Key::End);
    assert!(comes(&mut window, 800));
}

fn to_the_end(window: &mut Window) {
    window.point(extent(window, &Id::Event(2)).center());
    window.wheel(Wheel {
        points: -90_000.0,
        ..Wheel::default()
    });
    rest(window);
}

#[test]
fn a_press_on_an_event_is_that_event_s_while_others_come() {
    let mut window = read(SIZES[0], &numbered(40, 0));
    open_events(&mut window);
    to_the_end(&mut window);
    let last = Id::Event(40);
    let at = support::whole(&window, &last).center();
    window.point(at);
    window.button(at, false, true);
    window.frame();
    tell(&mut window, &numbered(6, 100));
    window.button(at, false, false);
    rest(&mut window);
    assert!(!about(&window, 40).ends_with(", data hidden"));
}

/// Who holds J down goes on by one event at a time from where they are, whatever comes meanwhile.
#[test]
fn a_letter_held_down_goes_on_from_the_same_event_while_others_come() {
    let mut window = read(SIZES[0], &numbered(40, 0));
    open_events(&mut window);
    support::tab_until(&mut window, |id| matches!(id, Id::Event(_)));
    press(&mut window, Key::Home);
    for (letter, numbers) in [
        ('j', (2..=30).collect::<Vec<u64>>()),
        ('k', (1..30).rev().collect()),
    ] {
        for number in numbers {
            window.key(Key::Char(letter), Modifiers::NONE, true);
            tell(&mut window, &numbered(3, 100));
            assert_eq!(window.app().focus(), Some(&Id::Event(number)), "{letter}");
        }
        window.key(Key::Char(letter), Modifiers::NONE, false);
        rest(&mut window);
    }
}

/// The dialog holds the data of what is open, laid out once.
#[test]
fn what_is_open_and_is_let_go_of_is_held_no_more() {
    let mut window = read(SIZES[0], &numbered(3, 0));
    open_events(&mut window);
    window.click(support::whole(&window, &Id::Event(1)).center());
    rest(&mut window);
    assert!(about(&window, 1).contains(", data {"));
    assert_eq!(window.app().app.events_open(), [1]);
    tell(&mut window, &numbered(5_000, 10));
    assert!(window.app().app.events_open().is_empty());
}

/// Its ring shows whole at the top and at the end, and at each size of the text no name in it is broken within a word.
#[test]
fn the_first_and_the_last_event_show_their_ring_whole_and_every_name_is_one_line() {
    for text in [TextSize::default(), TextSize::Largest] {
        let mut window = opened(SIZES[1], text);
        connect(&mut window);
        tell(&mut window, &retried());
        open_events(&mut window);
        support::tab_until(&mut window, |id| matches!(id, Id::Event(_)));
        for key in [Key::Home, Key::End] {
            press(&mut window, key);
            let on = window.app().focus().unwrap().clone();
            let on = extent(&window, &on);
            let marks = window.app().marks().iter();
            let ring = marks.filter_map(|mark| match mark {
                Mark::Edge(edge, wide, _, shown) => {
                    Some((edge.inset(-wide / 2.0, -wide / 2.0), shown))
                }
                _ => None,
            });
            let mut ring = ring.filter(|(it, _)| it.left < on.left && it.right > on.right);
            // Rows stand on whole pixels, which the view's own edge needn't.
            let is_cut = |it: Rect, shown: &Rect| match key {
                Key::Home => it.top < shown.top - 0.5,
                _ => it.bottom > shown.bottom + 0.5,
            };
            let (around, shown) = ring.next_back().unwrap();
            assert!(!is_cut(around, shown), "{key:?}: {around:?} in {shown:?}");
        }
        let names = support::texts(&window).filter(|it| it.text == "correlationid");
        let lines: Vec<usize> = names.map(|it| it.lines.len()).collect();
        assert!(
            !lines.is_empty() && lines.iter().all(|it| *it == 1),
            "{lines:?}"
        );
    }
}

#[test]
fn an_event_that_cannot_be_read_says_why_and_none_at_all_is_said() {
    let mut window = opened(SIZES[1], TextSize::default());
    connect(&mut window);
    open_events(&mut window);
    assert!(says(&window, "No events yet."));
    assert_eq!(said(&window, Region::EventsRead), "0 events read");
    let broken = Passed {
        json: "not json".into(),
        at: at(0),
    };
    tell(&mut window, &[broken]);
    assert!(support::is_gone(&window, &Id::Region(Region::NoEvents)));
    let heard = support::heard(&window, &Id::Event(1)).unwrap();
    assert!(
        heard.label.is_some_and(|it| it.starts_with("Can't read")),
        "why"
    );
    assert!(!heard.actions.contains(&Action::Click), "nothing to open");
}
