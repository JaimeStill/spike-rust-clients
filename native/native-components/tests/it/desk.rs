//! A small program with every kind of control and a dialog that may cover them, for the contract to be kept with on
//! each backend. A backend that hands on a key, a click, the wheel, or a lost window wrongly breaks a rule here, so
//! that a client's own screens needn't look for that again in each of their states.

use native_components::{
    Kind as Look, Rows, Theme, Tone, Tree, Words, button, check, check_size, choice, choice_height,
    field, field_height,
};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{Key, Kind, Shortcut};
use native_toolkit::{App, Backend, Branch, Control, Effect, Many, Page, Point, Rect, Ui};

/// More rows than show at once, so that the wheel has something to move.
const ROWS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Draft,
    Loud,
    Size,
    Terms,
    Send,
    New,
    Main,
    Tree,
    Row(usize),
    Ground,
    Dialog,
    Name,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Write(Id, String),
    Send,
    Loud,
    Size(usize),
    Follow,
    GoToDraft,
    Open,
    Close,
    Row(usize),
    Choose(usize),
}

pub struct Desk {
    theme: Theme,
    draft: String,
    name: String,
    is_loud: bool,
    size: usize,
    row: usize,
    is_open: bool,
    tree: Tree<Id>,
    asked: Vec<Effect<Id>>,
}

/// The rows, of which one is current.
#[derive(Clone, Copy)]
struct Things(usize);

impl Many<Id, Act> for Things {
    fn count(&self) -> usize {
        ROWS
    }
    fn id(&self, index: usize) -> Id {
        Id::Row(index)
    }
    fn index(&self, id: &Id) -> Option<usize> {
        match id {
            Id::Row(index) => Some(*index),
            _ => None,
        }
    }
    fn control(&self, index: usize) -> Control<Act> {
        let last = ROWS - 1;
        let kind = Kind::Row {
            activate: Some(Act::Choose(index)),
            moves: vec![
                (Key::Up, Act::Row(index.saturating_sub(1))),
                (Key::Down, Act::Row((index + 1).min(last))),
            ],
            acts: vec![(Key::Home, Act::Row(0)), (Key::End, Act::Row(last))],
        };
        let mut row = Control::new(format!("Row {index}"), kind);
        row.branch = Some(self.branch(index));
        row
    }
    fn version(&self) -> u64 {
        self.0 as u64
    }
    fn stop(&self) -> Option<usize> {
        Some(self.0)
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
            siblings: ROWS,
            is_open: None,
            is_chosen: index == self.0,
        }
    }
}

impl Desk {
    pub fn new(theme: Theme, is_open: bool) -> Self {
        Self {
            theme,
            // Lines enough that the field has something to scroll as well.
            draft: "a line\n".repeat(12),
            name: String::new(),
            is_loud: false,
            size: 1,
            row: 1,
            is_open,
            tree: Tree::new("things"),
            asked: Vec::new(),
        }
    }
}

impl App for Desk {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        if self.is_open {
            page.cover(Some("A dialog is open".to_owned()));
        }
        // What is covered lies in a region, which hides a list and a field in it from a tool as well.
        page.open(Id::Main, Control::inert("Desk", Role::Main), Vec::new());
        let (submit, urgent) = (Act::Send, Act::Send);
        page.add(
            Id::Draft,
            Control::new("Draft", Kind::Area { submit, urgent }),
        );
        let (checked, toggle) = (self.is_loud, Act::Loud);
        page.add(
            Id::Loud,
            Control::new("Loud", Kind::Check { checked, toggle }),
        );
        let options = ["Small", "Usual", "Large"].into_iter().enumerate();
        let kind = Kind::Choice {
            keys: Vec::new(),
            chosen: Some(self.size),
            options: options
                .map(|(index, name)| (name.to_owned(), Act::Size(index)))
                .collect(),
        };
        page.add(Id::Size, Control::new("Size", kind));
        page.add(Id::Terms, Control::new("Terms", Kind::Link(Act::Follow)));
        let mut send = Control::button("Send", Act::Send);
        send.refused = Some("There is nobody to send it to".to_owned());
        page.add(Id::Send, send);
        page.add(Id::New, Control::button("New", Act::Open));
        self.tree
            .declare(&mut page, (Id::Tree, "Things"), Things(self.row));
        page.close();
        page.cover(None);
        if self.is_open {
            // The ground takes what lands on it, and does nothing.
            page.add(Id::Ground, Control::inert("", Role::Generic));
            let leave = vec![(Key::Escape.into(), Act::Close)];
            page.open(Id::Dialog, Control::inert("New", Role::Dialog), leave);
            let submit = Act::Close;
            page.add(Id::Name, Control::new("Name", Kind::Field { submit }));
            page.add(Id::Close, Control::button("Close", Act::Close));
            page.close();
            page.layer(Id::Dialog, 0, Some(Id::Name));
        } else {
            page.shortcuts.push(Shortcut {
                character: 'd',
                command: Act::GoToDraft,
            });
        }
        page.write = Some(|id, text| Some(Act::Write(*id, text)));
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::Write(Id::Name, text) => self.name = text,
            Act::Write(_, text) => self.draft = text,
            Act::Send => self.draft.clear(),
            Act::Loud => self.is_loud = !self.is_loud,
            Act::Size(size) => self.size = size,
            Act::Follow => {}
            Act::GoToDraft => self.asked.push(Effect::Focus(Id::Draft)),
            Act::Open => self.is_open = true,
            Act::Close => self.is_open = false,
            Act::Row(row) | Act::Choose(row) => {
                self.row = row;
                self.asked.push(Effect::Focus(Id::Row(row)));
            }
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let (left, width) = (12.0, window.width() - 24.0);
        let gap = theme.space.s;
        let row = |top: f32, height: f32| Rect::new(left, top, left + width, top + height);

        let draft = row(gap, field_height(&theme, 3, true));
        field(ui, &theme, &Id::Draft, draft, (&self.draft, None));
        let (wide, high) = check_size(ui, &theme, &Id::Loud, width);
        let top = draft.bottom + gap;
        let loud = Rect::new(left, top, left + wide, top + high);
        check(ui, &theme, &Id::Loud, loud);
        let height = choice_height(ui, &theme, &Id::Size, width);
        let size = row(loud.bottom + gap, height);
        choice(ui, &theme, &Id::Size, size);
        let mut top = size.bottom + gap;
        for (id, look) in [
            (Id::Terms, Look::Link),
            (Id::Send, Look::Plain),
            (Id::New, Look::Primary),
        ] {
            let shown = button(ui, &theme, look, &id, |_, _| Point::new(left, top));
            top = shown.bottom + gap;
        }
        let things = Things(self.row);
        self.tree.show(ui, &theme, row(top, 160.0), &things);

        if self.is_open {
            ui.place(&Id::Ground, window);
            ui.backend.fill(window, 0.0, theme.bg.scrim);
            let panel = Rect::new(30.0, 60.0, window.right - 30.0, 260.0);
            ui.place(&Id::Dialog, panel);
            ui.backend.fill(panel, 0.0, theme.bg.base);
            let inside = panel.inset(gap, gap);
            let height = field_height(&theme, 1, true);
            let name = Rect::new(inside.left, inside.top, inside.right, inside.top + height);
            field(ui, &theme, &Id::Name, name, (&self.name, None));
            let at = Point::new(inside.left, name.bottom + gap);
            button(ui, &theme, Look::Plain, &Id::Close, |_, _| at);
        }
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        std::mem::take(&mut self.asked)
    }
}
