//! Leaves of paper: that each has its place before anything shows on it, that a person stays where they are, and which one
//! they are said to read.

use crate::reading::usual;
use native_components::{Enlarge, Leaf, LeafRoom, Leaves, Over, Sheaf, Sheet, Theme};
use native_contract::{Driver, Mark, Touch, Watched, go_to};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Key, Modifiers};
use native_surface::{Backend, Level, Picture, Point, Rect, Wheel};
use native_view::{Around, Focused, Page, Ui};
use std::cell::RefCell;

on_each_backend!(
    by_the_keyboard_alone_each_end_of_ten_thousand_is_there_and_few_are_asked_for,
    another_width_leaves_a_person_as_far_down_the_same_leaf,
    what_grows_over_them_moves_none_that_is_read,
    each_is_read_at_some_place_and_words_about_it_make_it_no_other,
    the_same_leaves_again_change_nothing,
    anothers_leaves_start_at_the_top_however_alike,
    the_wheel_over_what_stands_beneath_them_turns_them,
    one_that_is_narrower_than_the_view_stands_in_its_middle,
    what_a_leaf_says_stands_where_it_is_seen,
    one_that_takes_long_says_so_and_a_tool_is_told_once_a_person_stays,
    each_can_be_gone_to_and_is_the_one_that_is_read_then,
    who_goes_to_one_as_the_wheel_still_turns_them_comes_to_that_one,
    two_fingers_draw_them_along_and_the_wheel_with_a_key_does_not,
    larger_by_any_way_leaves_what_a_person_points_at_where_it_is,
    what_comes_over_them_as_they_get_larger_moves_nothing_of_it,
    what_is_wider_than_the_view_goes_to_each_side_by_every_way,
    the_sizes_go_step_by_step_to_the_largest_that_a_leaf_can_have,
    another_width_leaves_the_size_and_the_middle_and_another_document_begins_as_it_fits,
    what_a_leaf_says_shows_whole_wherever_it_is_moved_to,
    a_size_is_told_once_a_person_stays_at_it,
);

/// The region that scrolls, what stands over the leaves in it, and the leaves.
const ALL: u8 = 0;
const HEAD: u8 = 1;
const LEAVES: u8 = 2;
const FIRST: u8 = 3;
const VIEW: (f32, f32) = (412.0, 300.0);

struct Reader {
    theme: Theme,
    leaves: Leaves<u8, u8>,
    /// Whose they are, and how high each is for its width.
    of: u8,
    shapes: Vec<f32>,
    /// How wide one is at the most.
    widest: f32,
    /// How many times as large as it fits one can show.
    most: f32,
    head: f32,
    /// How high what stands over the head is.
    first: f32,
    /// How much of the view words beneath it take.
    words: f32,
    /// What shows on every leaf.
    leaf: Leaf,
    /// Those that were asked for in the last frame.
    asked: Vec<usize>,
    time: f64,
}

impl App for Reader {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.open(ALL, Control::inert("Item", Role::Group), Vec::new());
        self.leaves.declare_around(&mut page);
        page.add(FIRST, Control::inert("First", Role::Paragraph));
        page.add(HEAD, Control::inert("Head", Role::Paragraph));
        let whole = Control::inert("Leaves", Role::Region);
        self.leaves.declare(&mut page, whole);
        page.close();
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        let view = Rect {
            bottom: window.bottom - self.words,
            ..window
        };
        ui.place(&ALL, view);
        let shapes = self.shapes.clone();
        let widest = self.widest;
        let most = self.most;
        let shape = move |index: usize, room: LeafRoom| {
            let wide = room.wide.min((widest * room.scale) as u32);
            let wide = (wide as f32 * room.size.min(most)).round() as u32;
            (wide, (wide as f32 * shapes[index]).round() as u32)
        };
        self.leaves.set(self.of, self.shapes.len(), shape);
        let asked = RefCell::new(Vec::new());
        let leaf = |index| {
            asked.borrow_mut().push(index);
            self.leaf.clone()
        };
        let (first, over) = (self.first, self.first + self.head);
        let focus = (ui.focus() == Some(&LEAVES)).then_some(Focused::Rows(100.0));
        let sheaf = Sheaf {
            room: window.height(),
            leaf: &leaf,
            sheet: Sheet {
                around: Around {
                    height: over,
                    focus,
                },
                ..Sheet::default()
            },
            over: Over {
                region: &ALL,
                height: over,
                pieces: &|each| {
                    each(&FIRST, (0.0, first));
                    each(&HEAD, (first, over));
                },
            },
        };
        let (top, _) = self.leaves.show(ui, &self.theme, view, &sheaf);
        let beneath = Rect {
            top: view.bottom,
            ..window
        };
        self.leaves.turn_over(ui, beneath);
        let start = top - over;
        ui.place(&FIRST, Rect::new(0.0, start, 200.0, start + first));
        ui.place(&HEAD, Rect::new(0.0, start + first, 200.0, top));
        self.asked = asked.into_inner();
        self.time = ui.time();
    }
}

