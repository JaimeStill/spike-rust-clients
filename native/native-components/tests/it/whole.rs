//! Every update that an accessibility tool is sent makes a whole tree, whatever takes what shows away, and whenever. The
//! drivers apply each to AccessKit's own tree, over the one before, and panic where it isn't whole.

use crate::reading::usual;
use native_components::{Command, Names, Rows, Tone, Transcript, Tree, Words, field};
use native_contract::{Driver, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Branch, Control, Key, Kind, Many, Modifiers};
use native_markdown::Speaker;
use native_surface::{Backend, Input, Rect};
use native_view::{Page, Pressing, Ui};

on_each_backend!(what_goes_as_a_person_types_leaves_a_whole_tree);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Dialog,
    Field,
    Text,
    Tree,
    Row(usize),
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Write(String),
    Text(Command),
    Choose(usize),
}

/// What shows: a field, alone or in a dialog that may cover the rest, a text of several blocks, and this many rows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shows {
    field: Option<bool>,
    has_text: bool,
    rows: usize,
}

/// When something else shows, as an answer comes: before a frame is drawn, or once it was, as what was typed is taken over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    Before,
    After,
}

struct Room {
    shows: Shows,
    next: Option<(When, Shows)>,
    written: String,
    text: Transcript<Id>,
    tree: Tree<Id>,
}

#[derive(Clone, Copy)]
struct Things(usize);

impl Many<Id, Act> for Things {
    fn count(&self) -> usize {
        self.0
    }
    fn id(&self, index: usize) -> Id {
        Id::Row(index)
    }
    fn index(&self, id: &Id) -> Option<usize> {
        match id {
            Id::Row(index) if *index < self.0 => Some(*index),
            _ => None,
        }
    }
    fn control(&self, index: usize) -> Control<Act> {
        let kind = Kind::Row {
            activate: Some(Act::Choose(index)),
            moves: Vec::new(),
            acts: Vec::new(),
        };
        let mut row = Control::new(format!("Row {index}"), kind);
        row.branch = Some(self.branch(index));
        row
    }
    fn version(&self) -> u64 {
        self.0 as u64
    }
    fn stop(&self) -> Option<usize> {
        self.0.checked_sub(1)
    }
}

impl Rows<Id, Act> for Things {
    fn words(&self, index: usize) -> Words<'_> {
        Words {
            name: format!("Row {index}").into(),
            note: "",
            tone: Tone::Thing,
        }
    }
    fn branch(&self, index: usize) -> Branch {
        Branch {
            level: 1,
            position: index + 1,
            siblings: self.0,
            is_open: None,
            is_chosen: false,
        }
    }
}

impl Room {
    fn new(shows: Shows) -> Self {
        let names = Names {
            whole: Id::Text,
            link: |_| Id::Text,
            fold: |_| Id::Text,
            touch: |_| Id::Text,
            read: |_| None,
        };
        let mut text = Transcript::new("text", names);
        let message = text.add(Speaker::Answer);
        text.push(message, "# One\n\nTwo words.\n\n- three\n- four\n\n");
        Self {
            shows,
            next: None,
            written: String::new(),
            text,
            tree: Tree::new("rows"),
        }
    }

    fn turn(&mut self, now: When) {
        if let Some((_, shows)) = self.next.take_if(|(when, _)| *when == now) {
            self.shows = shows;
        }
    }
}

impl App for Room {
    type Id = Id;
    type Command = Act;

    fn begin(&mut self, _input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {
        self.turn(When::Before);
    }

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        let in_dialog = self.shows.field == Some(true);
        if in_dialog {
            page.cover(Some("A dialog is open".to_owned()));
        }
        let submit = Act::Choose(0);
        let field = Control::new("Words", Kind::Field { submit });
        if self.shows.field == Some(false) {
            page.add(Id::Field, field.clone());
        }
        if self.shows.has_text {
            self.text.declare(&mut page, Act::Text);
        }
        if self.shows.rows > 0 {
            let rows = Things(self.shows.rows);
            self.tree.declare(&mut page, (Id::Tree, "Things"), rows);
        }
        page.cover(None);
        if in_dialog {
            page.open(Id::Dialog, Control::inert("New", Role::Dialog), Vec::new());
            page.add(Id::Field, field);
            page.close();
            page.layer(Id::Dialog, 0, Some(Id::Field));
        }
        page.write = Some(|_, text| Some(Act::Write(text)));
        page
    }

    fn run(&mut self, act: Act, backend: &mut dyn Backend) {
        match act {
            Act::Write(text) => {
                self.written = text;
                self.turn(When::After);
            }
            Act::Text(command) => {
                self.text.run(command, backend);
            }
            Act::Choose(_) => {}
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        if self.shows.has_text {
            self.text
                .show(ui, &theme, Rect::new(0.0, 80.0, 300.0, 200.0));
        }
        if self.shows.rows > 0 {
            let place = Rect::new(0.0, 200.0, 300.0, 300.0);
            self.tree.show(ui, &theme, place, &Things(self.shows.rows));
        }
        if self.shows.field.is_some() {
            let place = Rect::new(10.0, 10.0, 290.0, 60.0);
            field(ui, &theme, &Id::Field, place, (&self.written, None));
        }
    }
}

/// From each way that has a field to each other, while letters come in every frame, and back.
fn what_goes_as_a_person_types_leaves_a_whole_tree<D: Driver<Room>>() {
    let mut all = Vec::new();
    for field in [Some(true), Some(false), None] {
        for has_text in [true, false] {
            all.extend([0, 3, 40].map(|rows| Shows {
                field,
                has_text,
                rows,
            }));
        }
    }
    let mut window = D::open((300.0, 300.0), Watched::new(Room::new(all[0])));
    let mut turned = 0;
    for from in all.iter().filter(|it| it.field.is_some()) {
        for to in &all {
            for when in [When::Before, When::After] {
                window.app_mut().app.shows = *from;
                window.frame();
                for _ in 0..4 {
                    if window.app().focus() == Some(&Id::Field) {
                        break;
                    }
                    window.tab(false);
                    window.frame();
                }
                let is_there = window.app().focus() == Some(&Id::Field);
                assert!(is_there, "no way to the field of {from:?}");
                for letter in ["a", "b", "c"] {
                    window.text(letter);
                    if letter == "b" {
                        window.app_mut().app.next = Some((when, *to));
                    }
                    window.frame();
                }
                assert_eq!(window.app().app.shows, *to, "{when:?}");
                turned += 1;
                window.press(Key::Down, Modifiers::NONE);
                // The one before is there again at once, which a tool has to be told of whole.
                window.app_mut().app.shows = *from;
                window.frame();
            }
        }
    }
    assert_eq!(turned, 12 * 18 * 2);
}
