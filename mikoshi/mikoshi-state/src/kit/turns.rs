//! The number of each thing a state asks for, which tells its answer from that of an earlier one.

/// Hands out the turns, one after the other. A state holds one of these, and hands it to whatever it holds that asks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Turns(u64);

impl Turns {
    /// The next one, which nobody had before.
    pub fn take(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}
