//! The focus, as the DOM's is on the web: where it is, and where it goes as controls and layers come and go.

use crate::Used;
use native_interface::{Key, Kind, Press, Which};
use native_surface::Event;
use std::hash::Hash;

/// What a program asks of its window.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect<I> {
    /// Moves the focus to a control, as the DOM's `focus()` does: at once where it can have it, and otherwise
    /// not at all. Nothing waits.
    Focus(I),
    /// Moves the focus back to what had it when a person left a view that now comes back, which stands as they left it:
    /// as [`Focus`](Self::Focus), but the view doesn't scroll to it, as the DOM's `focus({ preventScroll: true })`.
    Restore(I),
    /// Gives the focus back to what had it before it came to a control, by a person or by [`Focus`](Self::Focus), and the
    /// view doesn't scroll to it either. Where the focus is on another control by now, nothing is to be given back.
    Return {
        /// The control that is left.
        from: I,
        /// Where it goes if what had it is gone, as from any that is gone. Where this isn't there either, it stays.
        to: I,
    },
}

/// The focus of a window.
///
/// It owns which control has the focus, how it came there, and the layers that are open, each with what had the focus as it
/// opened. It derives from the [page](Used), each time that is [followed](Self::follow), whether the control is there still,
/// where the focus goes from one that isn't, and [which](Which) of its name the control is. It keeps what the page
/// said last of the control that has it, for when that is gone.
///
/// Each time it goes to another control is a [`Landing`], and that alone says so: to the program, which hears of each, to
/// what is typed, which is for the control of one, and to what lasts as long as the focus stays. A control by the same name in
/// a region of a new generation is another. So is one that means something else by now, though the focus stays on it. What
/// lasts as long as the focus stays, as the [list of a select](crate::select) does, notes the landing that it began in, and
/// is over by itself with that: the focus tells nobody.
pub struct Focus<I> {
    on: Option<I>,
    landing: Landing,
    /// Which of its name it is, as the page said when it was last followed.
    which: Which<I>,
    /// Where it goes from the control that has it, should that go: as the page said in the last frame that had it.
    fallbacks: Vec<I>,
    /// Where it stood among the stops, for when it's gone.
    place: usize,
    /// The landing that the program last heard of.
    heard: Landing,
    /// What it last went to, by a person or the program, and from what.
    came: Option<(I, Left<I>)>,
    /// The layers that are open, each with what had the focus as it opened, and where that falls back to.
    layers: Vec<Layer<I>>,
    /// The region that it is in, where that [gives it back](native_interface::Page::give_back), and what had it before.
    lent: Option<(I, Left<I>)>,
    /// Whether the keyboard took it there, so that it's marked.
    is_marked: bool,
    /// Whether the last thing a person did was on the keyboard.
    is_by_keyboard: bool,
    /// Whether the window put it where it is, for want of any other place, and no person has met it there: as the window opened,
    /// or where a key would now press what it [fell to unseen](Self::falls_unseen). A browser has it on nothing then. So the first
    /// Tab only comes to that control, as does a key that would press it.
    is_put: bool,
    /// Whether it is to come into view: it has just gone somewhere that may be out of it, or was typed in there.
    is_due: bool,
    /// The landing that a frame has shown last.
    seen: Landing,
    /// Whether a person took it to its control in this frame, and whether that was by Tab.
    has_come: bool,
    is_tabbed: bool,
    /// Whether a press took it there that is still held, and whether one was let go in this frame, as a click.
    is_pressed: bool,
    is_clicked: bool,
    /// Whether a layer that opened in this frame took it there.
    has_opened: bool,
}

/// One stay of the focus on a control, from its coming to its going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Landing(u64);

/// How the focus was as an event came, for telling whether it landed elsewhere by that. Whoever goes through a frame's
/// events holds it, and no longer than they do.
pub struct Before {
    landing: Landing,
    /// Whether a person goes somewhere by the event, and not only presses something, by which the focus may fall elsewhere.
    is_going: bool,
    is_tab: bool,
}

impl Before {
    /// Takes in that a person goes somewhere by the event.
    pub fn goes(&mut self) {
        self.is_going = true;
    }
}

/// What had the focus as it went elsewhere, for giving it back.
#[derive(Clone)]
struct Left<I> {
    id: Option<I>,
    which: Which<I>,
    /// Where the focus goes from it, should it be gone, and where it stood among the stops.
    fallbacks: Vec<I>,
    place: usize,
    /// Whether the window had [put it there](Focus::is_put), and nobody had met it yet.
    is_put: bool,
}

/// A layer that is open, and what to give the focus back to as it closes.
struct Layer<I> {
    id: I,
    key: u64,
    opener: Left<I>,
}