/// Leaves of these shapes, under a head of 50, in a view that has 400 for a leaf's width, at rest.
fn open<D: Driver<Reader>>(shapes: Vec<f32>) -> D {
    let mut window = opening::<D>(shapes);
    window.rest();
    window
}

/// The same in its first frame.
fn opening<D: Driver<Reader>>(shapes: Vec<f32>) -> D {
    let mut window = D::open(
        VIEW,
        Watched::new(Reader {
            theme: usual(false),
            leaves: Leaves::new("leaves", LEAVES),
            of: 0,
            shapes,
            widest: f32::MAX,
            most: 4.0,
            head: 50.0,
            first: 0.0,
            words: 0.0,
            leaf: Leaf::Awaited("Not yet"),
            asked: Vec::new(),
            time: 0.0,
        }),
    );
    window.frame();
    window
}

fn reader<D: Driver<Reader>>(window: &D) -> &Reader {
    &window.app().app
}

fn press<D: Driver<Reader>>(window: &mut D, key: Key) {
    window.key(key, Modifiers::NONE, true);
    window.key(key, Modifiers::NONE, false);
    window.frame();
    window.rest();
}

/// Turns the wheel down by this much.
fn turn<D: Driver<Reader>>(window: &mut D, by: f32) {
    window.point(Point::new(250.0, 100.0));
    window.wheel(Wheel {
        points: -by,
        ..Wheel::default()
    });
    window.frame();
}

fn by_the_keyboard_alone_each_end_of_ten_thousand_is_there_and_few_are_asked_for<
    D: Driver<Reader>,
>() {
    let mut window = open::<D>(vec![1.5; 10_000]);
    assert_eq!(reader(&window).leaves.read(), Some(0));
    go_to(&mut window, &LEAVES);
    press(&mut window, Key::End);
    assert_eq!(reader(&window).leaves.read(), Some(9_999));
    let asked = &reader(&window).asked;
    assert!((1..=2).contains(&asked.len()), "{asked:?}");
    // It ends where the view does, to the pixel, however far down that is.
    let (_, end) = reader(&window).leaves.span();
    assert!((end - VIEW.1).abs() <= 1.0, "{end}");
    press(&mut window, Key::PageUp);
    press(&mut window, Key::PageUp);
    press(&mut window, Key::PageUp);
    assert_eq!(reader(&window).leaves.read(), Some(9_998));
    press(&mut window, Key::Home);
    assert_eq!(reader(&window).leaves.read(), Some(0));
    press(&mut window, Key::PageDown);
    let (top, _) = reader(&window).leaves.span();
    assert!(top < 0.0, "{top}");
}

/// How far down the leaf at the view's top that top is, from 0 to 1, and which it is.
fn place<D: Driver<Reader>>(window: &D) -> (usize, f32) {
    let reader = reader(window);
    let marks = window.app().marks().iter();
    let mut edges = marks.filter_map(|mark| match mark {
        Mark::Edge(rect, ..) => Some(*rect),
        _ => None,
    });
    let first = edges.next().unwrap_or(Rect::new(0.0, 0.0, 0.0, f32::NAN));
    (reader.leaves.shown().start, -first.top / first.height())
}

