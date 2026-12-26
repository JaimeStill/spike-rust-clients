//! The pointer, or a finger: where it is, what it went down on, and what it drags.

use super::places::{Part, Places};
use crate::Used;
use native_interface::{Control, Which};
use native_surface::{Drag, Point};
use std::hash::Hash;
use std::time::Duration;

/// How far a finger can stray in a tap, and the pointer in a click on what can be dragged. Beyond that a finger
/// scrolls, and the pointer drags.
const STRAY: (f32, f32) = (8.0, 4.0);
/// How long after a press another is one more of the same, in seconds.
pub const AGAIN: f64 = 0.3;
/// How near to it that is.
const NEAR: f32 = 6.0;
/// How long a finger stays still on what can be dragged for a long press, in seconds.
const LONG: f64 = 0.5;

/// The pointer of a window.
///
/// It owns where the pointer is, what its button is down on, the drag that goes on, how often in a row it was pressed, and
/// which presses of a double click are for nothing: the second on what stops what the first started, or on what takes
/// turns with what the first was on, and the second where the first chose from a list that closed by it, which would else land on what stood beneath (Jaime, 2026-12-25). Every other
/// press is for what is under it, however soon it follows the one before.
/// It derives from the [`Places`] of the last frame what follows a drag, when a press asks for it. It keeps what it was last
/// said to rest on, for the frame that is shown, and what the frame's drags did.
///
/// It doesn't know what a press means: it says what a button that goes up was a click on, and a program's page the rest.
pub struct Pointer<I> {
    at: Option<Point>,
    under: Option<Reach<I>>,
    pressed: Option<Pressed<I>>,
    held: Option<Held<I>>,
    /// What a finger that stays still will select, where it went down, and when.
    long: Option<(I, Point, f64)>,
    /// When and where it last went down, and how often in a row.
    last: Option<(f64, Point, u32)>,
    /// Whether that chose from a list, which is closed since.
    has_chosen: bool,
    /// What was drawn there then, whether or not that press was for it.
    on: Option<I>,
    /// What that was on, by its name then.
    named: Option<(I, native_interface::Text)>,
    /// What the frame's drags did, to which control.
    drags: Vec<(I, Drag)>,
}

/// What the pointer reaches at a place, where something is drawn. Something that is covered is nothing that a person can
/// reach, so then there is neither.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach<I> {
    /// The control there, and the regions around it.
    pub around: Vec<I>,
    /// The lists that it's in, from the innermost out.
    pub lists: Vec<&'static str>,
}

/// A press that has begun, for what it is on to be [said](Pointer::press).
pub struct Down<I> {
    at: Point,
    now: f64,
    is_finger: bool,
    shift: bool,
    /// Where it follows another so soon, and so near, that it is one more of the same: what that other was on, by its name then.
    was: Option<(I, native_interface::Text)>,
    /// What was drawn where that other went down.
    was_on: Option<I>,
    count: u32,
}

/// What the pointer, or a finger, went down on.
struct Pressed<I> {
    id: I,
    /// Which of its name it was as it went down. Another is as an element that took another's place is on the web, and a
    /// click is on one alone.
    which: Which<I>,
    part: Part,
    at: Point,
    is_finger: bool,
}

/// A drag that goes on.
struct Held<I> {
    id: I,
    from: Point,
    /// Whether it's more than a click on something in the control.
    has_strayed: bool,
}

impl<I> Default for Pointer<I> {
    fn default() -> Self {
        Self {
            at: None,
            under: None,
            pressed: None,
            held: None,
            long: None,
            last: None,
            has_chosen: false,
            on: None,
            named: None,
            drags: Vec::new(),
        }
    }
}

impl<I> Default for Reach<I> {
    fn default() -> Self {
        Self {
            around: Vec::new(),
            lists: Vec::new(),
        }
    }
}

impl<I: Clone + PartialEq + Hash> Pointer<I> {
    /// Where it is, if it's in the window.
    pub fn at(&self) -> Option<Point> {
        self.at
    }

    /// Where it is, if it rests on a control, or on a region around that.
    pub fn on(&self, id: &I) -> Option<Point> {
        let under = self.under.as_ref()?;
        self.at.filter(|_| under.around.contains(id))
    }

