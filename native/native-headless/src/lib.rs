//! The backend without a window, on which components and screens are tested without egui: a [`Window`] takes what a person
//! does as the toolkit's own events, and records what is painted.
//!
//! It also proves that the toolkit's interface to a backend isn't egui's. The text and the field are from the in-house
//! sample, `bakeoff/own` at the tag `bakeoff-samples`, where a window and a painter for them are.

mod editor;
mod field;
mod frame;
mod path;
mod text;
mod window;

pub use window::Window;
