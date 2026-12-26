//! [`Laid`]: which place of the file each frame given to the output is from.

use std::collections::VecDeque;

/// The frames given to the output since it was last emptied, in stretches that follow on in the file.
#[derive(Debug, Default)]
pub(crate) struct Laid {
    /// Where each stretch begins: the frame given, and its place in the file.
    stretches: VecDeque<(u64, u64)>,
    given: u64,
}

impl Laid {
    /// So many frames more were given, the first of them from this place.
    pub fn lay(&mut self, at: u64, frames: u64) {
        let follows = self
            .stretches
            .back()
            .is_some_and(|&(first, place)| at == place.saturating_add(self.given - first));
        if !follows {
            self.stretches.push_back((self.given, at));
        }
        self.given += frames;
    }

    /// How many were given in all.
    pub fn given(&self) -> u64 {
        self.given
    }

    /// The place of the ear once so many frames were heard, and `None` where nothing was given. The stretches before it are
    /// forgotten, so it is asked for ever later frames.
    pub fn place(&mut self, heard: u64) -> Option<u64> {
        let heard = heard.min(self.given);
        while self
            .stretches
            .get(1)
            .is_some_and(|&(first, _)| first <= heard)
        {
            self.stretches.pop_front();
        }
        let &(first, place) = self.stretches.front()?;
        Some(place.saturating_add(heard.saturating_sub(first)))
    }
}