fn another_width_leaves_a_person_as_far_down_the_same_leaf<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![2.0; 40]);
    turn(&mut window, 50.0 + 3.0 * 812.0 + 600.0);
    window.rest();
    let (index, before) = place(&window);
    assert_eq!(index, 3);
    assert!((before - 0.75).abs() < 0.01, "{before}");
    for wide in [212.0, 812.0, 300.0, 412.0] {
        window.resize((wide, VIEW.1));
        for frame in 0..4 {
            window.frame();
            let (now, down) = place(&window);
            assert_eq!(now, 3, "{wide}, frame {frame}");
            assert!((down - before).abs() < 0.02, "{wide}: {down}");
        }
    }
}

fn what_grows_over_them_moves_none_that_is_read<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![1.0; 9]);
    turn(&mut window, 900.0);
    window.rest();
    let before = place(&window);
    for head in [250.0, 20.0, 50.0] {
        window.app_mut().app.head = head;
        for _ in 0..3 {
            window.frame();
            assert_eq!(place(&window), before, "{head}");
        }
    }
    // One who reads what stands over them stays there, though something between that and them grows.
    window.app_mut().app.first = 500.0;
    window.frame();
    turn(&mut window, -2000.0);
    turn(&mut window, 20.0);
    window.rest();
    let (before, _) = reader(&window).leaves.span();
    window.app_mut().app.head = 110.0;
    window.frame();
    assert_eq!(reader(&window).leaves.span().0, before + 60.0);
    window.app_mut().app.first = 0.0;
    window.app_mut().app.head = 50.0;
    window.rest();
    // At the very top what comes is seen.
    turn(&mut window, -2000.0);
    window.app_mut().app.head = 90.0;
    window.frame();
    assert_eq!(reader(&window).leaves.span().0, 90.0);
}

fn each_is_read_at_some_place_and_words_about_it_make_it_no_other<D: Driver<Reader>>() {
    // Some are so low that several are in view at either end.
    let shapes: Vec<f32> = [0.1, 0.1, 0.1, 1.4, 0.1, 0.2, 0.1, 0.1].to_vec();
    let mut window = open::<D>(shapes);
    let mut read = Vec::new();
    for _ in 0..200 {
        let now = reader(&window).leaves.read();
        // Words about the one that is read come, and go with the next.
        for words in [90.0, 90.0, 0.0] {
            window.app_mut().app.words = words;
            window.frame();
            assert_eq!(reader(&window).leaves.read(), now, "{read:?}, {words}");
        }
        if read.last() != Some(&now) {
            read.push(now);
        }
        turn(&mut window, 5.0);
    }
    let all: Vec<_> = (0..8).map(Some).collect();
    assert_eq!(read, all);
    // Where what stands over them has all of the view, none is.
    window.app_mut().app.head = 400.0;
    window.frame();
    turn(&mut window, -2000.0);
    assert_eq!(reader(&window).leaves.read(), None);
}

fn the_same_leaves_again_change_nothing<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![2.0; 40]);
    turn(&mut window, 3000.0);
    window.rest();
    let before = place(&window);
    // They were read anew, as where a person comes back.
    window.app_mut().app.shapes = vec![2.0; 40];
    window.frame();
    assert_eq!(place(&window), before);
}

fn anothers_leaves_start_at_the_top_however_alike<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![2.0; 40]);
    turn(&mut window, 3000.0);
    window.rest();
    assert_ne!(reader(&window).leaves.read(), Some(0));
    window.app_mut().app.of = 1;
    window.frame();
    window.rest();
    assert_eq!(reader(&window).leaves.read(), Some(0));
    assert_eq!(reader(&window).leaves.span().0, 50.0);
}

/// What stands beneath them has nothing of its own to scroll.
fn the_wheel_over_what_stands_beneath_them_turns_them<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![2.0; 40]);
    window.app_mut().app.words = 90.0;
    window.frame();
    window.rest();
    window.point(Point::new(250.0, VIEW.1 - 45.0));
    window.wheel(Wheel {
        points: -70.0,
        ..Wheel::default()
    });
    window.frame();
    assert_eq!(reader(&window).leaves.span().0, 50.0 - 70.0);
}

