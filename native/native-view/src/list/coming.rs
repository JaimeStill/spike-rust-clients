//! What has come to a list and is still to be brought into view.

use super::rows::Wanted;
use native_interaction::Landing;

/// What names what comes to a list.
pub(crate) enum What<K> {
    /// A row, such as the one that is chosen now. It gives way to the row that a person goes to in the very frame it comes in,
    /// which has the keyboard and would be out of view; and it isn't brought while it has the focus itself, for who is there
    /// has it where they saw it.
    Row(K),
    /// The part that whoever shows the list [places](super::Rows::came), such as why something failed. A person is to see it
    /// though the focus lands in that frame, which is often what the same answer brought about.
    Part,
}

/// What came last, by its name, until it has been brought into view.
///
/// It owns that. While the person scrolls it waits, and it comes once when they have stopped. Whatever comes later takes its
/// place, and so does an act of theirs that goes elsewhere: the focus lands on another control, or they ask for something else
/// in this list. In the frame that it comes in, what they ask for goes before a row and after a part, by [`What`]. What isn't there yet waits for that first, whatever they do meanwhile. Where it stands is asked for in each
/// frame, since what is around it may move as it waits.
pub(crate) struct Coming<K>(Option<Came<K>>);

struct Came<K> {
    what: What<K>,
    /// The stay of the focus in which it was there first, once it was.
    since: Option<Landing>,
}

impl<K> Default for Coming<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq> Coming<K> {
    /// Takes in what comes.
    pub fn bring(&mut self, what: What<K>) {
        self.0 = Some(Came { what, since: None });
    }

    /// What is still to be brought.
    pub fn what(&self) -> Option<&What<K>> {
        self.0.as_ref().map(|came| &came.what)
    }

    /// Whether it was held back in the frame that is shown, though it is there.
    pub fn waits(&self) -> bool {
        self.0.as_ref().is_some_and(|came| came.since.is_some())
    }

    /// What comes into view in a frame: what came, which stands at `place`, or else what is wanted. `focused` is
    /// the row that has the focus. It says also whether that is what came, which no hand moved there.
    pub fn choose<P>(
        &mut self,
        place: Option<P>,
        wanted: Option<Wanted<P>>,
        focused: Option<&K>,
        (landing, is_scrolled): (Landing, bool),
    ) -> Option<(P, bool)> {
        let wanted_now = |it: Wanted<P>| Some((it.unless_scrolled(is_scrolled)?, false));
        let since = self.0.as_ref().and_then(|came| came.since);
        let has_asked = matches!(wanted, Some(Wanted::Asked(_)));
        let is_passed = match self.what() {
            Some(What::Row(row)) => (has_asked && place.is_some()) || focused == Some(row),
            Some(What::Part) | None => false,
        };
        let is_over = is_passed
            || since.is_some_and(|since| place.is_none() || since != landing || has_asked);
        if is_over {
            self.0 = None;
        }
        let (Some(came), Some(place)) = (&mut self.0, place) else {
            return wanted.and_then(wanted_now);
        };
        if is_scrolled {
            came.since = Some(since.unwrap_or(landing));
            return wanted.and_then(wanted_now);
        }
        self.0 = None;
        Some((place, true))
    }
}
