//! Which call is which, of those that wait for a person in one session.
//!
//! What a person presses belongs to the call that they saw. The service names a call by an id, and nothing here takes its
//! word that another call never comes by that id: each distinct call gets a number as it is first seen, and what is
//! declared, focused and pressed goes by that. A call that is read again and is the same as a whole keeps its number. One
//! that differs in anything has another, which no call had before: its controls are others, and a press that was meant for
//! the first finds nothing.
//!
//! Of two that are the same as a whole, each has a number, by their order. Where the calls are read again and there is one of
//! them, it has the first's: nobody could tell which of them went.

use mikoshi_domain::chat::Pending;

use crate::kit::turns::Turns;

/// The number of one call. No other call of the state's has had it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CallNumber(u64);

/// The numbers of the calls of one session.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Numbers {
    held: Vec<(CallNumber, Pending)>,
}

impl Numbers {
    /// Takes in the calls that there are now, and gives a number to each that is new. `is_kept` says of one that isn't there
    /// whether it may come back as it was.
    ///
    /// Whether a call is still the one that was read costs nothing, however long it is. It is compared as a whole once, when it
    /// was read again.
    pub(crate) fn follow(
        &mut self,
        calls: &[&Pending],
        is_kept: impl Fn(&Pending) -> bool,
        turns: &mut Turns,
    ) {
        let is_so = self.held.len() == calls.len()
            && self
                .held
                .iter()
                .zip(calls)
                .all(|(own, call)| own.1.is_copy_of(call));
        if is_so {
            return;
        }
        let mut before = std::mem::take(&mut self.held);
        for call in calls {
            let known = before.iter().position(|(_, own)| own.is_copy_of(call));
            let known = known.or_else(|| before.iter().position(|(_, own)| own == *call));
            let number = match known {
                Some(at) => before.remove(at).0,
                None => CallNumber(turns.take()),
            };
            self.held.push((number, (*call).clone()));
        }
        before.retain(|(_, own)| is_kept(own));
        self.held.append(&mut before);
    }

    /// The number of a call, as it was last taken in.
    pub(crate) fn of(&self, call: &Pending) -> Option<CallNumber> {
        let own = self.held.iter().find(|(_, own)| own.is_copy_of(call));
        own.map(|it| it.0)
    }
}
