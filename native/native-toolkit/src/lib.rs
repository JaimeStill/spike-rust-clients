//! Controls, focus, accessibility, and long lists for native clients, over any backend.
//!
//! # The pieces
//!
//! - An [`App`] declares its controls as a [`Page`], runs commands, and shows itself. Nothing else is asked
//!   of it.
//! - A [`Toolkit`] outlives the frames. It is the one owner of the focus, as the DOM is on the web, and turns Tab,
//!   keys, clicks, and what an accessibility tool asks for into the commands that the page's controls declare. An
//!   app asks for the focus by its outbox, [`App::events`], and hears of it only by the command a control declares
//!   for when the focus lands there; the page declares the rest: its layers, fallbacks, and generations.
//!   It knows the order of a frame and nothing of what anything means. That is one type's beneath it, the interaction, whose
//!   steps can only be taken in their order. What it remembers is parted into types that each own one matter and say in their
//!   documentation what they own, derive and keep: the focus, the pointer, what is typed, the open list of a select, what
//!   scrolls, which regions are stops, the hints, what a tool was told, and the last frame as it was shown. None reads
//!   another's fields.
//! - A component is a function of a [`Ui`], a place, and its state. It paints, and places the
//!   page's controls. What is typed into a field is a command too, which [`Page::write`] makes. It changes only what a person
//!   sees of it, such as how far it is scrolled.
//! - A [`List`] shows rows of any height, however many there are, and lays out those in view. [`show_rows`] has every step of
//!   that, for whatever shows itself in [`Rows`]; [`List::show`] is that for controls, and [`List::show_one`] for what scrolls as
//!   one.
//! - A [`Budget`] is what a frame has for work that can wait. Everything in it spends from what is [`Left`] of that.
//! - [`Files`] that a person drops or picks are a command too, which [`Page::files`] makes of them.
//! - A [`Backend`] lays text out in the families and weights a [`Style`] names, fills and strokes boxes and vector
//!   [`Path`]s, and reaches the system. It is the only thing beneath, and no type
//!   of a backend comes through.
//!
//! Two crates stand beneath it. [`native_interface`] is the document: what a page and a control are, what keys mean, and what
//! an accessibility tool reads, in WAI-ARIA's names. [`native_surface`] is what a backend provides, with the [`adapter`] that
//! turns what a tool reads into AccessKit's tree update, which every backend hands the same to the system. The names of both
//! are let through here, until this crate has emptied into others (decision 0015).

#[cfg(feature = "contract")]
pub mod contract;
mod interaction;
mod toolkit;
mod view;

// What has left this crate stays here by its old names until the crate is gone (decision 0015, step 5).
pub use native_interface as controls;
pub use native_interface::aria::ROOT;
pub use native_surface::adapter;
pub use native_surface::{
    Ask, AskId, Backend, Color, Doing, Drag, Edited, Event, Family, Field, FileList, Files,
    FillRule, Generic, Input, Job, Laid, Level, Line, NoFiles, Outline, Own, Paint, Path, Picking,
    Picture, Point, Rect, Refused, Segment, Shape, Shaped, Stroke, Style, Unfit, WebAddress,
    Weight, Wheel, caret_after, taken_back, text_place,
};

pub use interaction::Effect;
pub use native_interface::{Branch, Control, Fallback, Many, Stop, Write, focus_node, node_id};
pub use toolkit::{App, Toolkit};
pub use view::{
    Budget, FindPart, Groups, Hint, LayRow, Laying, Left, Lines, List, Listener, Look, Painter,
    Popup, Row, Rows, Spot, Target, Ui, Wanted, show_rows,
};

/// The controls of a window: a [page](native_interface::Page) that takes [`Files`] from outside.
pub type Page<'a, I, C> = native_interface::Page<'a, I, C, Files>;
/// The same as a person uses it: see [`native_interface::Used`].
pub type Used<'a, I, C> = native_interface::Used<'a, I, C, Files>;
/// Makes the command for [`Files`] from outside, or none where they mean nothing now: see [`native_interface::Take`].
pub type Take<I, C> = native_interface::Take<I, C, Files>;
