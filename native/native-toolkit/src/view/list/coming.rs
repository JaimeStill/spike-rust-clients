//! What has come to a list and is still to be brought into view.

use super::rows::Wanted;
use native_interaction::Landing;

/// What names what comes to a list.
pub(super) enum What<K> {
    /// A row.
    Row(K),
    /// The part that whoever shows the list [places](super::Rows::came).
    Part,
}

/// What came last, by its name, until it has been brought into view.
///
/// It owns that. While the person scrolls it waits, and it comes once when they have stopped. Whatever comes later takes its
/// place, and so does an act of theirs that goes elsewhere: the focus lands on another control, or they ask for something else
/// in this list. What isn't there yet waits for that first, whatever they do meanwhile. Where it stands is asked for in each
/// frame, since what is around it may move as it waits.
pub(super) struct Coming<K>(Option<Came<K>>);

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

impl<K> Coming<K> {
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

    /// What comes into view in a frame: what came, which stands at `place`, or else what is wanted. What came is the latest
    /// in its first frame, and goes before all that was wanted by then.
    pub fn choose<P>(
        &mut self,
        place: Option<P>,
        wanted: Option<Wanted<P>>,
        (landing, is_scrolled): (Landing, bool),
    ) -> Option<P> {
        let wanted_now = |it: Wanted<P>| it.unless_scrolled(is_scrolled);
        let since = self.0.as_ref().and_then(|came| came.since);
        let is_over = since.is_some_and(|since| {
            place.is_none() || since != landing || matches!(wanted, Some(Wanted::Asked(_)))
        });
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
        Some(place)
    }
}
