//! A slider that a person drags: the value it has under their hand, and when the program is told of it.

use crate::Used;
use native_interface::{Kind, Slider, Tells, Which};
use native_surface::Point;
use std::hash::Hash;

/// Where a slider's thumb goes, as whoever shows one says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// Where the middle of the thumb is at the least, and at the most.
    pub ends: (f32, f32),
    /// How far from its middle a press is on the thumb, which it then doesn't move.
    pub reach: f32,
}

impl Track {
    /// Where the middle of the thumb is at a share of the way.
    pub fn at(&self, share: f32) -> f32 {
        self.ends.0 + (self.ends.1 - self.ends.0) * share
    }

    fn share(&self, x: f32) -> f64 {
        let long = self.ends.1 - self.ends.0;
        if long > 0.0 {
            f64::from(((x - self.ends.0) / long).clamp(0.0, 1.0))
        } else {
            0.0
        }
    }
}

/// The slider that a person holds.
///
/// It owns the value it has there, from when they take it until they let it go, whatever the program says of it meanwhile: a
/// sound that plays on doesn't pull the thumb away. It is the same slider for as long as its name, what a press on it
/// [means](native_interface::Control::meaning) and its regions' generations are the same. Where one of those changes, or it is
/// covered, refused or gone, the drag is over and nothing is sent. Where its ends change, as a length that is known better, the
/// drag goes on within the new ones.
pub(crate) struct Slide<I> {
    held: Option<Held<I>>,
    /// The one that a key moved last, for as long as that key is held.
    keyed: Option<(I, Which<I>)>,
    /// The one that a person has just moved, whichever way, for a tool to be told of.
    moved: Option<I>,
}

struct Held<I> {
    id: I,
    which: Which<I>,
    ends: (f64, f64),
    tells: Tells,
    /// How far from the thumb's middle it was taken.
    grab: f32,
    /// Where the pointer is, across.
    x: f32,
    /// Where it was as it was taken, or as the ends changed, and what value it had there. There it has that and no other, which
    /// working it out again from there would give it nearly.
    start: (f32, f64),
    /// The value as it was taken, the one it has, and the one the program was told last.
    from: f64,
    value: f64,
    sent: f64,
}

impl<I> Default for Slide<I> {
    fn default() -> Self {
        Self {
            held: None,
            keyed: None,
            moved: None,
        }
    }
}

/// A slider of the page that can be used.
fn usable<I: Clone + PartialEq + Hash, C: Clone>(page: &Used<'_, I, C>, id: &I) -> Option<Slider> {
    let control = page.find(id).filter(|it| it.refused.is_none())?;
    match control.kind {
        Kind::Slider(slider) if !page.covers(id) => Some(slider),
        _ => None,
    }
}

impl<I: Clone + PartialEq + Hash> Slide<I> {
    /// Takes in that a press is on this control. A slider is taken by it: at the thumb as it stands, and elsewhere the thumb
    /// comes there.
    pub(crate) fn begin<C: Clone>(
        &mut self,
        (id, at): (&I, Point),
        track: Option<Track>,
        page: &Used<'_, I, C>,
    ) {
        self.held = None;
        let (Some(slider), Some(track)) = (usable(page, id), track) else {
            return;
        };
        let now = slider.within(slider.now);
        let off = at.x - track.at(slider.share(now));
        let is_on_thumb = off.abs() <= track.reach;
        let value = if is_on_thumb {
            now
        } else {
            slider.at(track.share(at.x))
        };
        self.held = Some(Held {
            id: id.clone(),
            which: page.which(id),
            ends: slider.ends,
            tells: slider.tells,
            grab: if is_on_thumb { off } else { 0.0 },
            from: now,
            x: at.x,
            start: (at.x, value),
            value,
            sent: now,
        });
    }

    /// Which is held.
    pub(crate) fn held(&self) -> Option<&I> {
        self.held.as_ref().map(|it| &it.id)
    }

