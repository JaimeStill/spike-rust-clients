//! What a person sees of what scrolls and has no lines of its own, so that it stays where it is as something above it changes.

use native_surface::Rect;
use native_view::{Lines, List, Ui};
use std::hash::Hash;

/// How far the top and the bottom of something are from the top of all that scrolls.
pub(crate) type Edges = (f32, f32);

/// Says each piece of what scrolls, by its name and how far its top and bottom are from the top of all that scrolls, in any
/// order: controls, texts, pictures, and what is around them.
pub type Each<'a, I> = dyn Fn(&mut dyn FnMut(&I, (f32, f32))) + 'a;

/// The pieces as they were laid out last.
///
/// The idiom is the web's scroll anchoring. The [`List`] owns what stays in place; this says which piece the person sees, and
/// how far that has moved. It is what they pressed last, until they scroll or the focus goes elsewhere, and else the first that
/// ends beneath the view's top: of those within each other the innermost, as the web has it. Where that is gone it is the next
/// one. What is added to the web's: a press holds, where there it is only a field with the focus.
pub(crate) struct Pieces<I>(Vec<(I, Edges)>);

impl<I> Default for Pieces<I> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<I: Clone + PartialEq + Hash> Pieces<I> {
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Takes in where they are `now`, and has the list go with what the person sees, before that is given what there is: with
    /// what they have just pressed alone, where they read the list's own `rows`, which that holds by itself. Where nothing has
    /// changed it only compares.
    pub fn follow<K: Clone + PartialEq + Hash, T: Lines>(
        &mut self,
        ui: &Ui<'_, I>,
        rect: Rect,
        (list, reads_rows): (&mut List<K, T>, bool),
        now: &Each<'_, I>,
    ) {
        let (mut count, mut is_same) = (0, true);
        now(&mut |id, edges| {
            let was = self.0.get(count);
            is_same &= was.is_some_and(|(own, was)| own == id && *was == edges);
            count += 1;
        });
        if is_same && count == self.0.len() {
            return;
        }
        let mut all = Vec::with_capacity(count);
        now(&mut |id, edges| all.push((id.clone(), edges)));
        let was = std::mem::replace(&mut self.0, all);
        let (view, pressed) = list.seen(ui, rect);
        let is_on = |(top, bottom): Edges, at: f64| (top.into()..bottom.into()).contains(&at);
        let pressed = pressed.and_then(|at| {
            let mut was = was.iter();
            was.find(|(id, edges)| ui.focus() == Some(id) && is_on(*edges, at))
        });
        if let Some(by) = pressed.and_then(|(id, edges)| self.moved(id, *edges, view.start)) {
            list.go_with(by, true);
            return;
        }
        if reads_rows {
            return;
        }
        let ends_beneath = |(_, (_, bottom)): &&(I, Edges)| f64::from(*bottom) > view.start;
        let mut seen: Vec<_> = was.iter().filter(ends_beneath).collect();
        // Of two that end together, the one that starts later is in the other.
        seen.sort_by(|(_, one), (_, other)| {
            (one.1.total_cmp(&other.1)).then(other.0.total_cmp(&one.0))
        });
        let mut seen = seen.into_iter();
        if let Some(by) = seen.find_map(|(id, edges)| self.moved(id, *edges, view.start)) {
            list.go_with(by, false);
        }
    }

    /// How much further down one is now that had these edges, with the view's top at `from`: as far into it as that was, or at
    /// its end where it isn't that high any more. `None` where it is gone.
    fn moved(&self, id: &I, (top, bottom): Edges, from: f64) -> Option<f64> {
        let (_, now) = self.0.iter().find(|(own, _)| own == id)?;
        let into = (from - f64::from(top)).clamp(0.0, f64::from(bottom - top).max(0.0));
        let left = into.min(f64::from(now.1 - now.0));
        Some(f64::from(now.0 - top) + left - into)
    }
}
