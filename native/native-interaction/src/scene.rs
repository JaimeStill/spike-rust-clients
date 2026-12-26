//! What one frame put before a person, as whoever showed it said it.

use super::fields::Fields;
use super::hint::Due;
use super::places::{Drawn, Places};
use super::rooms::{Room, Rooms};
use super::slide::Track;
use super::standing::is_told_ready;
use super::telling::Described;
use native_interface::aria::{Node, NodeId};
use native_interface::node_id;
use native_surface::{Edited, Rect};
use std::hash::Hash;

/// A frame as it was shown: where its controls stand, its fields and what was written in them, the room of its lists, what
/// they tell an accessibility tool of themselves, and what lay over all of it.
///
/// It is no graph of what to paint, which the backend is told as it comes. Only the round begins one, for whoever
/// [shows](super::Round::show) the frame to say it to, and takes it in itself, so none is handed back that another frame began.
/// Whole it takes the place of the last frame's. So whoever asks what a person sees gets one frame or the
/// other, and never a part of each; nothing in it is forgotten by hand.
pub struct Scene<I> {
    /// Where the page's controls stand.
    pub(crate) places: Places<I>,
    pub(crate) fields: Fields<I>,
    /// Where the thumbs of its sliders go.
    pub(crate) tracks: Vec<(I, Track)>,
    pub(crate) rooms: Rooms,
    pub(crate) described: Described,
    /// Where the open list of a select and its options stand, over the page.
    pub(crate) list: Places<I>,
    /// Whether each control takes a press, as whoever paints it was told.
    pub(crate) told: Vec<(I, bool)>,
    /// The hint that was due.
    pub(crate) due: Option<Due<I>>,
}

impl<I> Scene<I> {
    /// Begins to note what is shown.
    pub(crate) fn new() -> Self {
        Self {
            places: Places::default(),
            fields: Fields::default(),
            tracks: Vec::new(),
            rooms: Rooms::default(),
            described: Described::default(),
            list: Places::default(),
            told: Vec::new(),
            due: None,
        }
    }

    /// Says where a control of the page is drawn.
    pub fn place(&mut self, drawn: Drawn<I>) {
        self.places.add(drawn);
    }

    /// Says where the thumb of a slider goes, which is drawn too.
    pub fn add_track(&mut self, id: I, track: Track) {
        self.tracks.push((id, track));
    }

    /// Where the thumb of a slider goes.
    pub(crate) fn track(&self, id: &I) -> Option<Track>
    where
        I: PartialEq,
    {
        let own = self.tracks.iter().find(|(own, _)| own == id);
        own.map(|(_, track)| *track)
    }

    /// Whether whoever painted a [final](native_interface::Control::is_final) control was told that it takes a press, which the
    /// next one finds: not where nobody asked. It asks nothing itself.
    pub fn is_told_ready(&self, id: &I) -> bool
    where
        I: PartialEq,
    {
        is_told_ready(&self.told, id)
    }

    /// Says where a part of the open list of a select is drawn, over all of the page.
    pub fn place_in_list(&mut self, drawn: Drawn<I>) {
        self.list.add(drawn);
    }

    /// Says where a list is shown, and how far it can be scrolled from there.
    pub fn show_room(&mut self, room: Room) {
        self.rooms.add(room);
    }

    /// Says how much of what a list shows is out of view at its left and at its right.
    pub fn show_beside(&mut self, list: &'static str, beside: (f64, f64)) {
        self.rooms.add_beside(list, beside);
    }

    /// Says that the wheel turns a list here too, where the list isn't.
    pub fn lend_wheel(&mut self, list: &'static str, rect: Rect) {
        self.rooms.lend(list, rect);
    }

    /// Says that a list is shown where it has no room.
    pub fn cramp(&mut self, list: &'static str) {
        self.rooms.cramp(list);
    }

    /// Says that a list has more than it shows, and how low a stop has to end for its reveal to show the list's end.
    pub fn show_end(&mut self, list: &'static str, least: f32) {
        self.rooms.add_end(list, least);
    }

    /// Says what a list tells an accessibility tool of what is in it.
    pub fn add_nodes(&mut self, list: &'static str, nodes: Vec<(NodeId, Node)>) {
        self.described.add(list, nodes);
    }

    /// Says that a field was shown, and what became of it, which says this now.
    pub fn show_field(&mut self, id: &I, edited: Edited, text: &str)
    where
        I: Clone + Hash,
    {
        self.fields.show(node_id(id));
        self.fields.write(id, edited, text);
    }

    /// The lists of the page's own that were shown: all but a select's, which lies over the page.
    #[cfg(feature = "contract")]
    pub fn lists(&self) -> Vec<&'static str> {
        let own = self.rooms.names();
        own.filter(|it| *it != super::select::LIST).collect()
    }

    /// What the rules for every page read of it: how many fields were written in, the lists that have more than they show,
    /// and where everything was drawn, the topmost last.
    #[cfg(feature = "contract")]
    pub fn seen(&self) -> (usize, Vec<&'static str>, Vec<&Drawn<I>>) {
        let scrolled = self.rooms.ends().iter().map(|(list, _)| *list);
        let drawn = super::places::Layers::new(&self.places, Some(&self.list)).all();
        (
            self.fields.count_edits(),
            scrolled.collect(),
            drawn.collect(),
        )
    }
}
