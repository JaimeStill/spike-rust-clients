//! What a component shows itself with, and how what lies over everything looks. What anything a person does means is not
//! decided here: it is [asked](native_interaction::Lent).
//!
//! - A component is a function of a [`Ui`], a place, and its state. It paints, and places the page's controls. It changes only
//!   what a person sees of it, such as how far it is scrolled.
//! - A [`List`] shows rows of any height, however many there are, and lays out those in view. [`show_rows`] has every step of
//!   that, for whatever shows itself in [`Rows`]; [`List::show`] is that for controls, and [`List::show_one`] for what scrolls as
//!   one. What comes to one is [brought into view](List::bring) by it, once the person doesn't scroll.
//! - A [`Budget`] is what a frame has for work that can wait. Everything in it spends from what is [`Left`] of that.
//! - A [`Backend`] lays text out, paints it, and reaches the system. It is the only thing beneath, and no type of a backend comes
//!   through.

mod access;
mod budget;
mod hint;
mod list;
mod popup;
mod ui;
#[cfg(feature = "contract")]
mod watched;

pub use access::Groups;
pub use budget::{Budget, Left};
pub use hint::Hint;
pub use list::{
    FindPart, LayRow, Laying, Lines, List, Listener, Look, Painter, Row, Rows, Spot, Target,
    Wanted, show_rows,
};
/// What a component declares its controls in: the names that [`native_interaction`] gives them, let through here, so that nothing
/// above this crate reaches the rest of that.
pub use native_interaction::{Page, Take, Used};
pub use popup::Popup;
pub use ui::Ui;
#[cfg(feature = "contract")]
pub use watched::Shown;

use native_interaction::{Lent, Scene};
use native_surface::Backend;
use popup::OpenList;
use std::hash::Hash;

/// What shows the frames of a window.
///
/// It owns what each frame may spend on what can wait, and how the open list of a select was laid out. That one is open at
/// all it asks in each frame.
#[derive(Default)]
pub struct View {
    budget: Budget,
    open: Option<OpenList>,
}

impl View {
    /// Counts what each frame has for work that can wait by `budget`, from the next frame on.
    pub fn set_budget(&mut self, budget: Budget) {
        self.budget = budget;
    }

    /// Has a frame shown by `show`, and what lies over all of it after that. The budget of a frame begins and ends here, so
    /// that nothing fills it.
    pub fn show<I: Clone + PartialEq + Hash>(
        &mut self,
        (lent, scene): (Lent<'_, I>, &mut Scene<I>),
        backend: &mut dyn Backend,
        show: impl FnOnce(&mut Ui<'_, I>),
    ) {
        let mut spending = self.budget.whole();
        let given = ui::Given {
            lent,
            scene,
            above: &mut ui::Above::default(),
            open: &mut self.open,
            spending: &mut spending,
        };
        let mut ui = Ui::new(given, backend);
        show(&mut ui);
        ui.show_over();
    }
}