impl<I> Default for Focus<I> {
    fn default() -> Self {
        Self {
            on: None,
            landing: Landing::default(),
            which: Which::default(),
            fallbacks: Vec::new(),
            place: 0,
            heard: Landing::default(),
            came: None,
            layers: Vec::new(),
            lent: None,
            is_marked: false,
            is_by_keyboard: false,
            is_put: false,
            is_due: false,
            seen: Landing::default(),
            has_come: false,
            is_tabbed: false,
            is_pressed: false,
            is_clicked: false,
            has_opened: false,
        }
    }
}

impl<I> Focus<I> {
    /// The control that has it.
    pub fn id(&self) -> Option<&I> {
        self.on.as_ref()
    }

    /// The landing that goes on.
    pub fn landing(&self) -> Landing {
        self.landing
    }

    /// The innermost of the layers that are open.
    pub fn layer(&self) -> Option<&I> {
        self.layers.last().map(|it| &it.id)
    }

    /// Whether its control is to come into view.
    pub fn is_due(&self) -> bool {
        self.is_due
    }

    /// Whether a person took it in this frame to where it is, to come into view there, and can't have seen it there yet.
    pub fn has_just_come(&self) -> bool {
        self.is_due && self.has_come
    }

    /// Whether a person knows where it is: a frame has shown it there, or they took it there themselves since.
    pub fn is_known(&self) -> bool {
        !self.is_put && self.seen == self.landing || self.has_come
    }

    /// Whether it has just fallen to where it is, or was sent there, and no frame has shown that yet. What a person presses
    /// is for the control that had it before. This isn't the opposite of [`is_known`](Self::is_known): where the
    /// [window put it](Self::is_put) a frame has shown it, and though a key presses nothing there yet, it scrolls the text.
    pub fn is_unshown(&self) -> bool {
        self.seen != self.landing && !self.has_come
    }

    /// Whether the window put it there, and nobody has met it yet.
    pub fn is_put(&self) -> bool {
        self.is_put
    }

    /// Whether Tab brought it in this frame.
    pub fn is_tabbed(&self) -> bool {
        self.is_tabbed
    }

    /// Whether the click that brought it ended in this frame.
    pub fn is_clicked(&self) -> bool {
        self.is_clicked
    }

    /// Whether it came in this frame with a layer that opened, and not back to where it was as one closed.
    pub fn has_opened(&self) -> bool {
        self.has_opened
    }

    /// Takes in that the pointer's button went up, and whether that was a click on what has the focus.
    pub fn let_go(&mut self, is_click: bool) {
        self.is_clicked = std::mem::take(&mut self.is_pressed) && is_click;
    }

    /// Takes in that a frame's events begin.
    pub fn start_frame(&mut self) {
        (self.has_come, self.is_tabbed, self.is_clicked) = (false, false, false);
        self.has_opened = false;
    }

    /// Takes in what a person does, whatever comes of it: whether they are on the keyboard, and get about by it. Gives how it
    /// was before, for when all that came of it is [over](Self::end_event).
    pub fn hear(&mut self, event: &Event) -> Before {
        let before = Before {
            landing: self.landing,
            is_going: false,
            is_tab: matches!(event, Event::Tab { .. }),
        };
        self.is_by_keyboard = match event {
            Event::Key(_) | Event::Tab { .. } | Event::Asked(..) | Event::AskedValue(..) => true,
            Event::Travel { by_key, .. } => *by_key,
            Event::Down { .. } => false,
            _ => self.is_by_keyboard,
        };
        if let Event::Key(press) = event {
            self.is_marked |= gets_about(press);
        }
        before
    }

    /// Takes in that a person writes in its control, which is a field: they see where that goes. A letter that a button has is
    /// typed into nothing.
    pub fn write_in(&mut self) {
        self.is_put = false;
    }

    /// Has its control come into view in the next frame that is shown, wherever that was scrolled to.
    pub fn bring(&mut self) {
        self.is_due = true;
    }

    /// Takes in that a frame has shown it.
    pub fn shown(&mut self) {
        self.is_due = false;
        self.is_put &= !self.is_marked;
        self.seen = self.landing;
    }
}

impl<I: Clone + PartialEq + Hash> Focus<I> {
    /// Whether a control is to be marked as the one with the keyboard.
    pub fn marks(&self, id: &I) -> bool {
        self.is_marked && self.id() == Some(id)
    }

    /// Goes where a person takes it, by the keyboard or not.
    pub fn go(&mut self, id: I, by_keyboard: bool) {
        self.is_pressed = !by_keyboard && self.id() != Some(&id);
        self.leave_for(&id);
        self.set(Some(id));
        self.is_put = false;
        self.is_marked = by_keyboard;
        self.is_due = by_keyboard;
        self.which = Which::default();
    }

    /// Notes that all that came of an event is over, by how it was before that. Says whether it landed elsewhere since.
    pub fn end_event(&mut self, before: &Before) -> bool {
        let has_landed = before.landing != self.landing;
        if has_landed {
            (self.has_come, self.is_tabbed) = (before.is_going, before.is_tab);
        }
        has_landed
    }

