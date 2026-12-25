//! A list, what is open of it beside it, and one button: a small screen, whole. It leaves out a field to type in, a dialog, a
//! select, and a control that is refused, all of which `tests/it/desk.rs` has.
//!
//! Each frame goes round once. [`App::page`] declares what there is to use, by name; what a person does is a command, which
//! [`App::run`] changes the state by; and [`App::show`] paints, and says of each name where it is.

use native_components::layout::{Measure, Part, Room};
use native_components::{
    Entries, Entry, EntryList, Kind, Marked, Theme, button_size_within, button_within, look, ring,
};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Backend, Input, Job, Laid, Rect};
use native_view::{List, Page, Ui, Wanted};
use std::rc::Rc;

/// What the open note scrolls under. The page and the [`List`] that shows it are both given this name, and nothing says so
/// where the two differ: the keys that scroll do nothing then.
const DETAIL: &str = "detail";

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
    /// forgotten leaves the old words standing.
    version: u64,
    list: EntryList<Id>,
    detail: List<(), ()>,
}

impl Notes {
    pub fn new(theme: Theme, notes: Vec<Note>) -> Self {
        Self {
            theme,
            notes,
            open: 0,
            version: 0,
            // `declare` gives this name to the page as well.
            list: EntryList::new("notes"),
            detail: List::new(DETAIL, false),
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

/// How large the layout's parts are that it knows by name alone.
struct Sizes<'a, 'u>(&'a mut Ui<'u, Id>, &'a Theme);

impl Measure<Id> for Sizes<'_, '_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.0.backend.lay(job)
    }
    fn size(&mut self, id: &Id, room: Room) -> Option<(f32, f32)> {
        (*id == Id::Mark).then(|| button_size_within(self.0, self.1, id, room.width()))
    }
}

impl App for Notes {
    type Id = Id;
    type Command = Act;

    /// Lengths follow how wide the window is, so the theme is made anew as that changes. Nothing else does it.
    fn begin(&mut self, input: &Input, _: &mut dyn Backend) {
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
        page.scrolls(DETAIL);
        if let Some(note) = self.notes.get(self.open) {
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
                self.detail.scroll_to(0.0);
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
        if let Some(note) = self.notes.get(self.open) {
            show_note(ui, theme, (&mut self.detail, right), note);
        }
        // The page stops here by itself where the note is longer than its place and no stop reaches its end.
        if ui.is_marked(&Id::Detail) {
            ring(ui, theme, right.inset(theme.focus_reach, theme.focus_reach));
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

/// The open note, which scrolls as one: laid out first, for its height, and painted from where its top then is.
fn show_note(
    ui: &mut Ui<'_, Id>,
    theme: &Theme,
    (list, rect): (&mut List<(), ()>, Rect),
    note: &Note,
) {
    // The scroll bar's strip is taken off, so that nothing is laid out beneath it.
    let (view, _) = List::<(), ()>::divide(rect);
    let title = Job::new(note.title.as_str(), theme.title(theme.size.l));
    let text = Job::new(note.text.as_str(), theme.reading(theme.ink));
    let parts = Part::column()
        .gap(theme.space.s)
        .padding(theme.space.m, theme.space.m)
        .with([
            Part::words(title).key(Id::Title),
            Part::words(text).key(Id::Text),
            Part::named(Id::Mark),
        ]);
    // All that the page has here, in its order: a debug build ends over one that the layout leaves out.
    let page = [Id::Title, Id::Text, Id::Mark];
    let places = parts.lay(&page, &mut Sizes(ui, theme), view.width());

    // The button is brought into view as the focus goes to it. Nothing does this by itself: a list knows its rows, and not
    // what is painted in one that scrolls as one.
    let wanted = (ui.has_gone() && ui.focus() == Some(&Id::Mark))
        .then(|| places.get(&Id::Mark))
        .flatten()
        .map(|place| Wanted::Asked((place.top, place.bottom)));
    let look = look(theme, view.width());
    list.show_one(
        ui,
        rect,
        &look,
        (places.height(), wanted),
        None,
        |ui, top| {
            for (at, words) in places.words() {
                ui.backend.text(at.moved(view.left, top), &words, None);
            }
            // Each is placed whether it shows or not: the page has it, and Tab goes there.
            for (id, place) in places.keyed() {
                let place = place.moved(view.left, top);
                if *id == Id::Mark {
                    let at = |_, _| place.corner();
                    button_within(ui, theme, Kind::Primary, id, place.width(), at);
                } else {
                    ui.place(id, place);
                }
            }
        },
    );
}
