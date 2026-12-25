//! A search's words in a list of entries, each with a box behind its letters.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::{Entries, Entry, EntryList, Marked};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Backend, Rect};
use native_view::{Page, Ui};
use std::ops::Range;

on_each_backend!(
    each_mark_is_behind_its_letters_on_each_line_it_is_on,
    a_roomy_list_has_more_space_in_and_between_its_entries,
);

const SAYS: &str = "one ghost by the harbor and another ghost by the sea";
/// The first ghost, and from within the last words of a line to the end, on the line after it.
const MARKS: [Range<usize>; 2] = [4..9, 30..SAYS.len()];

/// Two entries that say the same, the second with no marks.
struct Found {
    list: EntryList<usize>,
    is_roomy: bool,
}

struct Two {
    is_roomy: bool,
}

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
    fn entry(&self, index: usize) -> Result<Entry, String> {
        let marks = if index == 0 {
            MARKS.to_vec()
        } else {
            Vec::new()
        };
        Ok(Entry {
            name: Marked::from(format!("ghost {index}")),
            status: ("in content".to_owned(), usual(false).muted),
            parts: vec![Marked::new(SAYS, marks)],
        })
    }

    fn is_roomy(&self) -> bool {
        self.is_roomy
    }
}

impl App for Found {
    type Id = usize;
    type Command = ();

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        page.open(9, Control::inert("Found", Role::Group), Vec::new());
        let is_roomy = self.is_roomy;
        self.list.declare(&mut page, Two { is_roomy });
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        let place = Rect::new(0.0, 0.0, 200.0, 400.0);
        ui.place(&9, place);
        let is_roomy = self.is_roomy;
        self.list.show(ui, &usual(false), place, &Two { is_roomy });
    }
}

fn open<D: Driver<Found>>(is_roomy: bool) -> D {
    let list = EntryList::new("found");
    let mut window = D::open((200.0, 400.0), Watched::new(Found { list, is_roomy }));
    window.frame();
    window
}

fn each_mark_is_behind_its_letters_on_each_line_it_is_on<D: Driver<Found>>() {
    let window: D = open(false);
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

fn a_roomy_list_has_more_space_in_and_between_its_entries<D: Driver<Found>>() {
    let theme = usual(false);
    let [close, roomy] = [false, true].map(|is_roomy| {
        let window: D = open(is_roomy);
        let place = |id| {
            let mut places = window.app().places();
            places.find(|(own, ..)| **own == id).unwrap().1
        };
        let (first, second): (Rect, Rect) = (place(0), place(1));
        (first.height(), second.top - first.bottom)
    });
    let more = theme.space.xs2 - theme.space.xs3;
    assert!((roomy.0 - close.0 - 2.0 * more).abs() <= 1.0);
    assert!((roomy.1 - close.1 - more).abs() <= 1.0);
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