fn one_that_is_narrower_than_the_view_stands_in_its_middle<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![2.0; 9]);
    window.app_mut().app.widest = 300.0;
    window.app_mut().app.of = 1;
    window.frame();
    window.rest();
    let marks = window.app().marks().iter();
    let first = marks.clone().find_map(|mark| match mark {
        Mark::Edge(rect, ..) => Some(*rect),
        _ => None,
    });
    assert_eq!(first, Some(Rect::new(50.0, 50.0, 350.0, 650.0)));
}

/// A person who came to its middle sees none of its top.
fn what_a_leaf_says_stands_where_it_is_seen<D: Driver<Reader>>() {
    let mut window = open::<D>(vec![4.0; 9]);
    window.app_mut().app.leaf = Leaf::Words("It is torn.");
    for down in [0.0, 700.0, 200.0, 640.0] {
        turn(&mut window, down);
        window.rest();
        let marks = window.app().marks().iter();
        let said = marks.filter_map(|mark| match mark {
            Mark::Text(painted) => Some((painted.rect.top, painted.text.clone())),
            _ => None,
        });
        let said: Vec<_> = said.collect();
        let in_view = |it: &(f32, String)| (0.0..VIEW.1 - 20.0).contains(&it.0);
        assert!(said.iter().any(in_view), "{down}: {said:?}");
    }
}

fn texts<D: Driver<Reader>>(window: &D) -> Vec<String> {
    let marks = window.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(painted) => Some(painted.text.clone()),
        _ => None,
    });
    texts.collect()
}

fn one_that_takes_long_says_so_and_a_tool_is_told_once_a_person_stays<D: Driver<Reader>>() {
    let mut window = opening::<D>(vec![0.5; 40]);
    let began = reader(&window).time;
    while texts(&window).is_empty() {
        window.frame();
        assert!(reader(&window).time - began < 2.0, "it never says so");
    }
    let took = reader(&window).time - began;
    assert!(took > 0.3, "it said so at once, after {took}");
    // It has gone by before it could.
    assert_eq!(reader(&window).leaves.rests_at(), Some(0));
    turn(&mut window, 1000.0);
    assert_eq!(texts(&window), Vec::<String>::new());
    let read = reader(&window).leaves.read();
    assert_ne!(read, Some(0));
    assert_eq!(reader(&window).leaves.rests_at(), Some(0));
    let went = reader(&window).time;
    while reader(&window).leaves.rests_at() != read {
        window.frame();
        assert!(reader(&window).time - went < 2.0, "it is never told");
    }
    assert!(reader(&window).time - went > 0.3);
    let level = Level {
        size: (1, 1),
        pixels: [255; 4].into(),
    };
    let picture = Picture::new((1, 1), [level]);
    window.app_mut().app.leaf = picture.map_or(Leaf::Words(""), Leaf::Picture);
    window.frame();
    assert_eq!(texts(&window), Vec::<String>::new());
    window.app_mut().app.leaf = Leaf::Words("It is torn.");
    window.frame();
    let torn = texts(&window);
    assert!(
        torn.len() > 1 && torn.iter().all(|it| it == "It is torn."),
        "{torn:?}"
    );
}

/// A picture of as many pixels as its place shows as it is only where it stands on them.
#[test]
fn each_stands_on_the_displays_own_pixels() {
    let mut window = open::<native_headless::Window<Reader>>(vec![1.3; 9]);
    assert_eq!(reader(&window).leaves.room().wide, 400);
    for scale in [1.25_f32, 1.5, 2.0, 1.0] {
        window.move_to_scale(scale);
        window.frame();
        turn(&mut window, 33.0);
        assert_eq!(reader(&window).leaves.room().wide, (400.0 * scale) as u32);
        let marks = window.app().marks().iter();
        let edges = marks.filter_map(|mark| match mark {
            Mark::Edge(rect, ..) => Some([rect.left, rect.top, rect.right, rect.bottom]),
            _ => None,
        });
        let edges: Vec<f32> = edges.flatten().map(|it| it * scale).collect();
        assert!(!edges.is_empty());
        let is_on_one = |it: &f32| (it - it.round()).abs() < 0.01;
        assert!(edges.iter().all(is_on_one), "{scale}: {edges:?}");
    }
}

