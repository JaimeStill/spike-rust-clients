//! Where a person has been, for Back and Forward.

/// The places behind and ahead of the one that shows. That one isn't held here, so the two can't disagree:
/// each step hands it in and gets the next one back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History<L> {
    behind: Vec<L>,
    ahead: Vec<L>,
}

impl<L> Default for History<L> {
    fn default() -> Self {
        Self {
            behind: Vec::new(),
            ahead: Vec::new(),
        }
    }
}

impl<L> History<L> {
    /// Leaves `from` for somewhere new, after which there is nothing ahead.
    pub fn leave(&mut self, from: L) {
        self.behind.push(from);
        self.ahead.clear();
    }

    /// Goes back from `from`, when there is somewhere to go.
    pub fn back(&mut self, from: L) -> Option<L> {
        let to = self.behind.pop()?;
        self.ahead.push(from);
        Some(to)
    }

    /// Goes forward from `from`, when there is somewhere to go.
    pub fn forward(&mut self, from: L) -> Option<L> {
        let to = self.ahead.pop()?;
        self.behind.push(from);
        Some(to)
    }

    /// Whether there is anything to go back to.
    pub fn has_back(&self) -> bool {
        !self.behind.is_empty()
    }

    /// Whether there is anything to go forward to.
    pub fn has_forward(&self) -> bool {
        !self.ahead.is_empty()
    }
}
