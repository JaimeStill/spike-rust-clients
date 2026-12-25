//! What went wrong in the program itself as it drew, for whoever runs it: a person can do nothing about it, and is told
//! nothing. Every debug build ends over such a fault instead.

use native_components::layout::Places;
use std::cell::RefCell;
use std::collections::BTreeSet;

/// How many are kept. The same comes in each frame, and is one; past these the first say enough.
const KEPT: usize = 64;

/// The faults of the layouts so far, each once, and those that nobody has taken yet.
#[derive(Default)]
pub(super) struct Faults(RefCell<(BTreeSet<String>, Vec<String>)>);

impl Faults {
    /// Takes in what is wrong in a layout.
    pub fn take_from<K>(&self, places: &Places<K>) {
        for fault in places.faults() {
            let (known, new) = &mut *self.0.borrow_mut();
            if known.len() < KEPT && known.insert(fault.clone()) {
                new.push(fault);
            }
        }
    }

    /// Those that came since this was last asked.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut().1)
    }
}
