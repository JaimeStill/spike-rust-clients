//! A tree of named things, such as contexts.

use crate::Theme;
use native_toolkit::accesskit::Role as Access;
use native_toolkit::router::Key;
use native_toolkit::{
    Backend, Branch, Control, Job, Laid, List, Many, Page, Painter, Point, Rect, Style, Ui,
};
use std::borrow::Cow;
use std::hash::Hash;
use std::rc::Rc;

/// Around a row's text, beside and above it.
const PADDING: (f32, f32) = (8.0, 5.0);
/// What a level sets its rows in by, and the space for the marker that opens one.
const LEVEL: f32 = 16.0;
const MARKER: f32 = 18.0;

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
    name: &'static str,
    list: List<I, Option<Rc<Laid>>>,
}

impl<I: Clone + PartialEq + Hash> Tree<I> {
    /// One at its top. `name` tells it from other lists in the same window.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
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
        page.open(id, Control::inert(label, Access::Tree), Vec::new());
        page.add_many(self.name, rows);
        page.close();
    }

    /// Shows it.
    pub fn show<C>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        rect: Rect,
        rows: &impl Rows<I, C>,
    ) {
        let (view, _) = List::<I, Option<Rc<Laid>>>::divide(rect);
        let look = theme.look(view.width());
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
    fn indent(&self, branch: &Branch) -> f32 {
        let levels = branch.level.saturating_sub(1) as f32;
        // Deep rows keep room for their names.
        let levels = (self.theme.scaled(LEVEL) * levels).min(self.width / 2.0);
        self.theme.scaled(PADDING.0) + levels
    }
}

impl<I: Clone + PartialEq + Hash, C, R: Rows<I, C>> Painter<I> for Drawer<'_, R, C> {
    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Laid>, f32) {
        let (theme, branch) = (self.theme, self.rows.branch(index));
        let Words { name, note, tone } = self.rows.words(index);
        let mut style = theme.words(match tone {
            Tone::Thing => theme.colors.text,
            Tone::More => theme.colors.link,
            Tone::Note => theme.colors.muted,
            Tone::Trouble => theme.colors.danger,
        });
        style.strong = branch.is_chosen;
        let mut job = Job::new(&*name, style);
        if !note.is_empty() {
            let quiet = theme.notes();
            let line = style.line;
            job.push(&format!("  {note}"), Style { line, ..quiet });
        }
        let left = self.indent(&branch) + theme.scaled(MARKER);
        job.width = (self.width - left - theme.scaled(PADDING.0)).max(1.0);
        let laid = backend.lay(job);
        let height = (laid.height + 2.0 * theme.scaled(PADDING.1)).ceil();
        (laid, height)
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, rect: Rect, laid: &Laid) {
        let (theme, colors) = (self.theme, self.theme.colors);
        let branch = self.rows.branch(index);
        let id = self.rows.id(index);
        let back = rect.inset(4.0, 1.0);
        if branch.is_chosen {
            ui.backend.fill(back, 5.0, colors.hover);
        } else if ui.pointer_in(rect).is_some() {
            ui.backend.fill(back, 5.0, colors.raised);
        }
        let left = rect.left + self.indent(&branch);
        let top = rect.top + theme.scaled(PADDING.1);
        if let Some(is_open) = branch.is_open {
            let (mark, key) = if is_open {
                ("\u{2304}", Key::Left)
            } else {
                ("\u{203a}", Key::Right)
            };
            let width = theme.scaled(MARKER);
            let words = ui.words(mark, theme.words(colors.muted));
            let at = Point::new(left + (width - words.width) / 2.0 - 2.0, top);
            ui.backend.text(at, &words, None);
            // Wider than it looks, for a finger.
            let near = Rect::new(rect.left, rect.top, left + width, rect.bottom);
            ui.place_key(&id, near, key);
        }
        let at = Point::new(left + theme.scaled(MARKER), top);
        ui.backend.text(at, laid, None);
        if ui.is_marked(&id) {
            ui.backend.edge(back, 5.0, 2.0, colors.text);
        }
    }
}
