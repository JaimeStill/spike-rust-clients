//! What a component shows itself with: a place to paint and place controls in, lists of any length, open lists, hints, and
//! what a frame may spend.
//!
//! # Purpose
//!
//! It is to a native window what the viewport is to a page of the web: it scrolls, clips, and says what stands where. It
//! stands in layer 5 (`docs/layers.md`), over the document ([`native_interface`]), the surface that paints
//! ([`native_surface`]) and the rules of a window ([`native_interaction`]), which decide what anything a person does means. A
//! component is a function of a [`Ui`], a place, and its state. It paints, places the page's controls, and changes only what a
//! person sees of it, such as how far it is scrolled.
//!
//! - A [`Ui`] is one frame for whoever shows a part of it: it paints by its [`Backend`], places controls, and answers what a
//!   component may ask, such as where the pointer is.
//! - A [`List`] shows rows of any height, however many there are, and lays out those in view. It outlives the frame.
//! - An [`Across`] beside it shows rows that are wider than the list, and goes to the side; [`Ui::zooms`] says how much larger a
//!   person has them, and [`List::resize`] keeps what they point at.
//! - A [`Budget`] is what a frame has for work that can wait. Everything in it spends from what is [`Left`] of that.
//!
//! # To build a screen
//!
//! `native-components/examples/notes/app.rs` is one, whole and small: a list, what is open of it beside it, and a button.
//! The program declares its controls in `App::page`, and shows them in `App::show`. What the two have to agree on:
//!
//! - **What is declared is placed.** Each control that `page()` adds has to be placed in `show()`, in every frame, in view or
//!   not: by the component that shows it, or by [`Ui::place`]. Nothing makes sure of it here. Tab still stops at one that was
//!   left out: Enter presses what nobody sees, or, in what scrolls, does nothing. The contract's rules end over such a button,
//!   and a debug build of `native_components::layout` over any control that it is told the page has. Neither sees a
//!   [text to read](native_interface::Control::inert) that was placed nowhere: a tool is told of it without its place.
//! - **A list has one name,** given to [`List::new`] and to the page: to [`Page::add_many`], and to [`Page::scrolls`] in the
//!   region that it shows. By it the keys that scroll find the list, and a tool its rows. So a list
//!   [declares itself](List::declare), and says its name once. The contract refuses a frame in which the two differ.
//! - **A list's controls are given twice,** as [`Many`](native_interface::Many): to the page, and to [`List::show`]. Make both
//!   from the same state, by one function. A list looks at its rows again when [`Many::version`](native_interface::Many::version)
//!   has changed, and at no other time: a change that doesn't move it leaves the old rows standing, with their old words, which
//!   the contract sees where a command brought it.
//! - **A [`Look`]** is what rows are laid out by besides themselves. `native_components::look` makes it of the theme and a width:
//!   that of the view, which [`width_inside`] gives without the scroll bar's strip.
//! - **What scrolls as one,** such as an open thing beside its list, is a `List<(), ()>` shown by [`List::show_one`]. It is told
//!   the height, so that is laid out first, and it gives back where the top is, to paint from. Its controls are the page's own,
//!   so whoever shows it says where the one with the focus is, from the top of it all, in each frame. The list brings that into
//!   view as the focus goes there, and as it moves. `native_components::Body` finds it by itself. As
//!   something above what is read changes its height, what is read moves, but where the list is told what [became](Went) of what
//!   it says was [seen](Seen): `Body` does that too, by the pieces that it is told. To start another thing at its
//!   top is [`List::scroll_to`].
//! - **What the focus has gone to comes into view** by [`show_rows`] alone, for every list: a row that [`Rows::find`] finds, or
//!   what is [around](Rows::around) the rows.
//!
//! # Owns, derives, keeps
//!
//! It owns how what scrolls moves and what of it is laid out, how the list of a select and a hint lie over everything, and what
//! a frame spends. A [`List`] keeps, between frames, its rows with their heights, how far it is scrolled, and what a tool was told
//! of them; what it shows them by is given anew each time. A [`View`] keeps the budget and how an open list was laid out. Where
//! the focus is, what is pressed and which select is open it asks in each frame, and keeps nowhere.
//!
//! # Queries, commands, events, reactors
//!
//! - **Commands** of a frame: [`Ui::place`] with its kin for a drag, a handle, a key and an option, [`Ui::within`], which clips,
//!   [`Ui::unseen`], [`Ui::edit`], [`Ui::hint`] and [`Ui::options`]. Of a list: [`List::show`] for controls, [`List::show_one`],
//!   [`show_rows`] for whatever shows itself in [`Rows`]; [`List::bring`], which waits while the person scrolls; and those that
//!   move it.
//! - **Queries** of a frame: [`Ui::window`], [`Ui::control`], [`Ui::focus`], [`Ui::is_marked`], [`Ui::has_gone`],
//!   [`Ui::pointer_on`], [`Ui::shows`] and [`Ui::is_open`]. Of a list: [`List::fit`], which lays out what it must for that,
//!   [`List::shown`], [`List::top`] and [`List::scrolled`].
//! - **Events and reactors:** none. What a person did is a command of the page's, which the program is given.
//!
//! # Lets through
//!
//! [`Page`], [`Take`] and [`Used`] by the names that [`native_interaction`] gives them, so that nothing above names that crate. The
//! [`Backend`] is the surface's trait, and no type of a backend comes through.
//!
//! # Limits
//!
//! - A name for each row and its height are kept, in view or not, so a list's memory goes with its length.
//! - [`Ui::control`] walks the page's controls, and finds none that is in a list.

mod access;
mod across;
mod budget;
mod hint;
mod list;
mod popup;
mod ui;
#[cfg(feature = "contract")]
mod watched;

pub use access::Groups;
pub use across::Across;
pub use budget::{Budget, Left};
pub use hint::Hint;
pub use list::{
    Around, FindPart, Focused, LayRow, Laying, Lines, List, Listener, Look, Painter, Row, Rows,
    Seen, Spot, Target, Waiting, Wanted, Went, divide, show_rows, width_inside,
};
/// What a component declares its controls in: the names that [`native_interaction`] gives them, let through here, so that nothing
/// above this crate reaches the rest of that.
pub use native_interaction::{GONE, Offer, Opened, Page, Pressing, Take, Track, Used};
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
