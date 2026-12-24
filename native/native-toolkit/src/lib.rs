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
//! - A [`List`] shows rows of any height, however many there are, and lays out those in view.
//! - A [`Budget`] is what is left of a frame for work that can wait, shared by everything in it.
//! - [`Files`] that a person drops or picks are a command too, which [`Page::files`] makes of them.
//! - A [`Backend`] lays text out in the families and weights a [`Style`] names, fills and strokes boxes and vector
//!   [`Path`]s, and reaches the system. It is the only thing beneath, and no type
//!   of a backend comes through.
//!
//! One crate is let through: [`controls`], beneath the toolkit, which says what a control is, what keys mean, and what
//! an accessibility tool reads, in WAI-ARIA's names. [`adapter`] alone turns that into AccessKit's tree update, which
//! every backend hands the same to the system.

mod access;
pub mod adapter;
mod address;
mod backend;
mod budget;
#[cfg(feature = "contract")]
pub mod contract;
mod ends;
mod fields;
mod files;
mod focus;
mod geometry;
mod hint;
mod input;
mod interaction;
mod list;
mod outcome;
mod path;
mod picking;
mod picture;
mod places;
mod pointer;
mod rooms;
mod scene;
mod scroll;
mod select;
mod telling;
mod text;
mod toolkit;
mod typed;
mod typing;
mod ui;

pub use native_interface as controls;

pub use access::Groups;
pub use adapter::ROOT;
pub use address::WebAddress;
pub use backend::{Backend, Doing, Edited, Field, Shape};
pub use budget::Budget;
pub use files::{FileList, Files, NoFiles, Refused, Unfit};
pub use focus::Effect;
pub use geometry::{Color, Point, Rect};
pub use hint::Hint;
pub use input::{Drag, Event, Input, Own, Wheel};
pub use list::{Lines, List, Look, Painter, Row, Spot};
pub use native_interface::{Branch, Control, Fallback, Many, Stop, Write, focus_node, node_id};
pub use path::{FillRule, Outline, Paint, Path, Segment, Stroke};
pub use picking::{Ask, AskId, Picking};
pub use picture::{Level, Picture};
pub use select::Popup;
pub use text::{Family, Generic, Job, Laid, Line, Shaped, Style, Weight};
pub use toolkit::{App, Toolkit};
pub use typing::{caret_after, taken_back, text_place};
pub use ui::Ui;

/// The controls of a window: a [page](native_interface::Page) that takes [`Files`] from outside.
pub type Page<'a, I, C> = native_interface::Page<'a, I, C, Files>;
/// Makes the command for [`Files`] from outside, or none where they mean nothing now: see [`native_interface::Take`].
pub type Take<I, C> = native_interface::Take<I, C, Files>;