    /// Keeps the focus on what can have it, as the page is now: goes where a layer that opens or closes, or the program,
    /// sends it, and from a control that is gone or covered to its fallback. Says where it is if it has landed there since
    /// this was last asked, which the program is to hear of, and what it fell from by that.
    pub fn follow<C: Clone>(
        &mut self,
        page: &Used<'_, I, C>,
        asked: Vec<Effect<I>>,
    ) -> Option<(&I, Option<I>)> {
        self.follow_layers(page);
        for effect in asked {
            self.follow_effect(page, effect);
        }
        self.follow_lent(page);
        let from = self.fall_back(page);
        self.lend(page);
        let has_landed = std::mem::replace(&mut self.heard, self.landing) != self.landing;
        let on = self.on.as_ref().filter(|_| has_landed)?;
        Some((on, from))
    }

    fn follow_effect<C: Clone>(&mut self, page: &Used<'_, I, C>, effect: Effect<I>) {
        let (id, is_back) = match effect {
            Effect::Focus(id) => (id, false),
            Effect::Restore(id) => (id, true),
            Effect::Return { from, to } => {
                if self.id() == Some(&from) {
                    self.go_back(page, &from, to);
                }
                return;
            }
        };
        // As the DOM's `focus()`, it does nothing on what has the focus already, nor brings it into view. One
        // in a region of a new generation is another control by the same name.
        let has_it = self.id() == Some(&id) && page.has_regions_of(&self.which);
        if !has_it && page.place(&id).is_some() {
            self.leave_for(&id);
            // So this is another landing, though the name be the same.
            self.set(None);
            self.send(id, is_back);
        } else if has_it {
            self.is_put = false;
        }
    }

    /// Every change of the focus goes this way. Where it is already is no landing.
    fn set(&mut self, id: Option<I>) {
        if self.on != id {
            self.landing.0 += 1;
            self.is_put = false;
        }
        self.on = id;
    }

    /// What has the focus now, as it is left.
    fn left(&self) -> Left<I> {
        Left {
            id: self.on.clone(),
            which: self.which.clone(),
            fallbacks: self.fallbacks.clone(),
            place: self.place,
            is_put: self.is_put,
        }
    }

    /// Notes what has the focus as it goes to another control.
    fn leave_for(&mut self, id: &I) {
        if self.id() != Some(id) {
            self.came = Some((id.clone(), self.left()));
        }
    }

    /// Gives the focus back to the very control that had it, and leaves everything where it is scrolled: nobody moved it.
    /// Where that control is gone, [`fall_back`](Self::fall_back) finds where it goes, as from any that is gone.
    fn give_back<C: Clone>(&mut self, page: &Used<'_, I, C>, left: Left<I>) {
        let is_there = |id: &I| page.place(id).is_some() && page.has_regions_of(&left.which);
        if let Some(id) = left.id.filter(is_there) {
            self.send(id, true);
            // They have still not met it, so nothing marks it, and a key shows it before it presses it.
            self.is_put = left.is_put;
            self.is_marked &= !left.is_put;
        } else {
            self.set(None);
            self.fallbacks = left.fallbacks;
            self.place = left.place;
        }
    }

    /// Gives the focus back from the control that has it to what had it before, or else has it go `to` another.
    fn go_back<C: Clone>(&mut self, page: &Used<'_, I, C>, from: &I, to: I) {
        let came = self.came.take().filter(|(own, _)| own == from);
        let mut left = came.map_or_else(|| self.left(), |(_, left)| left);
        // Not to where it is, which it was asked to leave.
        left.id = left.id.filter(|own| own != from);
        let has_former = left.id.as_ref().is_some_and(|id| page.place(id).is_some());
        if has_former || page.place(&to).is_some() {
            left.fallbacks = vec![to];
            self.give_back(page, left);
        }
    }

    /// Moves the focus where the program or a layer sends it, which may be out of view. One that `is_back` is given back,
    /// and nobody moved it: it leaves everything where it was scrolled, as a browser does when it closes a dialog.
    fn send(&mut self, id: I, is_back: bool) {
        self.set(Some(id));
        self.is_marked = self.is_by_keyboard;
        self.is_due = !is_back;
        self.which = Which::default();
    }

