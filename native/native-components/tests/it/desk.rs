//! A small program with every kind of control and a dialog that may cover them, for the contract to be kept with on
//! each backend. A backend that hands on a key, a click, the wheel, or a lost window wrongly breaks a rule here, so
//! that a client's own screens needn't look for that again in each of their states.

use native_components::{
    Cap, Cell, Kind as Look, Label, Rows, Table, Theme, Tone, Tree, Words, button, check,
    check_size, choice, choice_height, field, field_height, glyph, glyph_button, glyph_button_size,
    preview, preview_height, select, select_height, select_width, stepper, stepper_height,
};
use native_frame::{App, Effect};
use native_interface::aria::Role;
use native_interface::{Branch, Control, Key, Kind, Many, OwnKey, SelectOption, Shortcut};
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

/// The name of its check.
const LOUD: &str = "Loud";

/// The key beside the glyph of the settings.
const GEAR: &str = "S";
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
    Gear,
    Pace,
    Place,
    Inside,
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
    Pace(usize),
    Place(usize),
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
    pace: usize,
    place: Option<usize>,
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
            pace: 0,
            place: Some(1),
            row: 1,
            is_open,
            tree: Tree::new("things"),
            asked: Vec::new(),
        }
    }
}

/// The places to choose from: more than show at once, one with a long name, and some that stand somehow.
fn places(chosen: Option<usize>) -> Control<Act> {
    let options = (0..12).map(|index| {
        let name = match index {
            1 => "The second of them, whose name is too long for one line of a phone".to_owned(),
            _ => format!("Place {index}"),
        };
        SelectOption {
            state: (index % 3 != 0).then(|| "being read".to_owned()),
            about: (index % 3 == 1)
                .then(|| "on the coast, by the harbor and the old lighthouse".to_owned()),
            ..SelectOption::new(name, Act::Place(index))
        }
    });
    let options = options.collect();
    Control::new("Place", Kind::Select { chosen, options })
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
            Control::new(LOUD, Kind::Check { checked, toggle }),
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
        page.add(Id::Gear, Control::button("Settings", Act::Loud));
        let options = ["slow", "steady", "quick"].into_iter().enumerate();
        // Up is this one's own, and a letter stands for an arrow.
        let kind = Kind::Choice {
            keys: vec![
                (Key::Up, OwnKey::Sends(Act::GoToDraft)),
                (Key::Char('x'), OwnKey::Is(Key::Right)),
            ],
            chosen: Some(self.pace),
            options: options
                .map(|(index, name)| (name.to_owned(), Act::Pace(index)))
                .collect(),
        };
        page.add(Id::Pace, Control::new("Pace", kind));
        page.add(Id::Place, places(self.place));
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
            page.add(Id::Inside, places(None));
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
            Act::Pace(pace) => self.pace = pace,
            Act::Place(place) => self.place = Some(place),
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
        ui.place(&Id::Main, window);
        let (left, width) = (12.0, window.width() - 24.0);
        let gap = theme.space.s;
        let row = |top: f32, height: f32| Rect::new(left, top, left + width, top + height);

        let draft = row(gap, field_height(&theme, 3, true));
        field(ui, &theme, &Id::Draft, draft, (&self.draft, None));
        let (wide, high) = check_size(ui, &theme, LOUD, width);
        let top = draft.bottom + gap;
        let loud = Rect::new(left, top, left + wide, top + high);
        check(ui, &theme, &Id::Loud, (loud, LOUD));
        let height = choice_height(ui, &theme, &Id::Size, width);
        let size = row(loud.bottom + gap, height);
        choice(ui, &theme, &Id::Size, size);
        let mut top = size.bottom + gap;
        let mut beside = Point::new(left, top);
        for (id, look) in [
            (Id::Terms, Look::Link),
            (Id::Send, Look::Plain),
            (Id::New, Look::Primary),
        ] {
            let shown = button(ui, &theme, look, &id, |_, _| Point::new(left, top));
            top = shown.bottom + gap;
            beside.x = beside.x.max(shown.right + gap);
        }
        let (wide, high) = glyph_button_size(ui, &theme, Some(GEAR));
        let gear = Rect::sized(beside, wide, high);
        let face = (glyph::octicons::GEAR, Some(GEAR));
        glyph_button(ui, &theme, &Id::Gear, face, gear);
        let wide = left + width - beside.x;
        let high = stepper_height(ui, &theme, &Id::Pace, wide);
        let pace = Rect::sized(Point::new(beside.x, gear.bottom + gap), wide, high);
        stepper(ui, &theme, &Id::Pace, pace);
        top = top.max(pace.bottom + gap);
        let wide = select_width(ui, &theme, &Id::Place, (width, Label::Beside));
        let high = select_height(ui, &theme, &Id::Place, (wide, Label::Beside));
        let place = Rect::sized(Point::new(left, top), wide, high);
        select(ui, &theme, &Id::Place, (place, Label::Beside, ""));
        top = place.bottom + gap;
        let things = Things(self.row);
        let rows = row(top, 160.0);
        ui.place(&Id::Tree, rows);
        self.tree.show(ui, &theme, rows, &things);

        if self.is_open {
            ui.place(&Id::Ground, window);
            ui.backend.fill(window, 0.0, theme.bg.scrim);
            let panel = Rect::new(30.0, 60.0, window.right - 30.0, 440.0);
            ui.place(&Id::Dialog, panel);
            ui.backend.fill(panel, 0.0, theme.bg.base);
            let inside = panel.inset(gap, gap);
            let height = field_height(&theme, 1, true);
            let name = Rect::new(inside.left, inside.top, inside.right, inside.top + height);
            field(ui, &theme, &Id::Name, name, (&self.name, None));
            let at = Point::new(inside.left, name.bottom + gap);
            let close = button(ui, &theme, Look::Plain, &Id::Close, |_, _| at);
            let high = select_height(ui, &theme, &Id::Inside, (inside.width(), Label::Above));
            let place = Rect::sized(
                Point::new(inside.left, close.bottom + gap),
                inside.width(),
                high,
            );
            select(
                ui,
                &theme,
                &Id::Inside,
                (place, Label::Above, "Nowhere yet"),
            );
        }
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        std::mem::take(&mut self.asked)
    }
}

