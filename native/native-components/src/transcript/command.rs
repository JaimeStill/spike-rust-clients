//! What a person can do with a conversation, however they ask for it.

use super::lead::Lead;

/// One thing to do. A click, a key, a menu, an accessibility tool, and a test all send the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Put the selected letters on the clipboard, or the passage last clicked.
    Copy,
    /// Select every letter.
    SelectAll,
    /// Select nothing.
    ClearSelection,
    /// Follow a link to where it leads, which [`Lead`] alone decides.
    Open(Lead),
    /// Open what a message's title folds away, or fold it.
    Fold(u64),
    /// Move the view.
    Scroll(Scroll),
}

/// A way to move the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    /// A little up.
    Up,
    /// A little down.
    Down,
    /// Nearly a view up.
    PageUp,
    /// Nearly a view down.
    PageDown,
    /// To the first message.
    Start,
    /// To the end, which then stays in view as more arrives.
    End,
}
