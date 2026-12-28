//! A search's words in a list of entries, each with a box behind its letters.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::{Asks, Entries, EntryList, Marked, Row};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Backend, Rect};
use native_view::{Page, Ui, width_inside};
use std::ops::Range;

on_each_backend!(
    each_mark_is_behind_its_letters_on_each_line_it_is_on,
    what_sets_a_row_apart_stands_at_its_end_or_under_a_name_that_needs_the_room,
    a_list_fills_the_row_that_a_person_is_at_from_edge_to_edge_and_moves_nothing,
);

/// What the first says, in two parts, and what it reads as.
const PARTS: [&str; 2] = ["one ghost by the harbor", "another ghost by the sea and the old pier"];
const SAYS: &str = "one ghost by the harbor \u{b7} another ghost by the sea and the old pier";
/// The first ghost, and in the second part from within the last words of a line to the end, on the line after it.
const MARKS: [Range<usize>; 2] = [4..9, 30..SAYS.len()];

/// How far the words keep off the list's edges.
const INSET: f32 = 14.0;

/// Two entries that say the same, the second with no marks.
struct Found {
    list: EntryList<usize>,
}

struct Two;

impl Many<usize, ()> for Two {
    fn count(&self) -> usize {
        2
    }

    fn id(&self, index: usize) -> usize {
        index
    }

    fn index(&self, id: &usize) -> Option<usize> {
        Some(*id).filter(|it| *it < 2)
    }

    fn control(&self, index: usize) -> Control<()> {
        Control::button(format!("ghost {index}"), ())
    }

    fn version(&self) -> u64 {
        0
    }

    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Entries<usize, ()> for Two {
    fn entry(&self, index: usize) -> Result<Row, String> {
        let marks = |part: usize| {
            let from = SAYS.find(PARTS[part]).unwrap();
            let own = &MARKS[part];
            let is_marked = index == 0;
            Vec::from_iter(is_marked.then(|| own.start - from..own.end - from))
        };
        Ok(Row {
            mark: Some(("in details".to_owned(), Asks::Nothing)),
            more: vec![
                Marked::new(PARTS[0], marks(0)),
                Marked::new(PARTS[1], marks(1)),
            ],
            ..Row::new(format!("ghost {index}"))
        })
    }
}

impl App for Found {
    type Id = usize;
    type Command = ();

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        page.open(9, Control::inert("Found", Role::Group), Vec::new());
        self.list.declare(&mut page, Two);
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        let place = Rect::new(0.0, 0.0, 200.0, 400.0);
        ui.place(&9, place);
        self.list.show(ui, &usual(false), (place, INSET), &Two);
    }
}

fn open<D: Driver<Found>>() -> D {
    let list = EntryList::new("found");
    let mut window = D::open((200.0, 400.0), Watched::new(Found { list }));
    window.frame();
    window
}

fn each_mark_is_behind_its_letters_on_each_line_it_is_on<D: Driver<Found>>() {
    let window: D = open();
    let behind = usual(false).mark;
    let marks = window.app().marks();
    let boxes = marks.iter().filter_map(|it| match it {
        Mark::Fill(rect, color) if *color == behind => Some(*rect),
        _ => None,
    });
    let boxes: Vec<Rect> = boxes.collect();
    let mut said = marks.iter().filter_map(|it| match it {
        Mark::Text(it) if it.text == SAYS => Some(it),
        _ => None,
    });
    let said = said.next().unwrap();
    // The first is on one line, and the other goes on over the next, to the end.
    let mut expected = Vec::new();
    for mark in MARKS {
        for line in &said.lines {
            let on = line.stops.iter().filter(|(at, _)| mark.contains(at));
            let on: Vec<f32> = on.map(|(_, x)| *x).collect();
            // A line's last stop is where the next begins, and holds no letter.
            if let [first, _, ..] = on[..] {
                let is_end = |stop: &&(usize, f32)| stop.0 == mark.end;
                let end = line.stops.iter().find(is_end).or(line.stops.last());
                let place = Rect::new(first, line.top, end.unwrap().1, line.bottom);
                expected.push(place.moved(said.rect.left, said.rect.top));
            }
        }
    }
    assert!(expected.len() >= 3, "{expected:?}");
    assert_eq!(boxes.len(), expected.len());
    let is_near = |a: &Rect, b: &Rect| {
        let off = [
            a.left - b.left,
            a.top - b.top,
            a.right - b.right,
            a.bottom - b.bottom,
        ];
        off.iter().all(|it| it.abs() < 1.0)
    };
    let mut pairs = boxes.iter().zip(&expected);
    assert!(
        pairs.all(|(a, b)| is_near(a, b)),
        "{boxes:?} for {expected:?}"
    );
}