/// What can't be used and is shown on a desk's wall: a table of keys, and the picture of a theme, beside each other
/// where there is room, under a glyph to close it, which stays while they are moved up.
pub struct Wall {
    theme: Theme,
    /// How far they are moved up.
    up: f32,
    /// Where they would end in the last frame, not moved.
    pub bottom: f32,
}

impl Wall {
    pub fn new(theme: Theme, up: f32) -> Self {
        Self {
            theme,
            up,
            bottom: 0.0,
        }
    }
}

impl App for Wall {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        page.add(Id::Close, Control::button("Close", Act::Close));
        page
    }

    fn run(&mut self, _act: Act, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let inside = window.inset(12.0, 12.0);
        let gap = theme.space.s;
        let (wide, high) = glyph_button_size(ui, &theme, Some("Esc"));
        let close = Rect::sized(inside.corner(), wide, high);
        let face = (glyph::octicons::X, Some("Esc"));
        glyph_button(ui, &theme, &Id::Close, face, close);
        let row = |key, does: &str| vec![key, Cell::Words(does.to_owned())];
        let key = |name: &str, off: Option<&str>| {
            let (name, off) = (name.to_owned(), off.map(str::to_owned));
            Cell::Keys(vec![Cap { name, off }])
        };
        let table = Table {
            head: vec!["Keys".to_owned(), "Action".to_owned()],
            rows: vec![
                row(key("S", None), "Open the settings"),
                row(key("?", Some("off")), "Help"),
            ],
            is_striped: true,
        };
        let laid = table.lay(ui, &theme, 0.0, inside.width());
        let top = close.bottom + gap;
        let at = Point::new(inside.left, top - self.up);
        let view = Rect { top, ..window };
        ui.within(view, |ui| table.show(ui, &theme, &laid, at));
        let (wide, high) = laid.size();
        let rest = inside.width() - wide - gap;
        let (at, wide) = if rest > theme.em(20.0) {
            (Point::new(at.x + wide + gap, at.y), rest)
        } else {
            (Point::new(at.x, at.y + high + gap), inside.width())
        };
        let high = preview_height(ui, &theme, wide);
        let card = Rect::sized(at, wide, high);
        ui.within(view, |ui| preview(ui, &theme, card));
        self.bottom = card.bottom + self.up;
    }
}
