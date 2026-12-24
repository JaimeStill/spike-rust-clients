//! What comes of an event.

/// What an event means, which is decided before anything comes of it.
pub(crate) enum Outcome<I, C> {
    Nothing,
    /// The program is asked for this.
    Command(C),
    /// The focus goes somewhere, taken by the keyboard or not.
    Focus(I, bool),
    /// The focus goes to a select, whose list opens there.
    Open(I),
    /// The control that has the focus comes into view.
    Reveal,
}