/// A list one row long, whose name is this one.
struct Long(EntryList<usize>, &'static str);

struct One(&'static str);

impl Many<usize, ()> for One {
    fn count(&self) -> usize {
        1
    }

    fn id(&self, _: usize) -> usize {
        0
    }

    fn index(&self, id: &usize) -> Option<usize> {
        Some(*id).filter(|it| *it == 0)
    }

    fn control(&self, _: usize) -> Control<()> {
        Control::button(self.0, ())
    }

    fn version(&self) -> u64 {
        0
    }

    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Entries<usize, ()> for One {
    fn entry(&self, _: usize) -> Result<Row, String> {
        Ok(Row {
            mark: Some((MARK.to_owned(), Asks::Action)),
            more: vec![SAYS.into()],
            ..Row::new(self.0)
        })
    }
}

const MARK: &str = "failed";

impl App for Long {
    type Id = usize;
    type Command = ();

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        page.open(9, Control::inert("One", Role::Group), Vec::new());
        self.0.declare(&mut page, One(self.1));
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        let window = ui.window();
        ui.place(&9, window);
        self.0
            .show(ui, &usual(false), (window, INSET), &One(self.1));
    }
}

/// The words of the row, each part whole, and none over another.
fn what_sets_a_row_apart_stands_at_its_end_or_under_a_name_that_needs_the_room<D: Driver<Long>>() {
    let long = "harbor-agreement-with-every-warehouse-and-its-amendments.pdf";
    for (width, name, is_beside) in [
        (400.0, "plan.pdf", true),
        (400.0, long, true),
        // A short name takes no more room than it needs.
        (150.0, "plan.pdf", true),
        (150.0, long, false),
    ] {
        let row = Long(EntryList::new("one"), name);
        let mut window = D::open((width, 600.0), Watched::new(row));
        window.frame();
        let place = |words: &str| {
            let mut marks = window.app().marks().iter();
            let found = marks.find_map(|it| match it {
                Mark::Text(it) if it.text == words => Some(it.rect),
                _ => None,
            });
            found.unwrap_or_else(|| panic!("no {words:?} at {width}"))
        };
        let (own, mark, more) = (place(name), place(MARK), place(SAYS));
        let told = format!("{own:?} {mark:?} {more:?} at {width}");
        assert!(own.left == INSET && more.left == INSET, "{told}");
        assert_eq!(mark.left >= own.right, is_beside, "{told}");
        assert_eq!(mark.top >= own.bottom, !is_beside, "{told}");
        if is_beside {
            // It is off the edge as the name is, or a little further where the scroll bar would touch it.
            let off = width - mark.right;
            let least = width - width_inside(width) + usual(false).space.xs3 - 1.0;
            assert!(off >= least && off <= INSET + 4.0, "{told}");
        }
        assert!(more.top >= own.bottom.max(mark.bottom) - 1.0, "{told}");
        let row = window.app().extent(&0).unwrap();
        assert!(row.bottom >= more.bottom, "{told}");
    }
}

fn a_list_fills_the_row_that_a_person_is_at_from_edge_to_edge_and_moves_nothing<
    D: Driver<Found>,
>() {
    let mut window: D = open();
    let texts = |window: &D| {
        let marks = window.app().marks().iter();
        let texts = marks.filter_map(|it| match it {
            Mark::Text(it) => Some((it.text.clone(), it.rect)),
            _ => None,
        });
        texts.collect::<Vec<_>>()
    };
    let filled = |window: &D| {
        let marks = window.app().marks().iter();
        let hover = usual(false).bg.hover;
        let fills = marks.filter_map(|it| match it {
            Mark::Fill(rect, color) if *color == hover => Some(*rect),
            _ => None,
        });
        fills.collect::<Vec<_>>()
    };
    let before = texts(&window);
    assert!(before.iter().all(|(_, it)| it.left >= INSET), "{before:?}");
    assert_eq!(filled(&window), []);
    let row = window.app().extent(&1).unwrap();
    window.point(row.center());
    // A frame finds the pointer over it, and the next draws that.
    window.frame();
    window.frame();
    // The scroll bar's strip is the list's too.
    let whole = Rect {
        left: 0.0,
        right: 200.0,
        ..row
    };
    assert_eq!(filled(&window), [whole]);
    assert_eq!(texts(&window), before);
}

/// A letter as a person sees it may be of several characters, of which a search can find the first alone.
#[test]
fn a_mark_is_of_whole_letters() {
    for (text, part, whole) in [
        // An accent that follows its letter, at the end and at the start.
        ("a cafe\u{301} here", 2..6, 2..8),
        ("e\u{301}t", 1..4, 0..4),
        // A family of three, joined, and a flag of two.
        ("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}!", 0..4, 0..18),
        ("\u{1F1EF}\u{1F1F5}", 0..4, 0..8),
        // Within a character, and past the end.
        ("東京", 1..4, 0..6),
        ("ab", 1..9, 1..2),
        ("cafe", 0..3, 0..3),
        ("e\u{301}", 1..1, 1..1),
    ] {
        let marks = |part: &Range<usize>| Marked::new(text, vec![part.clone()]);
        assert_eq!(marks(&part), marks(&whole), "{text:?} {part:?}");
        let halves = vec![whole.clone(), part.clone()];
        assert_eq!(Marked::new(text, halves), marks(&whole), "{text:?} twice");
    }
    let name = "cafe\u{301}";
    let accent = Marked::new(name, vec![Range { start: 0, end: 4 }]);
    assert_ne!(accent, Marked::new(name, Vec::new()));
}

#[test]
fn marks_are_in_order_and_none_is_over_another() {
    let marks = vec![30..35, 4..9, 6..12, 5..8, 9..10, 20..20];
    let marked = Marked::new(SAYS, marks);
    assert_eq!(marked, Marked::new(SAYS, vec![4..9, 9..10, 30..35]));
    assert_ne!(marked, Marked::new(SAYS, vec![4..9, 30..35]));
}
