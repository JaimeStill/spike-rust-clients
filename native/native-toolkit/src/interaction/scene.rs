//! What one frame put before a person, as its components said it.

use crate::Rect;
use crate::interaction::fields::Fields;
use crate::interaction::hint::Hint;
use crate::interaction::places::Places;
use crate::interaction::rooms::Rooms;
use crate::interaction::select::Popup;
use crate::interaction::telling::Described;

/// A frame as it was shown: where its controls stand, its fields and what was written in them, the room of its lists, and
/// what they tell an accessibility tool of themselves.
///
/// It is no graph of what to paint, which the backend is told as it comes. Components fill one as they show themselves, and
/// whole it takes the place of the last frame's. So whoever asks what a person sees gets one frame or the other, and never a
/// part of each; nothing in it is forgotten by hand.
pub(crate) struct Scene<I> {
    /// Where the page's controls stand.
    pub places: Places<I>,
    pub fields: Fields<I>,
    pub rooms: Rooms,
    pub described: Described,
    /// The hint of each control that has one, and where that control stands.
    pub hints: Vec<(I, Rect, Hint)>,
    /// How the list of the select that is open looks.
    pub popup: Option<Popup<I>>,
}

impl<I> Default for Scene<I> {
    fn default() -> Self {
        Self {
            places: Places::default(),
            fields: Fields::default(),
            rooms: Rooms::default(),
            described: Described::default(),
            hints: Vec::new(),
            popup: None,
        }
    }
}
