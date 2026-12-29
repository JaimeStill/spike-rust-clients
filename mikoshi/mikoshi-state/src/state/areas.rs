//! The two areas, and what the side pane holds of the one that the person is in.

use super::State;
use crate::area::{Area, Areas, Talk};
use crate::location::Location;
use crate::view::View;

impl State {
    /// The area that what shows is in, or `None` of what is in neither.
    pub fn area(&self) -> Option<Area> {
        Area::of(&self.location())
    }

    /// Whether the layout has a way to each area that always stands there.
    pub fn has_areas(&self) -> bool {
        matches!(self.areas, Areas::OneAtATime | Areas::Both)
    }

    /// Whether the side pane has the chats in the place of the contexts: beside a chat, where the layout shows one area at a time.
    /// A drawer has the contexts always, since the list of the chats is a view of its own where there is one part at a time.
    pub fn pane_has_chats(&self) -> bool {
        let is_one = self.has_areas() && self.beside.is_none();
        is_one && self.is_wide() && self.area() == Some(Area::Chats)
    }

    /// Whether the chats are listed in the side pane, beside what shows.
    pub fn lists_chats_beside(&self) -> bool {
        self.pane_has_chats() && self.shows_contexts()
    }

    /// Where the way to an area leads: to where the person was last in it, and in the area itself to where that begins. Of both
    /// that show, the one that they went to last is the one they are in.
    pub fn way_to(&self, area: Area) -> Location {
        let root = || area.root(self.selected);
        if self.area() == Some(area) {
            return root();
        }
        let shown = self.beside.map(|it| match area {
            Area::Files => self.view_place(),
            Area::Chats => it.talk.location(),
        });
        let shown = shown.filter(|it| Area::of(it) == Some(area));
        shown
            .or_else(|| self.left.at(area).cloned())
            .unwrap_or_else(root)
    }

    /// Has the chats read and kept as new as the service while they show, and only then.
    pub(super) fn follow_conversations(&mut self) {
        let lists_them = self.talk() == Some(Talk::All) || self.lists_chats_beside();
        let lists_them = lists_them || *self.listing() == View::Chats;
        self.show_conversations(lists_them);
    }
}
