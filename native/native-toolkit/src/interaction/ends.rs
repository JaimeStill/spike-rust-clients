//! The regions that scroll and are stops of Tab, since no other stop reaches their end.

use super::places::Layers;
use super::rooms::Rooms;
use crate::{Page, Used};
use std::hash::Hash;

/// The lists that show a region whose end no stop reaches: it is a stop itself, for the arrows, as a browser's scroller is.
///
/// It owns which they are, derives that from a frame as it was shown and the [`Page`] that was, and keeps it for the frames
/// after. Whatever asks where the focus can go takes the page [as it is used](Used), which this alone makes. It takes each page
/// by value, so that none is asked that has their stops already: by those their ends are reached, and which they are would be
/// another in every frame.
#[derive(Default)]
pub(crate) struct Ends {
    unreached: Vec<&'static str>,
}

impl Ends {
    /// Finds them, on the page as the program declares it, and gives the page with a stop at each. Says whether they are others
    /// than before.
    pub fn find<'p, I: Clone + PartialEq + Hash, C: Clone>(
        &mut self,
        page: Page<'p, I, C>,
        rooms: &Rooms,
        drawn: &Layers<'_, I>,
    ) -> (Used<'p, I, C>, bool) {
        let is_unreached = |(list, least): &&(&'static str, f32)| {
            let low = drawn.all().filter(|it| it.rect.bottom >= *least);
            page.is_end_unreached(list, low.map(|it| &it.id))
        };
        let unreached = rooms.ends().iter().filter(is_unreached);
        let unreached: Vec<_> = unreached.map(|(list, _)| *list).collect();
        let is_other = unreached != self.unreached;
        self.unreached = unreached;
        (self.used(page), is_other)
    }

    /// The page as a person uses it, with a stop at each.
    pub fn used<'p, I, C>(&self, page: Page<'p, I, C>) -> Used<'p, I, C>
    where
        I: Clone + PartialEq + Hash,
        C: Clone,
    {
        page.used(&self.unreached)
    }

    /// The lists that show them.
    #[cfg(feature = "contract")]
    pub fn unreached(&self) -> &[&'static str] {
        &self.unreached
    }
}
