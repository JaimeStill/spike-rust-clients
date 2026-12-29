//! How a page looks: the theme, the glyphs, and where each part of a layout goes.
//!
//!
//! # Purpose
//!
//! The second of the interface's pillars, in layer 5 (`docs/layers.md`). What a page is, and in what order, others say;
//! what happens on it, others decide. A screen names the parts that the page has, and this says how large they are, where
//! they go, and in what colors and letters. It never makes a control, and it decides no order: it is told of the
//! controls ([`layout::Part::lay`]), and one that it was given no place for ends a debug build, and in a release gets one at the
//! end, and is said.
//!
//! ```
//! use native_design::layout::{Measure, Part, Room};
//! use native_surface::{Color, Job, Laid, Style};
//! # use native_surface::{Line, Shaped};
//! # use std::rc::Rc;
//! # struct Drawn;
//! # impl Shaped for Drawn {
//! #     fn lines(&self, _: &str) -> Vec<Line> { Vec::new() }
//! #     fn longest_word(&self) -> f32 { 40.0 }
//! #     fn any(&self) -> &dyn std::any::Any { self }
//! # }
//! # fn drawn(job: Job) -> Rc<Laid> { Rc::new(Laid::new(job, (80.0, 20.0), 1, Box::new(Drawn))) }
//!
//! /// What a screen knows and a layout has to ask for.
//! struct Screen;
//!
//! impl Measure<&'static str> for Screen {
//!     fn lay(&mut self, job: Job) -> Rc<Laid> {
//!         drawn(job) // A program has its backend do this.
//!     }
//!
//!     fn size(&mut self, key: &&'static str, _: Room) -> Option<(f32, f32)> {
//!         match *key {
//!             "save" => Some((60.0, 30.0)),
//!             _ => None,
//!         }
//!     }
//! }
//!
//! let title = Part::words(Job::new("A new context", Style::new(15.0, Color::new(0, 0, 0))));
//! let page = Part::column().gap(8.0).with([title, Part::named("save")]);
//! // The page has one control, and it has to have a place.
//! let places = page.lay(&["save"], &mut Screen, 320.0);
//! assert_eq!(places.get(&"save").map(|it| it.top), Some(28.0));
//! ```
//!
//! # Owns, derives, keeps
//!
//! It owns no value and no choice: the sets of `native-tokens` own the first, a program's settings the second. A
//! [`Theme`] is derived from a resolved set, a text size and a window's width, and [`layout::Places`] from a
//! declaration, a width and what a screen says of sizes. Nothing is kept from one frame to the next.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** all of it.
//! - **Commands, events, reactors:** none. [`glyph::glyph`] and [`layout::outline`] draw on the backend they are handed.
//!
//! # Lets through
//!
//! - `native-surface`'s geometry, colors, texts and paths, and its `Backend`, which this stands on.
//! - `native-tokens`' `Resolved` and `Hue`, which a theme is made from and read by.
//! - Of `taffy`, which works the layouts out, nothing: only `layout` names it.
//!
//! # Limits
//!
//! - A fault in a declaration, such as a part that is named and isn't there, panics in a debug build, and so in every
//!   test. A release goes on, since a person's work would go with the program: a control of the page without a place gets
//!   one at the end, and what was wrong is in [`layout::Places::faults`], which the program has to take from there.
//! - A layout is as deep as its declaration, which is walked by recursion.

pub mod glyph;
pub mod layout;
mod theme;

pub use theme::{
    Durations, Families, Leading, Radii, Scale, Sizes, Spaces, Surfaces, Theme, Widths,
};
