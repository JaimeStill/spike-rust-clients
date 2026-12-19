//! The window, its input, the clipboard, and the link to the system's accessibility tools.
//!
//! [`run`] opens one window and hands every [`Event`] to the program, with the [`Window`] to act on.
//! Four foreign vocabularies pass through as they are, since the layers above speak them already:
//! `ui-events` for keys and pointers, `cursor-icon` for the pointer's shape, `accesskit` for the
//! accessibility tree, and `raw-window-handle` for the GPU.

mod accepting;
mod run;
mod window;

pub use accepting::Accepting;
pub use run::{Options, RunError, run};
pub use window::{Surface, Window};

use accesskit::ActionRequest;
use ui_events::keyboard::KeyboardEvent;
use ui_events::pointer::PointerEvent;

/// What happened to the window.
#[derive(Debug)]
pub enum Event {
    /// The window has a new size, in pixels.
    Resized {
        /// Its width.
        width: u32,
        /// Its height.
        height: u32,
    },
    /// The number of pixels to a logical unit changed.
    Rescaled(f64),
    /// The window gained or lost the keyboard.
    Focused(bool),
    /// A key went down or up. An Enter that only accepts composed text never arrives.
    Key(KeyboardEvent),
    /// The pointer moved, or one of its buttons did.
    Pointer(PointerEvent),
    /// An input method is at work.
    Compose(Compose),
    /// The time given to [`Window::wake_at`] came.
    Woken,
    /// The window must be drawn now.
    Draw,
    /// An accessibility tool attached, and needs the whole tree.
    AccessStarted,
    /// No accessibility tool is attached any more.
    AccessStopped,
    /// An accessibility tool acts on a node.
    Access(ActionRequest),
    /// The person asked to close the window.
    CloseRequested,
}

/// What an input method does to the text being composed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compose {
    /// It became ready.
    Started,
    /// The text under composition is now this. Empty means there is none.
    Preedit {
        /// The text.
        text: String,
        /// The part it highlights, in bytes, or the caret where both are equal.
        cursor: Option<(usize, usize)>,
    },
    /// This text is final.
    Commit(String),
    /// It left.
    Stopped,
}
