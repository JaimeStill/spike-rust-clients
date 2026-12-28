//! A tree of named things, such as contexts.

use crate::{Row, RowLaid, Theme, look};
use native_interface::aria::Role;
use native_interface::{Branch, Control, Key, Many};
use native_surface::{Backend, Point, Rect};
use native_view::{List, Page, Painter, Ui, width_inside};
use std::hash::Hash;
use std::rc::Rc;

/// The space for the marker that opens a level, in em: layout, not a token.
const MARKER: f32 = 1.2;
/// The rows of a tree.
pub trait Rows<I, C>: Many<I, C> {
    /// What a row says. All of it stands on the name's line, or goes on under that.
    fn row(&self, index: usize) -> Row;
    /// Where it stands.
    fn branch(&self, index: usize) -> Branch;
}

/// Shows the rows of a tree that are in view, however many there are.
pub struct Tree<I> {
    list: List<I, Option<Rc<RowLaid>>>,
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
            whole: rect.width(),
            command: std::marker::PhantomData,
        };
        self.list.show(ui, rect, &look, rows, &drawer);
    }
}

struct Drawer<'a, R, C> {
    rows: &'a R,
    theme: &'a Theme,
    /// How wide a row is, beside the scroll bar, and with it.
    width: f32,
    whole: f32,
    command: std::marker::PhantomData<C>,
}

impl<R, C> Drawer<'_, R, C> {
    /// Where the row's marker begins: each level is set in.
    fn indent(&self, branch: &Branch) -> f32 {
        let levels = branch.level.saturating_sub(1) as f32;
        // Deep rows keep room for their names.
        let inset = (self.theme.space.s * levels).min(self.width / 2.0);
        inset + self.theme.space.xs2
    }
}

impl<I: Clone + PartialEq + Hash, C, R: Rows<I, C>> Painter<I> for Drawer<'_, R, C> {
    type Laid = RowLaid;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<RowLaid>, f32) {
        let theme = self.theme;
        let left = self.indent(&self.rows.branch(index)) + theme.em(MARKER);
        let row = self.rows.row(index);
        let laid = row.lay(backend, theme, self.width, (left, theme.space.xs2));
        let height = laid.height;
        (Rc::new(laid), height)
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, rect: Rect, laid: &RowLaid) {
        let theme = self.theme;
        let branch = self.rows.branch(index);
        let id = self.rows.id(index);
        // From one edge of the pane to the other, whatever its level is.
        let right = rect.left + self.whole;
        laid.show(ui, theme, (&id, rect, right), branch.is_chosen);
        if let Some(is_open) = branch.is_open {
            let (mark, key) = if is_open {
                ("\u{2304}", Key::Left)
            } else {
                ("\u{203a}", Key::Right)
            };
            let left = rect.left + self.indent(&branch);
            let width = theme.em(MARKER);
            let words = ui.words(mark, theme.words(theme.muted));
            let at = Point::new(
                left + (width - words.width) / 2.0 - 2.0,
                rect.top + theme.space.xs3,
            );
            ui.backend.text(at, &words, None);
            // Wider than it looks, for a finger.
            let near = Rect::new(rect.left, rect.top, left + width, rect.bottom);
            ui.place_key(&id, near, key);
        }
    }

    fn is_whole(&self) -> bool {
        true
    }
}