    /// Takes the focus into each layer that has opened, and back out of each that has closed.
    fn follow_layers<C: Clone>(&mut self, page: &Used<'_, I, C>) {
        let kept = self.layers.iter().zip(page.layers());
        let kept = kept
            .take_while(|(layer, now)| layer.id == now.id && layer.key == now.key)
            .count();
        let mut closed = self.layers.split_off(kept).into_iter();
        let outermost = closed.next();
        let mut gives_back = outermost.map(|it| it.opener);
        for native_interface::Layer { id, key, first } in &page.layers()[kept..] {
            // A layer that takes another's place gives the focus back where that one would have.
            let opener = gives_back.take().unwrap_or_else(|| self.left());
            self.layers.push(Layer {
                id: id.clone(),
                key: *key,
                opener,
            });
            if let Some(first) = first.as_ref().and_then(|first| page.resolve(first)) {
                // What had the focus is another control, even of the same id: it is under the layer, or gone with another.
                self.set(None);
                self.send(first, false);
                self.has_opened = true;
            }
        }
        let is_lost = self.id().is_none_or(|id| page.place(id).is_none());
        if let Some(left) = gives_back.filter(|_| is_lost) {
            self.give_back(page, left);
        }
    }

    /// Gives the focus back from a region that has gone with it, where that [is to](native_interface::Page::give_back).
    fn follow_lent<C: Clone>(&mut self, page: &Used<'_, I, C>) {
        let is_lost = self.id().is_none_or(|id| page.place(id).is_none());
        let gone = self
            .lent
            .take_if(|(region, _)| is_lost && !page.is_giver(region));
        if let Some((_, left)) = gone {
            self.give_back(page, left);
        }
    }

    /// Notes what had the focus as it comes into a region that gives it back, and forgets that as it leaves.
    fn lend<C: Clone>(&mut self, page: &Used<'_, I, C>) {
        let region = self.id().and_then(|id| page.giver_of(id));
        let is_in = |(own, _): &(I, _)| Some(own) == region;
        if self.lent.as_ref().is_some_and(is_in) {
            return;
        }
        let came = self.came.as_ref().filter(|(to, _)| self.id() == Some(to));
        let before = came.map(|(_, left)| left.clone());
        self.lent = region.cloned().zip(before);
    }

    /// Whether nothing shows a person that a key now presses what the focus falls to, as from a button that they clicked and that
    /// is gone by that. It isn't so of three:
    ///
    /// - What takes [turns](native_interface::Page::alternate) with the control before, as the Pause that comes for a Play. To
    ///   press that is to go on with it.
    /// - What takes text: the caret shows there.
    /// - What is only read. A key presses nothing there.
    fn falls_unseen<C: Clone>(&self, page: &Used<'_, I, C>, to: Option<&I>) -> bool {
        let Some((to, control)) = to.and_then(|to| Some((to, page.find(to)?))) else {
            return false;
        };
        let is_next = self.id().is_some_and(|from| page.take_turns(from, to));
        !self.is_marked
            && !is_next
            && !control.kind.takes_text()
            && !matches!(control.kind, Kind::Inert)
    }

    /// Moves the focus from a control that is gone or covered to its fallback, else to the first control of the
    /// top layer, else to the one that now stands where it did; and notes where it would fall back to from here. On one that
    /// means something else by now it stays. Says what it fell from.
    fn fall_back<C: Clone>(&mut self, page: &Used<'_, I, C>) -> Option<I> {
        let mut from = None;
        let is_there = |id: &I| page.place(id).is_some() && page.has_regions_of(&self.which);
        if !self.id().is_some_and(is_there) {
            let fallbacks = self.fallbacks.iter().find_map(|id| page.resolve(id));
            let first = || {
                let top = self.layers.last()?;
                let mut layers = page.layers().iter();
                let top = layers.find(|it| it.id == top.id && it.key == top.key)?;
                page.resolve(top.first.as_ref()?)
            };
            let nearest = || page.stop(self.place.min(page.stops().saturating_sub(1)));
            let found = fallbacks.or_else(first).or_else(nearest);
            if found.is_some() {
                // Only a key goes looking for where the focus went: a tap that took its control away leaves the view.
                self.is_due = self.is_by_keyboard;
                self.is_marked = self.is_by_keyboard;
            }
            // Another control, even of the same id: its region is of a new generation then.
            from.clone_from(&self.on);
            let is_put = self.is_put
                || self.landing == Landing::default()
                || self.falls_unseen(page, found.as_ref());
            self.set(None);
            self.set(found);
            self.is_put = is_put;
        }
        let Some(focus) = &self.on else {
            return from;
        };
        if let Some(place) = page.place(focus) {
            self.place = place;
        }
        self.fallbacks = page
            .fallback
            .map(|fallback| fallback(focus))
            .unwrap_or_default();
        self.which = page.which(focus);
        from
    }
}

/// Whether a person who presses this uses the keyboard to get about, and has to see where the focus is. Escape and
/// what types a letter or is held with another key are for wherever it is.
pub fn gets_about(press: &Press) -> bool {
    let modifiers = press.modifiers;
    let is_held = modifiers.control || modifiers.alt || modifiers.meta;
    !is_held && !matches!(press.key, Key::Char(_) | Key::Escape)
}
