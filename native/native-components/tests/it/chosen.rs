//! The chosen row of a tree: it is filled from edge to edge, and nothing of it or of another moves.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::{Asks, Row, Rows, Theme, Tree};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::aria::Action;
use native_interface::{Branch, Control, Kind, Many, node_id};
use native_surface::{Backend, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    choosing_a_row_moves_nothing_and_fills_it_from_edge_to_edge,
    a_chosen_row_has_a_bar_before_its_words_that_no_other_has,
);

const NAMES: [&str; 3] = [
    "operations-planning",
    "The harbor and the border",
    "\u{6771}\u{4eac}\u{5009}\u{5eab}\u{3068}\u{306e}\u{5951}\u{7d04}",
];
const HEIGHT: f32 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Tree,
    Row(usize),
}

/// The rows, of which one is chosen, or none.
#[derive(Clone, Copy)]
struct Things(Option<usize>);

impl Many<Id, usize> for Things {
    fn count(&self) -> usize {
        NAMES.len()
    }
    fn id(&self, index: usize) -> Id {
        Id::Row(index)
    }
    fn index(&self, id: &Id) -> Option<usize> {
        match id {
            Id::Row(index) => Some(*index),
            Id::Tree => None,
        }
    }
    fn control(&self, index: usize) -> Control<usize> {
        let kind = Kind::Row {
            activate: Some(index),
            moves: Vec::new(),
            acts: Vec::new(),
        };
        let mut row = Control::new(NAMES[index], kind);
        row.branch = Some(self.branch(index));
        row
    }
    fn version(&self) -> u64 {
        self.0.map_or(0, |it| it as u64 + 1)
    }
    fn stop(&self) -> Option<usize> {
        Some(0)
    }
}

impl Rows<Id, usize> for Things {
    fn row(&self, index: usize) -> Row {
        Row {
            mark: Some(("query".to_owned(), Asks::Nothing)),
            ..Row::new(NAMES[index])
        }
    }
    fn branch(&self, index: usize) -> Branch {
        Branch {
            level: 1,
            position: index + 1,
            siblings: NAMES.len(),
            is_open: None,
            is_chosen: self.0 == Some(index),
        }
    }
}

struct Room {
    theme: Theme,
    tree: Tree<Id>,
    chosen: Option<usize>,
}

impl App for Room {
    type Id = Id;
    type Command = usize;

    fn page(&self) -> Page<'_, Id, usize> {
        let mut page = Page::default();
        self.tree
            .declare(&mut page, (Id::Tree, "Things"), Things(self.chosen));
        page
    }

    fn run(&mut self, chosen: usize, _backend: &mut dyn Backend) {
        self.chosen = Some(chosen);
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.place(&Id::Tree, window);
        self.tree.show(ui, &theme, window, &Things(self.chosen));
    }
}

/// Where each text stands, and what each row that is filled in the chosen one's color takes.
fn painted<D: Driver<Room>>(window: &D, theme: &Theme) -> (Vec<(String, Rect)>, Vec<Rect>) {
    let (mut texts, mut fills) = (Vec::new(), Vec::new());
    for mark in window.app().marks() {
        match mark {
            Mark::Text(it) => texts.push((it.text.clone(), it.rect)),
            Mark::Fill(rect, color) if *color == theme.accent.tint => fills.push(*rect),
            _ => {}
        }
    }
    (texts, fills)
}

/// In a pane with room for a name and what is beside it, in one with room for a part of the names, and in one with none.
fn choosing_a_row_moves_nothing_and_fills_it_from_edge_to_edge<D: Driver<Room>>() {
    for text in [Theme::TEXT, Theme::LARGEST] {
        let theme = usual(false).with_text(text);
        for width in [100.0, 180.0, 400.0] {
            let width = (width * text / Theme::TEXT).round();
            let room = Room {
                theme: theme.clone(),
                tree: Tree::new("things"),
                chosen: None,
            };
            let mut window = D::open((width, HEIGHT), Watched::new(room));
            window.rest();
            let (before, filled) = painted(&window, &theme);
            assert_eq!(before.len(), 2 * NAMES.len());
            assert_eq!(filled, []);
            for index in 0..NAMES.len() {
                window.app_mut().app.chosen = Some(index);
                window.frame();
                window.rest();
                let place = window.app().extent(&Id::Row(index)).unwrap();
                // The scroll bar's strip is the list's too.
                let whole = Rect {
                    left: 0.0,
                    right: width,
                    ..place
                };
                let (texts, filled) = painted(&window, &theme);
                assert_eq!(texts, before, "{index} is chosen at {width}");
                assert_eq!(filled, [whole], "{index} is chosen at {width}");
            }
        }
    }
}

/// A color alone doesn't tell that a row is chosen: it has a bar along its left edge, whatever else the row is. A row that is pointed at, or has the keyboard, has none.
fn a_chosen_row_has_a_bar_before_its_words_that_no_other_has<D: Driver<Room>>() {
    for is_dark in [false, true] {
        let theme = usual(is_dark);
        let room = Room {
            theme: theme.clone(),
            tree: Tree::new("things"),
            chosen: Some(1),
        };
        let mut window = D::open((180.0, HEIGHT), Watched::new(room));
        window.rest();
        // The keyboard is on one row, then on the chosen one, and the pointer on each in turn.
        for focus in [0, 1] {
            window.ask(Action::Focus, node_id(&Id::Row(focus)));
            window.rest();
            for under in 0..NAMES.len() {
                let place = window.app().extent(&Id::Row(under)).unwrap();
                window.point(place.center());
                window.frame();
                window.rest();
                let row = window.app().extent(&Id::Row(1)).unwrap();
                let told = format!("the focus at {focus}, the pointer at {under}");
                let bars: Vec<Rect> = window
                    .app()
                    .marks()
                    .iter()
                    .filter_map(|mark| match mark {
                        Mark::Fill(rect, color) if *color == theme.accent.ink => Some(*rect),
                        _ => None,
                    })
                    .collect();
                let [bar] = bars[..] else {
                    panic!("{told}: {bars:?}")
                };
                let whole = Rect {
                    right: row.left + 4.0,
                    ..row
                };
                assert_eq!(bar, whole, "{told}");
                // The ring of the keyboard is beside it, and hides none of it.
                let rings = window.app().marks().iter().filter_map(|mark| match mark {
                    Mark::Edge(rect, ..) if rect.top >= row.top && rect.bottom <= row.bottom => {
                        Some(*rect)
                    }
                    _ => None,
                });
                let rings: Vec<Rect> = rings.collect();
                assert_eq!(rings.len(), usize::from(focus == 1), "{told}: {rings:?}");
                assert!(rings.iter().all(|it| it.left >= bar.right), "{told}");
                let texts = window.app().marks().iter();
                let mut texts = texts.filter_map(|mark| match mark {
                    Mark::Text(it) if it.text == NAMES[1] => Some(it.rect),
                    _ => None,
                });
                assert!(texts.all(|it| bar.right < it.left), "{told}: {bar:?}");
            }
        }
    }
}