    /// The lists that it rests in, or `None` where nothing is drawn.
    pub fn lists(&self) -> Option<&[&'static str]> {
        self.under.as_ref().map(|it| it.lists.as_slice())
    }

    /// Whether this is what it rests on.
    pub fn rests_on(&self, under: Option<&Reach<I>>) -> bool {
        self.under.as_ref() == under
    }

    /// What the frame's drags did to a control, in order.
    pub fn drags(&self, id: &I) -> Vec<Drag> {
        let own = self.drags.iter().filter(|(own, _)| own == id);
        own.map(|(_, drag)| *drag).collect()
    }

    /// Whether a drag goes on, so that a finger doesn't scroll as well.
    pub fn is_dragged(&self) -> bool {
        self.held.is_some()
    }

    /// Forgets what the last frame's drags did.
    pub fn start_frame(&mut self) {
        self.drags.clear();
    }

    /// Takes in what it rests on in the frame that is shown next.
    pub fn rest_on(&mut self, under: Option<Reach<I>>) {
        self.under = under;
    }

    /// Takes in where it is. Says whether it moved, for a system says so of one that lies still too.
    pub fn go(&mut self, at: Point) -> bool {
        let has_moved = self.at.replace(at) != Some(at);
        if let Some(held) = &mut self.held {
            held.has_strayed |= away(at, held.from) > STRAY.1;
            if held.has_strayed {
                self.pressed = None;
                self.drags.push((held.id.clone(), Drag::Moved(at)));
            }
        }
        let strays = |it: &Pressed<I>| it.is_finger && away(at, it.at) > STRAY.0;
        self.pressed = self.pressed.take().filter(|it| !strays(it));
        has_moved
    }

    /// Takes in that it left the window.
    pub fn leave(&mut self) {
        self.at = None;
    }

    /// Takes in that whether its button is down can't be known any more: what that did ends without a click.
    pub fn lose(&mut self) {
        self.let_go(None);
        self.pressed = None;
    }

    /// Takes in that its button went down, on what is drawn there, which ends what the press before did. `None` where it is for nothing: the one
    /// before chose from a list, and this is the second of a double click there. The next after that is a first one again,
    /// since who presses on has seen what is there.
    pub fn down(
        &mut self,
        at: Point,
        on: Option<I>,
        (is_finger, shift): (bool, bool),
        now: f64,
    ) -> Option<Down<I>> {
        self.at = Some(at);
        // The one before ended where we weren't told.
        self.lose();
        let last = self
            .last
            .filter(|(then, before, _)| now - then <= AGAIN && away(at, *before) <= NEAR);
        let is_again = last.is_some();
        let was = self.named.take().filter(|_| is_again);
        let was_on = std::mem::replace(&mut self.on, on).filter(|_| is_again);
        if std::mem::take(&mut self.has_chosen) && is_again {
            self.last = None;
            return None;
        }
        let count = last.map_or(1, |(.., count)| count % 3 + 1);
        self.last = Some((now, at, count));
        Some(Down {
            at,
            now,
            is_finger,
            shift,
            was,
            was_on,
            count,
        })
    }

    /// Takes in that the click that just ended chose from a list, which is closed now.
    pub fn choose(&mut self) {
        self.has_chosen = true;
    }

    /// Says that a press is on this part of a control, and is a click if the button goes up there, and nothing else.
    pub fn press_part<C: Clone>(
        &mut self,
        down: &Down<I>,
        (id, part): (I, Part),
        page: &Used<'_, I, C>,
    ) {
        self.pressed = Some(Pressed {
            which: page.which(&id),
            id,
            part,
            at: down.at,
            is_finger: down.is_finger,
        });
    }

