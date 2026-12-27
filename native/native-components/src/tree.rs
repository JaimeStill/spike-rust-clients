//! A tree of named things, such as contexts.

use crate::{Theme, look};
use native_interface::aria::Role;
use native_interface::{Branch, Control, Key, Many};
use native_surface::{Backend, Job, Laid, Point, Rect, Style};
use native_view::{List, Page, Painter, Ui, width_inside};
use std::borrow::Cow;
use std::hash::Hash;
use std::rc::Rc;

/// The space for the marker that opens a level, in em: layout, not a token.
const MARKER: f32 = 1.2;

/// What a row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Something in the tree.
    Thing,
    /// The way to what isn't read yet.
    More,
    /// A word about what isn't there, such as that it's being read.
    Note,
    /// What went wrong.
    Trouble,
}

/// What a row says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words<'a> {
    /// Its name.
    pub name: Cow<'a, str>,
    /// What is said beside it, more quietly.
    pub note: &'a str,
    /// What it is.
    pub tone: Tone,
}

/// The rows of a tree.
pub trait Rows<I, C>: Many<I, C> {
    /// What a row says.
    fn words(&self, index: usize) -> Words<'_>;
    /// Where it stands.
    fn branch(&self, index: usize) -> Branch;
}

/// Shows the rows of a tree that are in view, however many there are.
pub struct Tree<I> {
    list: List<I, Option<Rc<Laid>>>,
}

impl<I: Clone + PartialEq + Hash> Tree<I> {
    /// One at its top. `name` tells it from other lists in the same window.
    pub fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
        }
    }

    /// Declares its controls: the tree, and its rows.
    pub fn declare<'a, C: Clone>(
        &self,
        page: &mut Page<'a, I, C>,
        (id, label): (I, &str),
        rows: impl Rows<I, C> + 'a,
    ) {
        page.open(id, Control::inert(label, Role::Tree), Vec::new());
        page.add_many(self.list.name(), rows);
        page.close();
    }

    /// Brings this row into view, once it is there.
    pub fn bring(&mut self, row: I) {
        self.list.bring(row);
    }

    /// Shows it.
    pub fn show<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        rect: Rect,
        rows: &impl Rows<I, C>,
    ) {
        let look = look(theme, width_inside(rect.width()));
        let drawer = Drawer {
            rows,
            theme,
            width: look.width,
            command: std::marker::PhantomData,
        };
        self.list.show(ui, rect, &look, rows, &drawer);
    }
}

struct Drawer<'a, R, C> {
    rows: &'a R,
    theme: &'a Theme,
    width: f32,
    command: std::marker::PhantomData<C>,
}

impl<R, C> Drawer<'_, R, C> {
    /// Where the row's box begins: each level's group is set in, as the web's `[role="group"]` is.
    fn inset(&self, branch: &Branch) -> f32 {
        let levels = branch.level.saturating_sub(1) as f32;
        // Deep rows keep room for their names.
        (self.theme.space.s * levels).min(self.width / 2.0)
    }

    /// Where the row's marker begins, inside its box.
    fn indent(&self, branch: &Branch) -> f32 {
        self.inset(branch) + self.theme.space.xs2
    }
}

impl<I: Clone + PartialEq + Hash, C, R: Rows<I, C>> Painter<I> for Drawer<'_, R, C> {
    type Laid = Laid;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Laid>, f32) {
        let (theme, branch) = (self.theme, self.rows.branch(index));
        let Words { name, note, tone } = self.rows.words(index);
        let style = theme.reading(match tone {
            Tone::Thing => theme.ink,
            Tone::More => theme.primary.ink,
            Tone::Note => theme.muted,
            Tone::Trouble => theme.danger.ink,
        });
        let quiet = Style {
            line: style.line,
            family: style.family.clone(),
            ..theme.notes()
        };
        let note = if note.is_empty() {
            String::new()
        } else {
            format!("  {note}")
        };
        let left = self.indent(&branch) + theme.em(MARKER);
        let width = (self.width - left - theme.space.xs2).max(1.0);
        let strong = Style {
            weight: theme.strong,
            ..style.clone()
        };
        let mut lay = |name: &str, note: &str, style| {
            let mut job = Job::new(name, style);
            if !note.is_empty() {
                job.push(note, quiet.clone());
            }
            job.width = width;
            backend.lay(job)
        };
        let strong = lay(&name, &note, strong);
        // A chosen row's name is bold, so wider, and may take a line more. Each row breaks where it would if it were chosen:
        // so choosing one moves none of those under it, where the next click is to go, and leaves no line of it empty before.
        let laid = if branch.is_chosen {
            strong
        } else if strong.count == 1 {
            lay(&name, &note, style)
        } else {
            let lines = strong.lines().iter().skip(1);
            let breaks: Vec<usize> = lines
                .filter_map(|line| Some(line.stops.first()?.0))
                .collect();
            let after = broken(&note, name.len(), &breaks);
            lay(&broken(&name, 0, &breaks), &after, style)
        };
        let height = (laid.height + 2.0 * theme.space.xs3).ceil();
        (laid, height)
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, rect: Rect, laid: &Laid) {
        let theme = self.theme;
        let branch = self.rows.branch(index);
        let id = self.rows.id(index);
        // The row's box, from its group's inset to the pane's edge and square, as the web's `.row` is.
        let back = Rect {
            left: rect.left + self.inset(&branch),
            ..rect
        };
        // The chosen row on the accent's tint, as the web client marks `aria-selected`.
        if branch.is_chosen {
            ui.backend.fill(back, 0.0, theme.accent.tint);
        } else if ui.pointer_on(&id).is_some() {
            ui.backend.fill(back, 0.0, theme.bg.raised);
        }
        let left = rect.left + self.indent(&branch);
        let top = rect.top + theme.space.xs3;
        if let Some(is_open) = branch.is_open {
            let (mark, key) = if is_open {
                ("\u{2304}", Key::Left)
            } else {
                ("\u{203a}", Key::Right)
            };
            let width = theme.em(MARKER);
            let words = ui.words(mark, theme.words(theme.muted));
            let at = Point::new(left + (width - words.width) / 2.0 - 2.0, top);
            ui.backend.text(at, &words, None);
            // Wider than it looks, for a finger.
            let near = Rect::new(rect.left, rect.top, left + width, rect.bottom);
            ui.place_key(&id, near, key);
        }
        let at = Point::new(left + theme.em(MARKER), top);
        ui.backend.text(at, laid, None);
        if ui.is_marked(&id) {
            // Around the row's place, which a click and a tool reach, from the pane's inset.
            let ring = rect.inset(theme.space.xs3, theme.width.thin);
            ui.backend
                .edge(ring, 0.0, theme.width.thick, theme.primary.ink);
        }
    }
}

/// A part of a text, which begins at `from` in it, with its lines broken before these offsets of the text, but where it
/// breaks itself.
fn broken(part: &str, from: usize, breaks: &[usize]) -> String {
    let mut broken = String::with_capacity(part.len() + breaks.len());
    for (at, letter) in part.char_indices() {
        if breaks.contains(&(from + at)) && !broken.ends_with('\n') {
            broken.push('\n');
        }
        broken.push(letter);
    }
    broken
}
