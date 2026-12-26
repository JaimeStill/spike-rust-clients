//! Where a person has been, for Back and Forward.

/// How many places are kept each way, the oldest let go of first, as browsers do.
pub const LIMIT: usize = 50;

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
        if self.behind.len() > LIMIT {
            self.behind.remove(0);
        }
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

    /// The place just behind.
    pub fn last(&self) -> Option<&L> {
        self.behind.last()
    }

    /// The places up to `reach` steps away, each way.
    pub fn near(&self, reach: usize) -> impl Iterator<Item = &L> {
        let near = |places: &'_ [L]| places.len().saturating_sub(reach);
        let (behind, ahead) = (near(&self.behind), near(&self.ahead));
        self.behind[behind..].iter().chain(&self.ahead[ahead..])
    }

    /// The places further than `reach` steps away, each way, to let go of some of what they hold.
    pub fn beyond(&mut self, reach: usize) -> impl Iterator<Item = &mut L> {
        let far = |places: &'_ [L]| places.len().saturating_sub(reach);
        let (behind, ahead) = (far(&self.behind), far(&self.ahead));
        let behind = self.behind[..behind].iter_mut();
        behind.chain(&mut self.ahead[..ahead])
    }

    /// The places up to `reach` steps away, each way, the nearest first and of two as near the one behind, to let go of some
    /// of what they hold.
    pub fn nearest(&mut self, reach: usize) -> impl Iterator<Item = &mut L> {
        let mut behind = self.behind.iter_mut().rev().take(reach);
        let mut ahead = self.ahead.iter_mut().rev().take(reach);
        let mut is_ahead = true;
        std::iter::from_fn(move || {
            is_ahead = !is_ahead;
            if is_ahead {
                ahead.next().or_else(|| behind.next())
            } else {
                behind.next().or_else(|| ahead.next())
            }
        })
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