fn each_can_be_gone_to_and_is_the_one_that_is_read_then<D: Driver<Reader>>() {
    // Higher than the view; several in one view; both, with a low one at the end; and all of them in one view.
    let mixed = vec![1.4, 0.2, 0.2, 1.4, 0.3, 0.2];
    for shapes in [vec![1.4; 9], vec![0.2; 40], mixed, vec![0.1; 3]] {
        let count = shapes.len();
        let mut window: D = open(shapes.clone());
        for index in (0..count).chain((0..count).rev()) {
            window.app_mut().app.leaves.go_to(index);
            window.frame();
            window.rest();
            let leaves = &reader(&window).leaves;
            // Where all of them are in view nothing moves, and the first is read.
            let is_read = leaves.read() == Some(index) || shapes.len() == 3;
            assert!(is_read, "{index} of {shapes:?}");
            assert!(leaves.shown().contains(&index), "{index} of {shapes:?}");
            if shapes[index] > 1.0 {
                let (first, down) = place(&window);
                assert!(first == index && down.abs() < 0.01, "{down} of {index}");
            }
        }
        // There is none after the last.
        window.app_mut().app.leaves.go_to(count);
        window.frame();
        window.rest();
        assert_eq!(reader(&window).leaves.read(), Some(0));
    }
}

fn who_goes_to_one_as_the_wheel_still_turns_them_comes_to_that_one<D: Driver<Reader>>() {
    let mut window: D = open(vec![1.4; 40]);
    window.point(Point::new(100.0, 100.0));
    window.wheel(Wheel {
        lines: -30.0,
        points: 0.0,
    });
    window.frame();
    window.frame();
    window.app_mut().app.leaves.go_to(7);
    window.frame();
    window.rest();
    let (first, down) = place(&window);
    assert_eq!(reader(&window).leaves.read(), Some(7));
    assert!(first == 7 && down.abs() < 0.01, "{down} of {first}");
}

fn two_fingers_draw_them_along_and_the_wheel_with_a_key_does_not<D: Driver<Reader>>() {
    let mut window: D = open(vec![1.4; 40]);
    turn(&mut window, 1000.0);
    window.rest();
    let (before, _) = reader(&window).leaves.span();
    let (left, right) = (Point::new(100.0, 200.0), Point::new(200.0, 200.0));
    window.touch(0, Touch::Down(left));
    window.touch(1, Touch::Down(right));
    for (finger, at) in [(0, left), (1, right)] {
        window.touch(finger, Touch::Moved(at.moved(0.0, -40.0)));
        window.frame();
    }
    window.touch(0, Touch::Up(left));
    window.touch(1, Touch::Up(right));
    window.rest();
    let (drawn, _) = reader(&window).leaves.span();
    assert!((before - 40.0 - drawn).abs() < 1.0, "{before} {drawn}");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    for held in [D::COMMAND, shift] {
        window.point(left);
        let (lines, points) = (-3.0, -50.0);
        window.wheel_with(Wheel { lines, points }, held);
        window.rest();
        assert_eq!(reader(&window).leaves.span().0, drawn, "{held:?}");
    }
}

/// The leaves in view, each with where it is.
fn papers<D: Driver<Reader>>(window: &D) -> Vec<(usize, Rect)> {
    let marks = window.app().marks().iter();
    let edges = marks.filter_map(|mark| match mark {
        Mark::Edge(rect, ..) => Some(*rect),
        _ => None,
    });
    reader(window).leaves.shown().zip(edges).collect()
}

/// Which leaf is at a place, and which part of it, as shares of how wide and high it is.
fn spot<D: Driver<Reader>>(window: &D, at: Point) -> (usize, f32, f32) {
    let papers = papers(window);
    let is_there = |(_, it): &&(usize, Rect)| it.top <= at.y && at.y < it.bottom;
    let Some((index, it)) = papers.iter().find(is_there) else {
        panic!("no leaf is at {at:?}: {papers:?}");
    };
    let share = (at.x - it.left) / it.width();
    (*index, share, (at.y - it.top) / it.height())
}

