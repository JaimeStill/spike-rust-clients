//! The regions that scroll and are stops of Tab, since no other stop reaches their end.

use crate::Page;
use crate::interaction::places::Layers;
use crate::interaction::rooms::Rooms;
use std::hash::Hash;

/// The lists that show a region whose end no stop reaches: it is a stop itself, for the arrows, as a browser's scroller is.
///
/// It owns which they are, derives that from a frame as it was shown and the [`Page`] that was, and keeps it for the frames
/// after. The page of each is [made so](Self::add_to) before anything asks where the focus can go.
#[derive(Default)]
pub(crate) struct Ends {
    unreached: Vec<&'static str>,
}

impl Ends {
    /// Finds them, on the page as the program declares it. Says whether they are others than before.
    pub fn find<I: Clone + PartialEq + Hash, C: Clone>(
        &mut self,
        page: &Page<'_, I, C>,
        rooms: &Rooms,
        drawn: &Layers<'_, I>,
    ) -> bool {
        let is_unreached = |(list, least): &&(&'static str, f32)| {
            let low = drawn.all().filter(|it| it.rect.bottom >= *least);
            page.is_end_unreached(list, low.map(|it| &it.id))
        };
        let unreached = rooms.ends().iter().filter(is_unreached);
        let unreached: Vec<_> = unreached.map(|(list, _)| *list).collect();
        let is_other = unreached != self.unreached;
        self.unreached = unreached;
        is_other
    }

    /// Has the page stop at each.
    pub fn add_to<I: Clone + PartialEq + Hash, C: Clone>(&self, page: &mut Page<'_, I, C>) {
        page.stop_at(&self.unreached);
    }

    /// The lists that show them.
    #[cfg(feature = "contract")]
    pub fn unreached(&self) -> &[&'static str] {
        &self.unreached
    }
}
