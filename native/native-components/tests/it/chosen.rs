//! The chosen row of a tree, whose name is bold and so wider than that of the others.

use crate::reading::usual;
use native_components::{Rows, Theme, Tone, Tree, Words};
use native_contract::{Driver, Mark, Painted, Watched};
use native_frame::App;
use native_interface::{Branch, Control, Kind, Many};
use native_surface::Backend;
use native_view::{Page, Ui};

on_each_backend!(choosing_a_row_moves_nothing_and_no_row_has_an_empty_line);

const NAMES: [&str; 3] = [
    "operations-planning",
    "The harbor and the border",
    "\u{6771}\u{4eac}\u{5009}\u{5eab}\u{3068}\u{306e}\u{5951}\u{7d04}",
];
const HEIGHT: f32 = 600.0;
/// By how much the windows' widths differ.
const STEP: usize = 2;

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
    fn words(&self, index: usize) -> Words<'_> {
        Words {
            name: NAMES[index].into(),
            note: "explicit",
            tone: Tone::Thing,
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

/// What each row says as it is painted, with the breaks that were put in it.
fn painted<D: Driver<Room>>(window: &D) -> Vec<&Painted> {
    let mut marks = window.app().marks().iter();
    let mut find = |name: &str| {
        let whole = |it: &Painted| it.text.replace('\n', "").starts_with(name);
        marks.find_map(|mark| match mark {
            Mark::Text(text) if whole(text) => Some(text),
            _ => None,
        })
    };
    NAMES
        .map(|name| find(name).unwrap_or_else(|| panic!("no {name}")))
        .into()
}

/// Over all these widths each name that has a bold form fits on a line at some, and not once it is bold.
fn choosing_a_row_moves_nothing_and_no_row_has_an_empty_line<D: Driver<Room>>() {
    let theme = usual(false);
    let around = 2.0 * theme.space.xs3;
    // How wide each is on one line, as it is and once it is chosen.
    let mut wide = [(0.0_f32, 0.0_f32); NAMES.len()];
    for width in (100..400).step_by(STEP) {
        let room = Room {
            theme: theme.clone(),
            tree: Tree::new("things"),
            chosen: None,
        };
        let mut window = D::open((width as f32, HEIGHT), Watched::new(room));
        window.rest();
        let places = |window: &D| {
            let place = |index| window.app().extent(&Id::Row(index));
            [0, 1, 2].map(|index| place(index).unwrap_or_else(|| panic!("no row {index}")))
        };
        let before = places(&window);
        // Which letters begin a line, without the breaks that were put in: choosing a row moves none to another.
        let begins = |text: &Painted| -> Vec<usize> {
            let put = |at: usize| text.text[..at].matches('\n').count();
            let lines = text.lines.iter().filter_map(|line| line.stops.first());
            lines.map(|(at, _)| at - put(*at)).collect()
        };
        let texts = painted(&window);
        for (index, text) in texts.iter().enumerate() {
            let high = before[index].height();
            let gap = high - around - text.rect.height();
            assert!((0.0..1.0).contains(&gap), "{gap} under {index} at {width}");
            let lines = text.lines.iter();
            let empty = lines.filter(|it| it.stops.len() < 2);
            assert_eq!(empty.count(), 0, "an empty line in {index} at {width}");
            if text.lines.len() == 1 {
                wide[index].0 = text.rect.width();
            }
        }
        let was: Vec<Vec<usize>> = texts.into_iter().map(begins).collect();
        for (index, was) in was.iter().enumerate() {
            window.app_mut().app.chosen = Some(index);
            window.frame();
            window.rest();
            assert_eq!(places(&window), before, "{index} is chosen at {width}");
            let bold = painted(&window)[index];
            assert_eq!(begins(bold), *was, "{index} at {width}");
            if bold.lines.len() == 1 {
                wide[index].1 = bold.rect.width();
            }
        }
    }
    // So one of the widths had room for the one and not for the other.
    for (plain, bold) in &wide[..2] {
        assert!(*plain > 0.0 && bold - plain > STEP as f32, "{wide:?}");
    }
}
