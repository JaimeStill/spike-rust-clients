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
        self.put_behind(from);
        self.ahead.clear();
    }

    /// Goes back from `from` to the nearest place that `is_other`, where there is one. Those that are passed on the way are
    /// ahead then, in their order, so that none is lost for showing nothing else now.
    pub fn back(&mut self, from: L, is_other: impl Fn(&L) -> bool) -> Option<L> {
        step(&mut self.behind, &mut self.ahead, from, is_other)
    }

    /// Goes forward from `from` in the same way.
    pub fn forward(&mut self, from: L, is_other: impl Fn(&L) -> bool) -> Option<L> {
        step(&mut self.ahead, &mut self.behind, from, is_other)
    }

    /// The place just behind.
    pub fn last(&self) -> Option<&L> {
        self.behind.last()
    }

    /// Puts a place just behind the one that shows, without going anywhere: what is ahead stays.
    pub fn put_behind(&mut self, place: L) {
        self.behind.push(place);
        if self.behind.len() > LIMIT {
            self.behind.remove(0);
        }
    }

    /// Takes the place just behind out again, where it `is_it`.
    pub fn take_behind(&mut self, is_it: impl FnOnce(&L) -> bool) -> Option<L> {
        self.behind.pop_if(|place| is_it(place))
    }

    /// Puts a place just ahead of the one that shows, without going anywhere: what was ahead comes after it.
    pub fn put_ahead(&mut self, place: L) {
        self.ahead.push(place);
        if self.ahead.len() > LIMIT {
            self.ahead.remove(0);
        }
    }

    /// Takes the place just ahead out again, where it `is_it`.
    pub fn take_ahead(&mut self, is_it: impl FnOnce(&L) -> bool) -> Option<L> {
        self.ahead.pop_if(|place| is_it(place))
    }

    /// Puts before each place the one that `before` takes out of it, where it does: a person who comes to the place from behind
    /// passes that first.
    pub fn unfold(&mut self, mut before: impl FnMut(&mut L) -> Option<L>) {
        for (places, is_ahead) in [(&mut self.behind, false), (&mut self.ahead, true)] {
            for mut place in std::mem::take(places) {
                let own = before(&mut place);
                places.push(place);
                if let Some(own) = own {
                    // The nearest ahead is the last.
                    let at = places.len() - usize::from(!is_ahead);
                    places.insert(at, own);
                }
            }
            places.drain(..places.len().saturating_sub(LIMIT));
        }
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

    /// Whether there is a place behind that `is_other`, to go back to.
    pub fn has_back(&self, is_other: impl Fn(&L) -> bool) -> bool {
        self.behind.iter().any(is_other)
    }

    /// Whether there is one ahead, to go forward to.
    pub fn has_forward(&self, is_other: impl Fn(&L) -> bool) -> bool {
        self.ahead.iter().any(is_other)
    }
}

/// Takes the last of the places `on` this way that `is_other`, and puts `from` and those that are passed on the other way `off`.
fn step<L>(on: &mut Vec<L>, off: &mut Vec<L>, from: L, is_other: impl Fn(&L) -> bool) -> Option<L> {
    let at = on.iter().rposition(is_other)?;
    off.push(from);
    off.extend(on.drain(at + 1..).rev());
    on.pop()
}
