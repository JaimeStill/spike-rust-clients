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
                new.push(fault.clone());
            }
        }
    }

    /// Those that came since this was last asked.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut().1)
    }
}

#[cfg(test)]
mod tests {
    use super::{Faults, KEPT};
    use native_components::layout::{Measure, Part, Room};
    use native_surface::{Job, Laid};
    use std::rc::Rc;

    /// Knows no size, and lays out no text.
    struct Nobody;

    impl Measure<usize> for Nobody {
        fn lay(&mut self, _: Job) -> Rc<Laid> {
            unreachable!("no part has a text")
        }

        fn size(&mut self, _: &usize, _: Room) -> Option<(f32, f32)> {
            None
        }
    }

    /// A layout comes with each frame, and with the same faults.
    #[test]
    fn a_fault_is_handed_on_once_however_many_frames_have_it() {
        let faults = Faults::default();
        let left_out = |key| Part::column().lay_as_released(&[key], &mut Nobody, 100.0);
        for _ in 0..3 {
            faults.take_from(&left_out(1));
        }
        let said = "the page has 1, and the layout shows it nowhere";
        assert_eq!(faults.take(), [said]);
        faults.take_from(&left_out(1));
        assert_eq!(faults.take(), [""; 0]);
        for key in 0..2 * KEPT {
            faults.take_from(&left_out(key));
        }
        assert_eq!(faults.take().len(), KEPT - 1);
    }
}