    /// Says what a press is on: this part of a control, which is as it says on this page, in these regions. The control among
    /// those that follows a drag begins one. Says whether it is for that control: the second of a double click isn't, where
    /// that takes turns with what the first was on.
    pub fn press<C: Clone>(
        &mut self,
        down: &Down<I>,
        (id, part): (I, Part),
        (control, page): (Option<Control<C>>, &Used<'_, I, C>),
        (places, around): (&Places<I>, &[I]),
    ) -> bool {
        let &Down {
            at,
            now,
            is_finger,
            shift,
            count,
            ..
        } = down;
        let drags = places.drags_at(at, around, is_finger);
        // A finger that stays still on what isn't a handle selects there.
        let is_long = is_finger && drags.is_none();
        let long = places.drags_at(at, around, false).filter(|_| is_long);
        self.long = long.map(|id| (id.clone(), at, now));
        // With Shift, and the second time in a row, it's a drag's alone.
        let mut is_click = drags.is_none() || !shift && count == 1;
        let is_in_turn = |it: &I| page.alternates.contains(it) && page.alternates.contains(&id);
        // Nobody means both of two that take turns by one double click, whichever way they turned.
        let is_meant = !(down.was_on.as_ref()).is_some_and(|it| *it != id && is_in_turn(it));
        is_click &= is_meant;
        let was = down.was.as_ref().filter(|(it, _)| *it == id);
        if let (Some((_, was)), Some(control)) = (was, &control) {
            // The press before this one started that. Every other click is for what is under it then, the next one too: who
            // presses on has seen it.
            is_click &= !control.is_stop || *was == control.name;
        }
        self.named = control.map(|control| (id.clone(), control.name));
        self.held = drags.map(|own| Held {
            id: own.clone(),
            from: at,
            has_strayed: !is_click || *own == id,
        });
        if let Some(held) = &self.held {
            let began = Drag::Began {
                at,
                shift,
                count,
                finger: is_finger,
            };
            self.drags.push((held.id.clone(), began));
        }
        if is_click {
            self.press_part(down, (id, part), page);
        }
        is_meant
    }

    /// Takes in that its button went up, on this. Says the part of a control that this was a click on, where it went down
    /// on the same, and that is still the control it was on this page.
    pub fn up<C: Clone>(
        &mut self,
        at: Point,
        hit: Option<(&I, Part)>,
        page: &Used<'_, I, C>,
    ) -> Option<(I, Part)> {
        self.at = Some(at);
        self.let_go(Some(at));
        let pressed = self.pressed.take()?;
        let is_on_it = hit == Some((&pressed.id, pressed.part));
        (is_on_it && page.is_same(&pressed.id, &pressed.which))
            .then_some((pressed.id, pressed.part))
    }

    /// Whether its button, which goes up here, went down close by, once, and wasn't held for long: what it did meanwhile has
    /// selected nothing. A field follows a drag from the press on, so there [`up`](Self::up) says no click of a hand that
    /// isn't quite still.
    pub fn is_tap(&self, at: Point) -> bool {
        (self.last).is_some_and(|(_, from, count)| count == 1 && away(at, from) <= STRAY.1)
    }

    /// Ends the drag of a control that something covers on the page as it is now.
    pub fn follow<C: Clone>(&mut self, page: &Used<'_, I, C>) {
        if self.held.as_ref().is_some_and(|held| page.covers(&held.id)) {
            self.let_go(None);
        }
    }

    /// Selects by a finger that has stayed still long enough where it went down. Says how long it takes until one will have.
    pub fn hold(&mut self, now: f64) -> Option<Duration> {
        if self.pressed.as_ref().is_none_or(|it| !it.is_finger) {
            self.long = None;
        }
        let (id, at, since) = self.long.take()?;
        if now - since < LONG {
            self.long = Some((id, at, since));
            return Some(Duration::from_secs_f64(LONG - (now - since)));
        }
        // It's no tap any more, and counts for two, as what it selects does.
        self.pressed = None;
        self.last = self.last.map(|(then, at, _)| (then, at, 2));
        let began = Drag::Began {
            at,
            shift: false,
            count: 2,
            finger: true,
        };
        self.drags.push((id.clone(), began));
        self.drags.push((id, Drag::Ended(at)));
        None
    }

    /// Ends a drag, at a place or where it was last.
    pub fn let_go(&mut self, at: Option<Point>) {
        if let Some(held) = self.held.take() {
            let at = at.or(self.at).filter(|_| held.has_strayed);
            let ended = Drag::Ended(at.unwrap_or(held.from));
            self.drags.push((held.id, ended));
        }
    }
}

fn away(at: Point, from: Point) -> f32 {
    (at.x - from.x).hypot(at.y - from.y)
}
