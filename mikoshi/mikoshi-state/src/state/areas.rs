//! The two areas, and what the side pane holds of the one that the person is in.

use super::State;
use crate::area::Area;
use crate::location::Location;

impl State {
    /// The area that what shows is in, or `None` of what is in neither.
    pub fn area(&self) -> Option<Area> {
        Area::of(&self.location())
    }

    /// Whether the layout has a way to each area that always stands there.
    pub fn has_areas(&self) -> bool {
        self.has_areas
    }

    pub(super) fn set_areas(&mut self, has_areas: bool) {
        self.has_areas = has_areas;
    }

    /// Whether the side pane has the chats in the place of the contexts: beside a chat, where the layout has areas. A drawer has
    /// the contexts always, since the list of the chats is a view of its own where there is one part at a time.
    pub fn pane_has_chats(&self) -> bool {
        self.has_areas && self.is_wide() && self.area() == Some(Area::Chats)
    }

    /// Whether the chats are listed in the side pane, beside what shows.
    pub fn lists_chats_beside(&self) -> bool {
        self.pane_has_chats() && self.shows_contexts()
    }

    /// Where the way to an area leads: to where the person was last in it, and in the area itself to where that begins.
    pub fn way_to(&self, area: Area) -> Location {
        let left = self.left.at(area).filter(|_| self.area() != Some(area));
        left.cloned().unwrap_or_else(|| area.root(self.selected))
    }

    /// Has the chats read and kept as new as the service while they show, and only then.
    pub(super) fn follow_conversations(&mut self) {
        let lists_them = matches!(self.location(), Location::Chats) || self.lists_chats_beside();
        self.show_conversations(lists_them);
    }
}