/// How wide the leaves show.
fn wide<D: Driver<Reader>>(window: &D) -> f32 {
    papers(window)[0].1.width()
}

#[track_caller]
fn is_same_spot(now: (usize, f32, f32), before: (usize, f32, f32), what: &str) {
    assert_eq!(now.0, before.0, "{what}");
    // A pixel or two of a leaf that is 400 wide or more: each place is rounded to the display's own.
    let near = |one: f32, other: f32| (one - other).abs() < 0.006;
    let is_near = near(now.1, before.1) && near(now.2, before.2);
    assert!(is_near, "{what}: {now:?}, and it was {before:?}");
}

/// Has two fingers go apart around a place, by so many times.
fn pinch<D: Driver<Reader>>(window: &mut D, at: Point, by: f32) {
    for (finger, side) in [(0, -40.0), (1, 40.0)] {
        window.touch(finger, Touch::Down(at.moved(side, 0.0)));
        window.frame();
    }
    for (finger, side) in [(0, -40.0), (1, 40.0)] {
        window.touch(finger, Touch::Moved(at.moved(side * by, 0.0)));
    }
    window.frame();
    for finger in [0, 1] {
        window.touch(finger, Touch::Up(at));
    }
    window.rest();
}

fn enlarge<D: Driver<Reader>>(window: &mut D, to: Enlarge) {
    window.app_mut().app.leaves.enlarge(to);
    window.frame();
    window.rest();
}

fn larger_by_any_way_leaves_what_a_person_points_at_where_it_is<D: Driver<Reader>>() {
    let at = Point::new(90.0, 210.0);
    let mut window: D = open(vec![1.4; 40]);
    turn(&mut window, 3000.0);
    window.rest();
    window.point(at);
    let before = spot(&window, at);
    for lines in [1.0, 5.0, 2.0, -3.0] {
        let was = wide(&window);
        window.wheel_with(Wheel { lines, points: 0.0 }, D::COMMAND);
        window.frame();
        is_same_spot(spot(&window, at), before, "the wheel");
        assert_eq!(wide(&window) > was, lines > 0.0, "{lines}");
    }
    pinch(&mut window, at, 1.5);
    assert!(wide(&window) > 700.0);
    is_same_spot(spot(&window, at), before, "two fingers");
    pinch(&mut window, at, 0.6);
    is_same_spot(spot(&window, at), before, "two fingers together");
    // By a key or a button there is no such place, and it is what is in the middle.
    let middle = Point::new(200.0, 144.0);
    let before = spot(&window, middle);
    enlarge(&mut window, Enlarge::Larger);
    is_same_spot(spot(&window, middle), before, "a step");
    enlarge(&mut window, Enlarge::Smaller);
    is_same_spot(spot(&window, middle), before, "a step back");
    enlarge(&mut window, Enlarge::Fit);
    assert_eq!(wide(&window), 400.0);
    let (index, ..) = spot(&window, middle);
    assert_eq!(index, before.0);
    assert_eq!(
        papers(&window)[0].1.left,
        0.0,
        "as it fits it stands in the middle"
    );
}

fn what_comes_over_them_as_they_get_larger_moves_nothing_of_it<D: Driver<Reader>>() {
    let at = Point::new(90.0, 210.0);
    for head in [250.0, 20.0] {
        let mut window: D = open(vec![1.4; 40]);
        turn(&mut window, 3000.0);
        window.rest();
        window.point(at);
        let before = spot(&window, at);
        window.app_mut().app.head = head;
        let (lines, points) = (4.0, 0.0);
        window.wheel_with(Wheel { lines, points }, D::COMMAND);
        for frame in 0..3 {
            window.frame();
            assert!(wide(&window) > 500.0);
            is_same_spot(spot(&window, at), before, &format!("{head}, {frame}"));
        }
    }
}

