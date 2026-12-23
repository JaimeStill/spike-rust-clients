//! One entry of a list of things: its name and how it stands, over a quiet line of what else there is to say of it, as a
//! button that opens it.

use crate::tokens::Hue;
use crate::{Marked, Theme, ring};
use native_toolkit::{
    Backend, Color, Job, Laid, List, Look, Many, Page, Painter, Point, Rect, Style, Ui,
};
use std::hash::Hash;
use std::marker::PhantomData;
use std::rc::Rc;

/// How much room a name has at the least beside how it stands, of the text's size, before that goes on a line of its own.
const NAME: f32 = 9.6;

/// What an entry says.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its name, broken onto lines to fit.
    pub name: Marked,
    /// How it stands, at the end of the name's line, and in which color.
    pub status: (String, Color),
    /// What else there is to say, side by side in rows.
    pub parts: Vec<Marked>,
}

/// A list of entries.
pub trait Entries<I, C>: Many<I, C> {
    /// What stands in a place of it: an entry, or why there is none, as a line of text.
    fn entry(&self, index: usize) -> Result<Entry, String>;
    /// Whether each has more room within it and around it, as those have that are read and not only looked over.
    fn is_roomy(&self) -> bool {
        false
    }
}

/// Shows the entries of a list that are in view, however many there are, each as a button that opens it.
pub struct EntryList<I> {
    name: &'static str,
    list: List<I, Option<Rc<Lines>>>,
}

impl<I: Clone + PartialEq + Hash> EntryList<I> {
    /// One at its top. `name` tells it from other lists in the same window.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            list: List::new(name, false),
        }
    }

    /// Declares its controls, in the region that is open, which it scrolls.
    pub fn declare<'a, C: Clone>(
        &self,
        page: &mut Page<'a, I, C>,
        entries: impl Entries<I, C> + 'a,
    ) {
        page.scrolls(self.name);
        page.add_many(self.name, entries);
    }

    /// How high it is in a place this wide, up to `most`.
    pub fn fit<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (width, most): (f32, f32),
        entries: &impl Entries<I, C>,
    ) -> f32 {
        let (drawer, look) = Drawer::new(theme, width, entries);
        self.list.fit(ui, most, &look, entries, &drawer)
    }

    /// Shows it.
    pub fn show<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        rect: Rect,
        entries: &impl Entries<I, C>,
    ) {
        let (drawer, look) = Drawer::new(theme, rect.width(), entries);
        self.list.show(ui, rect, &look, entries, &drawer);
    }
}

struct Drawer<'a, E, C> {
    entries: &'a E,
    theme: &'a Theme,
    /// How wide an entry is.
    width: f32,
    scale: f32,
    /// The space over and under what an entry says, and that between two entries.
    room: f32,
    command: PhantomData<C>,
}

impl<'a, E, C> Drawer<'a, E, C> {
    /// What draws a list in a place this wide, and how the list looks there.
    fn new<I>(theme: &'a Theme, width: f32, entries: &'a E) -> (Self, Look)
    where
        E: Entries<I, C>,
    {
        let (view, _) = List::<u8, ()>::divide(Rect::new(0.0, 0.0, width, 0.0));
        let look = theme.look(view.width());
        let drawer = Self {
            entries,
            theme,
            width: (view.width() - 2.0 * theme.focus_reach).max(1.0),
            scale: look.scale,
            room: match entries.is_roomy() {
                true => theme.space.xs2,
                false => theme.space.xs3,
            },
            command: PhantomData,
        };
        (drawer, look)
    }
}

