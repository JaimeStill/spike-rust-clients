//! Which place of what scrolls is kept in view: that of what has the focus.

use native_interface::aria::NodeId;
use native_surface::Rect;

/// How far the top and the bottom of something are from the top of all that scrolls.
type Edges = (f32, f32);

/// What moves, by a choice or by the text growing, what is in a place that changed its height, and what the view leaves out as it
/// gets lower, is brought into view as the focus going to it is, where it showed before. What a person has scrolled away from stays away, until they go to it, type in
/// it, or scroll back towards it: from the first turn that leaves it nearer an edge, though it still shows, or what grows would
/// bring it back between the turns of a slow hand. What they have just pressed isn't brought, as in a browser: it would leave
/// the pointer before they let go. A place that is new grows from nothing, so its focus is brought; so is a focus just given
/// back, where what is around it changed its height in that same frame, which is meant: what a person had there has moved
/// anyway.
///
/// It owns where that was in the last frame, by the control's node, so that a list keeps it whatever names its page has.
#[derive(Default)]
pub(crate) struct Held {
    height: f32,
    /// How high the view was.
    view: f32,
    /// What had the focus in the last frame, where it was, and whether it showed as that frame ended.
    focus: Option<(NodeId, Edges, bool)>,
    /// Whether the person is scrolling away from that.
    is_left: bool,
}

impl Held {
    /// Takes in where what has the focus is now, in all of it this high and in a `view` this high, and says whether that moved it
    /// and is to be followed.
    pub fn follow(&mut self, (height, view): (f32, f32), now: Option<(NodeId, Edges)>) -> bool {
        let has_grown = self.height.to_bits() != height.to_bits();
        self.height = height;
        let is_lower = view < std::mem::replace(&mut self.view, view);
        let bits = |(top, bottom): Edges| (top.to_bits(), bottom.to_bits());
        match (&self.focus, now) {
            (Some((old, before, was_shown)), Some((own, now))) if *old == own => {
                let has_moved = has_grown || is_lower || bits(*before) != bits(now);
                *was_shown && !self.is_left && has_moved
            }
            _ => {
                self.is_left = false;
                has_grown
            }
        }
    }

    /// Notes where that came to be in the `view`, with the top of it all at `top`, as the person scrolled it `by` so much.
    /// `has_gone` says whether they went there in this frame.
    pub fn note(
        &mut self,
        now: Option<(NodeId, Edges)>,
        view: Rect,
        (top, by): (f32, f32),
        has_gone: bool,
    ) {
        // How far it is from the nearer edge, inside of it.
        let inside =
            |(first, last): Edges, top: f32| (top + first - view.top).min(view.bottom - top - last);
        if let Some((_, place)) = now
            && by != 0.0
        {
            self.is_left = inside(place, top) < inside(place, top + by);
        }
        self.is_left &= !has_gone;
        self.focus = now.map(|(id, (first, last))| {
            let shows = (top + last).min(view.bottom) - (top + first).max(view.top);
            // One higher than the view never shows whole.
            let is_whole = shows > last - first - 1.0 || last - first > view.height();
            (id, (first, last), shows > 0.0 && is_whole)
        });
    }
}
