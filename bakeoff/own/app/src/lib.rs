//! The sample's composition root: [`run`] builds every layer and joins them in one window.
//! [`Program`] is the interface without the window, for tests.

mod host;
mod measure;
mod options;
mod program;
mod stream;

pub use host::run;
pub use options::{Options, OptionsError, Screen};
pub use program::{Outcome, Program};
