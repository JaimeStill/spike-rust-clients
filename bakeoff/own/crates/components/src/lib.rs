//! The controls a client is built from.
//!
//! Each is a widget of `own-tree`, painted from a [`Theme`], with text from `own-text`. A control
//! reports what the person did as an action, one of the types named beside it.

mod button;
mod dialog;
mod field;
mod kit;
mod label;
mod stack;
mod theme;
mod transcript;

pub use button::{Button, Pressed};
pub use dialog::{Closed, Dialog};
pub use field::{Field, Submitted};
pub use kit::Kit;
pub use label::Label;
pub use stack::{Align, Stack};
pub use theme::Theme;
pub use transcript::{Reading, Speaker, Transcript};
