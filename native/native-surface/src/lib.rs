//! What a backend provides, and all that is said between it and what stands on it: places and colors, text, paths and
//! pictures to paint, and what a person did.
//!
//! # Purpose
//!
//! The one interface between a UI framework and everything of ours above it, at the bottom of layer 5 (`docs/layers.md`). A
//! backend is a crate that fills the [`Backend`] trait on a framework, reports each frame's [`Input`], and names the framework
//! nowhere else. What draws and what decides stand on this crate, and never see which backend it is.
//!
//! It knows no page, no control and no focus. Of `native-interface`, the document, it names two things: a
//! [`Press`](native_interface::Press) of a key, and what an accessibility tool reads, in WAI-ARIA's words
//! ([`aria`](native_interface::aria)). The check refuses any other name of it in this crate's sources, a glob and a rename
//! among them (`scripts/check/surface_names.py`). It doesn't see a value of another type that is used and never named.
//!
//! - **To paint with:** [`Point`], [`Rect`] and [`Color`]; a text as a [`Job`] and as it was [`Laid`] out, in a [`Style`]; a
//!   [`Path`] and its [`Paint`]; a [`Picture`], a still one or a video's [`Film`], whose [`Colors`] and [`Turn`] every backend
//!   reads by the same numbers.
//! - **What a person did:** [`Input`], with each [`Event`], and the [`Wheel`]; and [`Fingers`], by which every backend tells
//!   two of them alike.
//! - **A field to edit:** [`Field`], [`Doing`] and [`Edited`], with [`text_place`], [`taken_back`] and [`caret_after`], by
//!   which every backend's field does alike.
//! - **What a tool is told:** [`adapter`], the one module that names AccessKit. It makes the
//!   [`Update`](adapter::Update) that a backend is handed for the system.
//! - **Beyond the window:** [`Files`] that come from outside, [`Picking`], the asks for them, and a [`WebAddress`] to open.
//!
//! # Owns, derives, keeps
//!
//! It owns the words above, and what each promises: [`Backend`]'s documentation is what a backend has to do. It derives an
//! accessibility tree's update from nodes in ARIA's terms ([`Update::root`](adapter::Update::root) is the node that all are in), the address of a web page from a link, and a path's outlines from
//! its segments. It keeps nothing between frames. A [`Picking`] and [`Fingers`] are values that a backend holds, one each for each window.
//!
//! # Queries, commands, events, reactors
//!
//! It is an interface that others fill. A backend answers the queries [`Backend::lay`], [`Backend::fonts`] and
//! [`Backend::is_picking`], and does what the rest of [`Backend`] asks. Its events are each [`Event`] of an [`Input`], and it
//! has no reactors: a backend's own are the framework's, and what they hear comes as events.
//!
//! # Lets through
//!
//! - `native-interface`'s `Press` and `aria`, since one vocabulary says what a key and a role are, in all layers.
//! - AccessKit's types, in [`adapter`] alone, for backends: the frameworks take them, and AccessKit has the toolkit make
//!   the update and the platform's adapter apply it. A backend for a system without AccessKit, such as a browser's, is what
//!   would part the two: [`Backend::update`] would then take ARIA's words, and the translation be a crate of its own.
//!
//! # Limits
//!
//! - A [`FileList`] takes [`FileList::MOST_FILES`] entries and [`FileList::MOST_BYTES`], and its source
//!   [`FileList::LONGEST`]. It opens no file.
//! - A [`WebAddress`] is by `http` or `https`, and 8,000 bytes long at the most.
//! - Files, their asks and addresses are no part of drawing. They are here since a backend provides them, until they have a
//!   domain of their own.
//! - The feature `heard` adds what a tool hears of a window, `adapter::Heard`, for tests alone.

pub mod adapter;
mod address;
mod backend;
mod files;
mod film;
mod fingers;
mod geometry;
mod input;
mod path;
mod picking;
mod picture;
mod text;
mod typing;

pub use address::WebAddress;
pub use backend::{Backend, Doing, Edited, Field, Shape};
pub use files::{FileList, Files, NoFiles, Refused, Unfit};
pub use film::{Colors, Film, Turn};
pub use fingers::{Fingers, Pinch};
pub use geometry::{Color, Point, Rect};
pub use input::{DOUBLE_CLICK, Drag, Event, Input, Own, Wheel};
pub use path::{FillRule, Outline, Paint, Path, Segment, Stroke};
pub use picking::{Ask, AskId, Dialog, Picking};
pub use picture::{Level, Picture};
pub use text::{Family, Generic, Job, Laid, Line, Shaped, Style, TextAlign, Weight};
pub use typing::{caret_after, taken_back, text_place};
