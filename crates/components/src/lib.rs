//! The components native clients are built from.
//!
//! Each is shown with a [`native_toolkit::Ui`], and neither knows what lies beneath that.
//! [`native_markdown`] holds what a [`Transcript`] shows and what is selected in it.

mod button;
mod theme;
mod transcript;
mod tree;

pub use button::{Kind, button, button_size, ring};
pub use theme::{Colors, Theme};
pub use transcript::{LinkKey, Names, Transcript};
pub use tree::{Rows, Tone, Tree, Words};