fn what_is_wider_than_the_view_goes_to_each_side_by_every_way<D: Driver<Reader>>() {
    let mut window: D = open(vec![1.4; 40]);
    turn(&mut window, 3000.0);
    window.rest();
    let left = |window: &D| papers(window)[0].1.left;
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let to_side = |window: &mut D, lines: f32, points: f32| {
        window.point(Point::new(90.0, 100.0));
        window.wheel_with(Wheel { lines, points }, shift);
        window.frame();
        window.rest();
    };
    to_side(&mut window, 0.0, -100.0);
    assert_eq!(left(&window), 0.0, "there is nowhere to go");
    enlarge(&mut window, Enlarge::Larger);
    enlarge(&mut window, Enlarge::Larger);
    enlarge(&mut window, Enlarge::Larger);
    // 800 wide in a view of 400, by its middle.
    let top = papers(&window)[0].1.top;
    assert_eq!(left(&window), -200.0);
    to_side(&mut window, 0.0, -50.0);
    assert_eq!(left(&window), -250.0, "a touchpad, to the right");
    to_side(&mut window, 1.0, 0.0);
    assert_eq!(left(&window), -210.0, "a wheel, to the left");
    to_side(&mut window, 0.0, 900.0);
    assert_eq!(left(&window), 0.0, "no further than its edge");
    to_side(&mut window, 0.0, -900.0);
    assert_eq!(left(&window), -400.0, "nor than the other");
    assert_eq!(papers(&window)[0].1.top, top, "and not down");
    go_to(&mut window, &LEAVES);
    let before = left(&window);
    press(&mut window, Key::Left);
    assert_eq!(left(&window), before + 60.0);
    press(&mut window, Key::Right);
    assert_eq!(left(&window), before);
    // A finger draws them both ways at once.
    let top = papers(&window)[0].1.top;
    window.finger(Point::new(100.0, 100.0), true);
    window.frame();
    window.point(Point::new(180.0, 70.0));
    window.frame();
    window.finger(Point::new(180.0, 70.0), false);
    window.rest();
    let now = papers(&window)[0].1;
    assert_eq!((now.left, now.top), (before + 80.0, top - 30.0));
    // The bar beneath, from one end to the other, which scrolls nothing down.
    let bar = VIEW.1 - 6.0;
    window.drag(Point::new(200.0, bar), Point::new(2.0, bar));
    window.rest();
    assert_eq!(left(&window), 0.0);
    window.button(Point::new(395.0, bar), false, true);
    window.frame();
    window.button(Point::new(395.0, bar), false, false);
    window.rest();
    assert_eq!(left(&window), -400.0);
    assert_eq!(papers(&window)[0].1.top, now.top);
    // The wheel over it turns them down, as beside it.
    window.point(Point::new(200.0, bar));
    window.wheel(Wheel {
        points: -20.0,
        ..Wheel::default()
    });
    window.frame();
    window.rest();
    assert_eq!(papers(&window)[0].1.top, now.top - 20.0);
}

fn the_sizes_go_step_by_step_to_the_largest_that_a_leaf_can_have<D: Driver<Reader>>() {
    for (most, sizes) in [
        (4.0, vec![1.25, 1.5, 2.0, 3.0, 4.0]),
        // The limit is the shape's own, whichever that is.
        (6.0, vec![1.25, 1.5, 2.0, 3.0, 4.0, 6.0]),
        (2.5, vec![1.25, 1.5, 2.0, 2.5]),
        (1.0, vec![]),
    ] {
        let mut window: D = opening(vec![1.4; 9]);
        window.app_mut().app.most = most;
        // They are another's, which their shape is asked for anew.
        window.app_mut().app.of = 1;
        window.frame();
        window.rest();
        let size = |window: &D| reader(window).leaves.room().size;
        let can = |window: &D, to| reader(window).leaves.can(to);
        assert!(!can(&window, Enlarge::Smaller) && !can(&window, Enlarge::Fit));
        for next in &sizes {
            assert!(can(&window, Enlarge::Larger));
            enlarge(&mut window, Enlarge::Larger);
            assert_eq!(size(&window), *next, "of {most}");
            assert_eq!(wide(&window), 400.0 * next);
        }
        assert!(!can(&window, Enlarge::Larger), "{most}");
        enlarge(&mut window, Enlarge::Larger);
        // Nor does the wheel take them any further.
        window.point(Point::new(90.0, 100.0));
        let (lines, points) = (9.0, 0.0);
        window.wheel_with(Wheel { lines, points }, D::COMMAND);
        window.frame();
        assert_eq!(size(&window), sizes.last().copied().unwrap_or(1.0));
        for next in sizes.iter().rev().skip(1).chain([&1.0]).take(sizes.len()) {
            enlarge(&mut window, Enlarge::Smaller);
            assert_eq!(size(&window), *next);
        }
        assert!(!can(&window, Enlarge::Smaller));
        // Two presses in one frame are two steps.
        if sizes.len() > 1 {
            window.app_mut().app.leaves.enlarge(Enlarge::Larger);
            enlarge(&mut window, Enlarge::Larger);
            assert_eq!(size(&window), sizes[1]);
        }
    }
}

