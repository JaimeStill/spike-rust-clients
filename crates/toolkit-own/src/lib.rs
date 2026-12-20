//! Our own parts beneath the toolkit: text, a text field, painting that is recorded, and no window.
//!
//! It proves that the toolkit's interface to a backend isn't egui's. The text and the field are from
//! `bakeoff/own`, where a window and a painter for them are. Here a [`Window`] takes what a person does as the
//! toolkit's own events, for tests.

mod editor;
mod field;
mod frame;
mod text;
mod window;

pub use frame::Paint;
pub use window::Window;
