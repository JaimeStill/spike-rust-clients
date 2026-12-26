//! A list, what is open of it beside it, and one button: a small screen, whole. It leaves out a field to type in, a dialog, a
//! select, and a control that is refused, all of which `tests/it/desk.rs` has.
//!
//! Each frame goes round once. [`App::page`] declares what there is to use, by name; what a person does is a command, which
//! [`App::run`] changes the state by; and [`App::show`] paints, and says of each name where it is.

use native_components::layout::Part;
use native_components::{
    Body, Entries, Entry, EntryList, Kind, Layout, Marked, Theme, button_size_within,
    button_within, said,
};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Backend, Input, Rect};
use native_view::{Page, Pressing, Ui};

/// A name for each thing that there is to use, or to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Notes,
    Note(usize),
    Detail,
    Title,
    Text,
    Mark,
}

/// What a person can ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Open(usize),
    Mark,
}

pub struct Note {
    pub title: String,
    pub text: String,
    pub is_read: bool,
}

/// The state, and with it what each of the two places that scroll keeps between frames.
pub struct Notes {
    pub theme: Theme,
    pub notes: Vec<Note>,
    pub open: usize,
    /// Goes up with each change to what the list says, by which the list knows to look at its rows again. One that is
    /// forgotten leaves the old words standing, and the contract refuses that.
    version: u64,
    list: EntryList<Id>,
    detail: Body<Id>,
}

impl Notes {
    pub fn new(theme: Theme, notes: Vec<Note>) -> Self {
        Self {
            theme,
            notes,
            open: 0,
            version: 0,
            list: EntryList::new("notes"),
            detail: Body::new("detail"),
        }
    }
}

/// The notes as the list's controls. It is made anew for the page and for the list, from the same state, so that the two
/// agree on how many there are, on their names, and on their order.
#[derive(Clone, Copy)]
struct Rows<'a> {
    theme: &'a Theme,
    notes: &'a [Note],
    version: u64,
}

impl Many<Id, Act> for Rows<'_> {
    fn count(&self) -> usize {
        self.notes.len()
    }
    fn id(&self, index: usize) -> Id {
        Id::Note(index)
    }
    fn index(&self, id: &Id) -> Option<usize> {
        match id {
            Id::Note(index) if *index < self.count() => Some(*index),
            _ => None,
        }
    }
    fn control(&self, index: usize) -> Control<Act> {
        Control::button(self.notes[index].title.as_str(), Act::Open(index))
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Entries<Id, Act> for Rows<'_> {
    fn entry(&self, index: usize) -> Result<Entry, String> {
        let note = &self.notes[index];
        let status = if note.is_read { "read" } else { "new" };
        Ok(Entry {
            name: Marked::new(note.title.as_str(), Vec::new()),
            status: (status.to_owned(), self.theme.muted),
            parts: Vec::new(),
        })
    }
}

impl App for Notes {
    type Id = Id;
    type Command = Act;

    /// Lengths follow how wide the window is, so the theme is made anew as that changes. Nothing else does it.
    fn begin(&mut self, input: &Input, _: Pressing, _: &mut dyn Backend) {
        self.theme = self.theme.with_width(input.size.0);
    }

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        page.open(
            Id::Notes,
            Control::inert("Notes", Role::Navigation),
            Vec::new(),
        );
        self.list
            .declare(&mut page, rows(&self.theme, &self.notes, self.version));
        page.close();
        page.open(
            Id::Detail,
            Control::inert("Open note", Role::Main),
            Vec::new(),
        );
        if let Some(note) = self.notes.get(self.open) {
            self.detail.declare(&mut page);
            page.add(
                Id::Title,
                Control::inert(note.title.as_str(), Role::Heading),
            );
            page.add(
                Id::Text,
                Control::inert(note.text.as_str(), Role::Paragraph),
            );
            let name = if note.is_read {
                "Mark as new"
            } else {
                "Mark as read"
            };
            page.add(Id::Mark, Control::button(name, Act::Mark));
        }
        page.close();
        page
    }

    fn run(&mut self, act: Act, _: &mut dyn Backend) {
        match act {
            Act::Open(index) => {
                self.open = index;
                self.detail.restart();
            }
            Act::Mark => {
                if let Some(note) = self.notes.get_mut(self.open) {
                    note.is_read = !note.is_read;
                    self.version += 1;
                }
            }
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let (window, theme) = (ui.window(), &self.theme);
        ui.backend.fill(window, 0.0, theme.bg.base);
        let middle = (window.width() * 0.4).round();
        let left = Rect::new(0.0, 0.0, middle, window.bottom);
        ui.place(&Id::Notes, left);
        let rows = rows(theme, &self.notes, self.version);
        self.list.show(ui, theme, left, &rows);

        let right = Rect::new(middle, 0.0, window.right, window.bottom);
        ui.place(&Id::Detail, right);
        if self.notes.get(self.open).is_some() {
            show_note(ui, theme, &mut self.detail, right);
        }
    }
}

fn rows<'a>(theme: &'a Theme, notes: &'a [Note], version: u64) -> Rows<'a> {
    Rows {
        theme,
        notes,
        version,
    }
}

/// The open note. The body lays it out as wide as it shows, brings into view what the focus goes to, and paints the texts, whose
/// words are the page's: a debug build ends over what the page has and this leaves out.
fn show_note(ui: &mut Ui<'_, Id>, theme: &Theme, detail: &mut Body<Id>, view: Rect) {
    let parts = Part::column()
        .gap(theme.space.s)
        .padding(theme.space.m, theme.space.m)
        .with([
            said(ui, &Id::Title, theme.title(theme.size.l)),
            said(ui, &Id::Text, theme.reading(theme.ink)),
            Part::named(Id::Mark),
        ]);
    let layout = Layout {
        parts,
        size: &|ui, id, room| {
            (*id == Id::Mark).then(|| button_size_within(ui, theme, id, room.width()))
        },
        paint: &|ui, id, place| {
            let at = |_, _| place.corner();
            button_within(ui, theme, Kind::Primary, id, place.width(), at);
        },
    };
    detail.lay(ui, theme, (&Id::Detail, view), layout);
}
