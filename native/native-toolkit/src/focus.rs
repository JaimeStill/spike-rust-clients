//! The focus, and the list that is open on the select that has it.
//!
//! They are one state, as in a browser, where a select's list is open only while the select has the focus. So a list has no
//! select of its own to name: whatever moves the focus closes it, and none can be opened anywhere else, in whatever order a
//! frame's events come.

use crate::select::Open;

/// Which control has the focus, and the open list of that where it is a select and one is open.
pub(crate) struct Focus<I> {
    on: Option<I>,
    list: Option<Open>,
}

impl<I> Default for Focus<I> {
    fn default() -> Self {
        Self {
            on: None,
            list: None,
        }
    }
}

impl<I: Clone + PartialEq> Focus<I> {
    /// The control that has it.
    pub fn id(&self) -> Option<&I> {
        self.on.as_ref()
    }

    /// The open list, with its select.
    pub fn list(&self) -> Option<(&I, &Open)> {
        self.on.as_ref().zip(self.list.as_ref())
    }

    /// The open list of this select.
    pub fn list_of(&self, id: &I) -> Option<&Open> {
        self.list().filter(|(own, _)| *own == id).map(|(_, it)| it)
    }

    /// The open list, to change.
    pub fn list_mut(&mut self) -> Option<&mut Open> {
        self.list.as_mut()
    }

    /// Moves it. Returns the select whose list that closed.
    #[must_use = "what is drawn of the list has to go"]
    pub fn go(&mut self, to: Option<I>) -> Option<I> {
        let closed = if self.on == to { None } else { self.close() };
        self.on = to;
        closed
    }

    /// Opens a list on this select. Where that hasn't the focus, nothing opens.
    pub fn open(&mut self, id: &I, list: Open) {
        if self.on.as_ref() == Some(id) {
            self.list = Some(list);
        }
    }

    /// Closes the list. Returns the select that had it.
    #[must_use = "what is drawn of the list has to go"]
    pub fn close(&mut self) -> Option<I> {
        self.list.take().and_then(|_| self.on.clone())
    }

    /// Hands the list out to be shown, for [`Self::open`] to take back.
    pub fn lend(&mut self) -> Option<(I, Open)> {
        self.on.clone().zip(self.list.take())
    }
}
