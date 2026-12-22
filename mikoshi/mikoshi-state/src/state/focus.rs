//! What the state asks of the focus, which the UI owns, as the DOM does on the web: the state keeps none of it.

use super::{Event, State};
use crate::focus::Focus;

impl State {
    /// Asks the UI to move the focus to `focus`, by the outbox. The UI moves it at once where that control is there
    /// and can have it, and otherwise not at all.
    pub(super) fn request_focus(&mut self, focus: Focus) {
        self.outbox.push(Event::FocusRequested(focus));
    }

    /// How many views have opened. A view's controls are new ones in each, as what an outlet shows is new after a
    /// navigation on the web, so that the focus on one of them is gone once another opens.
    pub fn visits(&self) -> u64 {
        self.visits
    }

    /// How many dialogs have opened. Each is a layer of its own, which takes the focus to its first control, even
    /// where it takes another's place.
    pub fn dialogs(&self) -> u64 {
        self.dialogs
    }
}
