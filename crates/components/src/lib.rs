//! The components native clients are built from, on egui.
//!
//! Everything here names egui, and nothing beneath it does: [`native_markdown`] holds what a
//! [`Transcript`] shows and what is selected in it.

mod button;
mod fonts;
mod theme;
mod transcript;
mod window;

pub use button::{Kind, button};
pub use theme::{Colors, Theme};
pub use transcript::Transcript;
pub use window::open;
