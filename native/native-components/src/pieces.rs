//! What a person sees of what scrolls and has no lines of its own, so that it stays where it is as something above it changes.

use native_interface::Control;
use native_view::{Seen, Ui, Went};
use std::fmt::Debug;
use std::hash::Hash;

/// How far the top and the bottom of something are from the top of all that scrolls.
pub(crate) type Edges = (f32, f32);

/// Says each piece of what scrolls, by its name and how far its top and bottom are from the top of all that scrolls, in any
/// order: controls, texts, pictures, and what is around them.
pub type Each<'a, I> = dyn Fn(&mut dyn FnMut(&I, (f32, f32))) + 'a;

/// The pieces as they were laid out last.
///
/// The idiom is the web's scroll anchoring. The [list](native_view::List) owns what stays in place; this says which piece the
/// person sees, and how far that has moved. It is what they pressed last, until they scroll or the focus goes elsewhere, and
/// else the first that ends beneath the view's top: of those within each other the innermost, as the web has it. Where that is
/// gone it is the next one. What is added to the web's: a press holds, where there it is only a field with the focus.
pub(crate) struct Pieces<I>(Vec<(I, Edges)>);

impl<I> Default for Pieces<I> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<I: Clone + PartialEq + Hash> Pieces<I> {
    /// Takes in where they are `now`, and says what became of what the person saw: of what they have just pressed alone, where
    /// they read the list's own rows, which that holds by itself. Where nothing has changed it only compares.
    pub fn follow(
        &mut self,
        ui: &Ui<'_, I>,
        (seen, reads_rows): (&Seen, bool),
        now: &Each<'_, I>,
    ) -> Option<Went> {
        let (mut count, mut is_same) = (0, true);
        now(&mut |id, edges| {
            let was = self.0.get(count);
            is_same &= was.is_some_and(|(own, was)| own == id && *was == edges);
            count += 1;
        });
        if is_same && count == self.0.len() {
            return None;
        }
        let mut all = Vec::with_capacity(count);
        now(&mut |id, edges| all.push((id.clone(), edges)));
        let was = std::mem::replace(&mut self.0, all);
        let from = seen.view.start;
        let is_on = |(top, bottom): Edges, at: f64| (top.into()..bottom.into()).contains(&at);
        let pressed = seen.pressed.and_then(|at| {
            let mut was = was.iter();
            was.find(|(id, edges)| ui.focus() == Some(id) && is_on(*edges, at))
        });
        let is_pressed = true;
        if let Some(by) = pressed.and_then(|(id, edges)| self.moved(id, *edges, from)) {
            return Some(Went { by, is_pressed });
        }
        if reads_rows {
            return None;
        }
        let ends_beneath = |(_, (_, bottom)): &&(I, Edges)| f64::from(*bottom) > from;
        let mut shown: Vec<_> = was.iter().filter(ends_beneath).collect();
        // Of two that end together, the one that starts later is in the other.
        shown.sort_by(|(_, one), (_, other)| {
            (one.1.total_cmp(&other.1)).then(other.0.total_cmp(&one.0))
        });
        let mut shown = shown.into_iter();
        let by = shown.find_map(|(id, edges)| self.moved(id, *edges, from))?;
        let is_pressed = false;
        Some(Went { by, is_pressed })
    }

    /// Ends a debug build over the first of these of the page that is no piece, nor in a region that is one: it isn't held, and
    /// nothing else would say so. What is only told is drawn nowhere.
    pub fn hold_to<'a>(
        &self,
        name: &str,
        ui: &Ui<'_, I>,
        page: impl Iterator<Item = (&'a I, &'a Control<()>)>,
    ) where
        I: Debug + 'a,
    {
        if cfg!(debug_assertions) {
            let is_said = |id: &I| self.0.iter().any(|(own, _)| own == id);
            let is_in = |id: &I| {
                let mut inside = self.0.iter().flat_map(|(own, _)| ui.inside(own));
                inside.any(|(own, _)| own == id)
            };
            for (id, _) in page.filter(|(_, control)| !control.is_only_told) {
                assert!(
                    is_said(id) || is_in(id),
                    "{name} isn't told where {id:?} is"
                );
            }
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