    /// The value of a slider that is held.
    pub(crate) fn value(&self, id: &I) -> Option<f64> {
        let held = self.held.as_ref().filter(|it| it.id == *id);
        held.map(|it| it.value)
    }

    /// Takes in where the pointer is.
    pub(crate) fn go(&mut self, at: Point, track: Option<Track>) {
        if let (Some(held), Some(track)) = (&mut self.held, track) {
            held.x = at.x;
            let (least, most) = held.ends;
            let (from, first) = held.start;
            held.value = if at.x == from {
                first
            } else {
                least + (most - least) * track.share(at.x - held.grab)
            };
        }
    }

    /// Lets go of what isn't the same slider any more, and holds one whose ends changed within them. Says whether it let go.
    pub(crate) fn follow<C: Clone>(&mut self, page: &Used<'_, I, C>) -> bool {
        let Some(held) = &mut self.held else {
            return false;
        };
        let is_same = page.is_same(&held.id, &held.which);
        let Some(slider) = usable(page, &held.id).filter(|_| is_same) else {
            self.held = None;
            return true;
        };
        if slider.ends != held.ends {
            held.ends = slider.ends;
            for value in [&mut held.value, &mut held.from, &mut held.sent] {
                *value = slider.within(*value);
            }
            // The words said this value, so it has it until the pointer moves on.
            held.start = (held.x, held.value);
        }
        false
    }

    /// Whether a press of one of a slider's own keys is for it: one that is held is not, where this has become another slider
    /// since that key first moved it.
    pub(crate) fn hears<C: Clone>(
        &mut self,
        id: &I,
        is_repeated: bool,
        page: &Used<'_, I, C>,
    ) -> bool {
        let keyed = self.keyed.as_ref().filter(|(own, _)| own == id);
        if let Some((_, which)) = keyed.filter(|_| is_repeated) {
            return page.is_same(id, which);
        }
        self.keyed = Some((id.clone(), page.which(id)));
        true
    }

    /// What the program is to be told of a slider that is held, once all that happened in a frame is gone through.
    pub(crate) fn due<C: Clone>(&mut self, page: &Used<'_, I, C>) -> Option<C> {
        self.follow(page);
        let is_due = |it: &&mut Held<I>| it.tells == Tells::AsItMoves;
        let held = self.held.as_mut().filter(is_due)?;
        let sent = std::mem::replace(&mut held.sent, held.value);
        let (id, value) = (held.id.clone(), held.value);
        self.send(&id, (sent, value), page)
    }

    /// Takes in that it is let go. Gives what the program is to be told of that.
    pub(crate) fn end<C: Clone>(&mut self, page: &Used<'_, I, C>) -> Option<C> {
        self.follow(page);
        let held = self.held.take()?;
        self.send(&held.id, (held.sent, held.value), page)
    }

    /// Takes in that the person wants none of it: the value is what it was as they took it.
    pub(crate) fn give_up<C: Clone>(&mut self, page: &Used<'_, I, C>) -> Option<C> {
        self.follow(page);
        let held = self.held.take()?;
        self.send(&held.id, (held.sent, held.from), page)
    }

    /// Takes in that it ended where nobody let it go.
    pub(crate) fn lose(&mut self) {
        self.held = None;
    }

    /// Notes that a person moved it by a key, or by a tool.
    pub(crate) fn note(&mut self, id: &I) {
        self.moved = Some(id.clone());
    }

    /// The slider that a person has moved since this was last asked for.
    pub(crate) fn take_moved(&mut self) -> Option<I> {
        self.moved.take()
    }

    fn send<C: Clone>(
        &mut self,
        id: &I,
        (sent, value): (f64, f64),
        page: &Used<'_, I, C>,
    ) -> Option<C> {
        if sent == value {
            return None;
        }
        self.note(id);
        page.slid(id, value)
    }
}