impl<I: Clone + PartialEq + Hash, C, E: Entries<I, C>> Painter<I> for Drawer<'_, E, C> {
    type Laid = Lines;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Lines>, f32) {
        let lines = match self.entries.entry(index) {
            Ok(entry) => lay(backend, self.theme, &entry, (self.width, self.room)),
            Err(why) => {
                let mut job = Job::new(why, self.theme.small(self.theme.danger.ink));
                job.width = self.width;
                let words = backend.lay(job);
                Lines {
                    height: words.height.ceil(),
                    words: vec![(Point::default(), words)],
                    marks: Vec::new(),
                    is_entry: false,
                }
            }
        };
        let height = lines.height;
        (Rc::new(lines), height)
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, place: Rect, lines: &Lines) {
        let (theme, id) = (self.theme, self.entries.id(index));
        if lines.is_entry {
            let (fill, edge) = if ui.pointer_on(&id).is_some() {
                (theme.bg.hover, theme.primary.stroke)
            } else {
                (theme.bg.control, theme.outline)
            };
            ui.backend.fill(place, theme.radius.s, fill);
            ui.backend
                .edge(place, theme.radius.s, theme.width.thin, edge);
        }
        let behind = self.theme.hue(Hue::Yellow).tint;
        for mark in &lines.marks {
            ui.backend
                .fill(mark.moved(place.left, place.top), 0.0, behind);
        }
        for (at, words) in &lines.words {
            ui.backend
                .text(at.moved(place.left, place.top), words, None);
        }
        if ui.is_marked(&id) {
            ring(ui, theme, place);
        }
    }

    /// A gap between two, and room for the ring around the first and the last.
    fn around(&self, index: usize) -> (f32, f32) {
        let (gap, reach) = (self.room, self.theme.focus_reach);
        let is_last = index + 1 == self.entries.count();
        let above = if index == 0 { reach + gap } else { 0.0 };
        let below = if is_last { gap + reach } else { gap };
        (above / self.scale, below / self.scale)
    }

    fn inset(&self) -> f32 {
        self.theme.focus_reach
    }
}

/// Where its words go, from its corner, and how high it is.
struct Lines {
    words: Vec<(Point, Rc<Laid>)>,
    /// The boxes behind what is marked.
    marks: Vec<Rect>,
    height: f32,
    /// Whether it is an entry, and not a line of text in the place of one.
    is_entry: bool,
}

fn words(backend: &mut dyn Backend, text: &str, style: Style) -> Rc<Laid> {
    backend.lay(Job::new(text, style))
}

fn lay(
    backend: &mut dyn Backend,
    theme: &Theme,
    entry: &Entry,
    (width, room): (f32, f32),
) -> Lines {
    let (gap, between) = (theme.space.xs3, theme.space.xs);
    let edge = theme.width.thin;
    let (left, top) = (theme.space.s + edge, room + edge);
    let inner = (width - 2.0 * left).max(1.0);
    let sized = |size: f32, color| Style {
        size,
        line: (size * theme.leading.ui).round(),
        ..theme.words(color)
    };
    let strong = sized(theme.size.m, theme.ink).weighing(theme.strong);
    let status = words(
        backend,
        &entry.status.0,
        sized(theme.size.xs, entry.status.1),
    );
    let whole = words(backend, entry.name.text(), strong.clone())
        .width
        .ceil();
    let beside = inner - status.width.ceil() - between;
    let is_beside = beside >= whole.min(NAME * theme.size.m);
    let mut name = Job::new(entry.name.text(), strong);
    // A little over, so that a name laid out at its own width isn't broken by rounding.
    name.width = if is_beside { beside } else { inner } + 0.5;
    let name = backend.lay(name);
    let mut end = top + name.height;
    // On the name's first line: the letters of both stand on it.
    let first = (theme.size.m * theme.leading.ui).round();
    let down = if is_beside {
        ((first - status.height) / 2.0).round()
    } else {
        name.height + gap
    };
    let at = Point::new((width - left - status.width).max(left), top + down);
    if !is_beside {
        end = at.y + status.height;
    }
    let mut marks = Vec::new();
    let mut mark = |marked: &Marked, laid: &Laid, at: Point| {
        let boxes = marked.boxes(laid).into_iter();
        marks.extend(boxes.map(|it| it.moved(at.x, at.y)));
    };
    mark(&entry.name, &name, Point::new(left, top));
    let mut said = vec![(Point::new(left, top), name), (at, status)];
    let quiet = sized(theme.size.s, theme.muted);
    let parts: Vec<_> = entry
        .parts
        .iter()
        .map(|part| {
            let mut job = Job::new(part.text(), quiet.clone());
            job.width = inner + 0.5;
            (part, backend.lay(job))
        })
        .collect();
    // Side by side as far as they fit, each from its row's top: one that takes several lines starts beside the others.
    let mut at = Point::new(left, end + gap);
    for (own, part) in parts {
        let wide = part.width.ceil();
        if at.x > left && at.x + wide > left + inner {
            at = Point::new(left, end + gap);
        }
        end = end.max(at.y + part.height);
        mark(own, &part, at);
        said.push((at, part));
        at.x += wide + between;
    }
    Lines {
        words: said,
        marks,
        height: (end + top).ceil(),
        is_entry: true,
    }
}