fn another_width_leaves_the_size_and_the_middle_and_another_document_begins_as_it_fits<
    D: Driver<Reader>,
>() {
    let mut window: D = open(vec![1.4; 40]);
    turn(&mut window, 3000.0);
    for _ in 0..3 {
        enlarge(&mut window, Enlarge::Larger);
    }
    window.point(Point::new(90.0, 100.0));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let points = -100.0;
    window.wheel_with(Wheel { lines: 0.0, points }, shift);
    window.frame();
    window.rest();
    let middle = |window: &D, width: f32| {
        let (index, it) = papers(window)[0];
        (index, ((width - 12.0) / 2.0 - it.left) / it.width())
    };
    let before = middle(&window, 412.0);
    for width in [612.0, 300.0, 412.0] {
        window.resize((width, VIEW.1));
        window.frame();
        window.rest();
        assert_eq!(wide(&window), 2.0 * (width - 12.0));
        let now = middle(&window, width);
        assert_eq!(now.0, before.0);
        assert!((now.1 - before.1).abs() < 0.005, "{now:?} {before:?}");
    }
    window.app_mut().app.of = 1;
    window.frame();
    window.rest();
    assert_eq!(papers(&window)[0].1.width(), 400.0);
    assert_eq!(papers(&window)[0].1.left, 0.0);
}

fn what_a_leaf_says_shows_whole_wherever_it_is_moved_to<D: Driver<Reader>>() {
    let mut window: D = open(vec![1.4; 40]);
    window.app_mut().app.leaf =
        Leaf::Words("It is torn, and none of it can be shown to anybody who asks.");
    turn(&mut window, 3000.0);
    for to in [
        Enlarge::Fit,
        Enlarge::Larger,
        Enlarge::Larger,
        Enlarge::Larger,
    ] {
        enlarge(&mut window, to);
        let marks = window.app().marks().iter();
        let words = marks.filter_map(|mark| match mark {
            Mark::Text(it) if it.text.starts_with("It is torn") => Some(it),
            _ => None,
        });
        let words: Vec<_> = words.collect();
        assert!(!words.is_empty());
        for it in words {
            let (rect, clip) = (it.rect, it.clip);
            assert!(
                rect.left >= clip.left && rect.right <= clip.right,
                "{rect:?} in {clip:?}"
            );
        }
    }
}

fn a_size_is_told_once_a_person_stays_at_it<D: Driver<Reader>>() {
    let mut window: D = open(vec![1.4; 40]);
    window.point(Point::new(90.0, 100.0));
    let told = |window: &D| reader(window).leaves.rests_size();
    let mut all = Vec::new();
    for _ in 0..12 {
        let (lines, points) = (1.0, 0.0);
        window.wheel_with(Wheel { lines, points }, D::COMMAND);
        window.frame();
        all.push(told(&window));
    }
    assert!(all.iter().all(|it| *it == 1.0), "{all:?}");
    window.rest();
    let size = reader(&window).leaves.room().size;
    assert!(size > 3.0);
    assert_eq!(told(&window), size);
}
