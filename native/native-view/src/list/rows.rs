//! How the rows of a list are shown: every step of it, in its one order.
//!
//! The idiom is the scroll view that owns its layout and asks for the rest, as `UITableView` asks its data source. What is
//! added is that a row has no height until its text is laid out, so what comes into view is found by rows that lie where the
//! wheel left them, and they are laid out again where that brings others.

use super::{Anchor, Lines, List, Look, Seen, Waiting, Went, divide};
use crate::Ui;
use native_interaction::Stroke;
use native_interface::node_id;
use native_surface::{Backend, Rect};
use std::hash::Hash;

/// Lays out the row with a name, and returns how high it is.
pub trait LayRow<K, T>: FnMut(&mut dyn Backend, &K, &mut T) -> f32 {}

impl<K, T, F: FnMut(&mut dyn Backend, &K, &mut T) -> f32> LayRow<K, T> for F {}

/// A list, and what lays out its rows.
pub type Laying<'a, K, T, L> = (&'a mut List<K, T>, L);

/// What shows itself in the rows of a [`List`], which [`show_rows`] asks as each comes due.
pub trait Rows<I: Clone + PartialEq + Hash> {
    /// What names a row.
    type Key: Clone + PartialEq + Hash;
    /// What a row is laid out as.
    type Laid: Lines;

    /// The list, and what lays out a row of it.
    fn parts(&mut self) -> Laying<'_, Self::Key, Self::Laid, impl LayRow<Self::Key, Self::Laid>>;

    /// Does what the pointer asks of the rows as they lay in the last frame, which is what the person saw, before the wheel or
    /// anything else has moved them. It may scroll the list.
    fn follow(&mut self, _: &mut Ui<'_, I>) {}

    /// Where a control in the rows is, which the focus has just gone to: that comes into view, by [`show_rows`].
    fn find(&mut self, _: &I) -> Option<Target<Self::Laid>> {
        None
    }

    /// What became of what the person saw that is no row, where that is to stay where it is and no row is. It is asked first of
    /// all.
    fn went(&mut self, _: &Ui<'_, I>, _: &Seen) -> Option<Went> {
        None
    }

    /// How high what scrolls with the rows is, over them and under them. Whoever shows the list paints it, by [`List::span`].
    fn lead(&self) -> (f32, f32) {
        (0.0, 0.0)
    }

    /// What under the rows waits for the person to answer it, which nothing moves away from them.
    fn waits(&self) -> Vec<Waiting> {
        Vec::new()
    }

    /// What scrolls with the rows, over them or under them, and where what has the focus is in that.
    fn around(&self) -> Around {
        Around::default()
    }

    /// What else is to come into view, such as what a tool asks for, and [whether the person asked for it](Wanted). It comes
    /// after the wheel. What the focus has gone to is none of it.
    fn wanted(&mut self, _: &mut Ui<'_, I>) -> Option<Wanted<Target<Self::Laid>>> {
        None
    }

    /// The row that has the focus, where rows can have it.
    fn focused(&self, _: &Ui<'_, I>) -> Option<Self::Key> {
        None
    }

    /// Where the part is that was [brought](List::bring_part) last, whether it has come into view or not.
    fn came(&self) -> Option<Target<Self::Laid>> {
        None
    }

    /// Where the rows show: in the `view`, beside the scroll bar's strip, unless this says otherwise. `whole` has both, and
    /// `has_bar` says whether a bar shows there.
    fn area(&self, view: Rect, _whole: Rect, _has_bar: bool) -> Rect {
        view
    }

    /// Paints and places the rows in view, inside of `area`.
    fn paint(&mut self, ui: &mut Ui<'_, I>, area: Rect);

    /// Tells an accessibility tool of the rows, by [`List::describe`]. It does nothing where whoever shows the list tells of
    /// them.
    fn describe(&mut self, tool: Listener<'_, '_, I>);
}

/// What is wanted in view, by whether the person asked for it in this frame. What they asked for shows however they scroll in
/// the same frame, and whatever else yields to them. What has come and is to be seen once is no such: a list is told to
/// [bring](List::bring) it, and keeps it until it has.
#[derive(Clone, Copy, Debug)]
pub enum Wanted<W> {
    /// They did: they went there, typed there, or a tool of theirs asks for it.
    Asked(W),
    /// It stood in view, and moved without them.
    Moved(W),
}

impl<W> Wanted<W> {
    /// What comes into view, where the person scrolls or doesn't.
    pub(crate) fn unless_scrolled(self, is_scrolled: bool) -> Option<W> {
        match self {
            Self::Asked(it) => Some(it),
            Self::Moved(it) => (!is_scrolled).then_some(it),
        }
    }
}

/// What scrolls with a list's rows and is no row, such as the controls painted in one that scrolls as one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    /// How high it is. As that changes, what has the focus in it is brought into view again, where it showed.
    pub height: f32,
    /// What of it has the focus, in each frame in which something has. It comes into view as the focus goes there, and as it
    /// moves where it showed, until the person scrolls away from it.
    pub focus: Option<Focused>,
}

/// Where what has the focus is, in what scrolls with a list's rows.
#[derive(Clone, Copy, Debug)]
pub enum Focused {
    /// A part of everything, by how far its top and bottom are from the top.
    Part(f32, f32),
    /// The rows as a whole, of which this much is to show.
    Rows(f32),
}

impl Focused {
    /// The same where the rows are, which `had` another height as it was placed.
    fn moved<K: Clone + PartialEq + Hash, T: Lines>(
        self,
        list: &List<K, T>,
        had: Option<f64>,
    ) -> Self {
        match self {
            Self::Part(top, bottom) => {
                let by = list.has_grown(top.into(), had) as f32;
                Self::Part(top + by, bottom + by)
            }
            own @ Self::Rows(_) => own,
        }
    }

    fn target<T>(self) -> Target<T> {
        match self {
            Self::Part(top, bottom) => Target::Part(top.into(), bottom.into()),
            Self::Rows(least) => Target::Rows(least),
        }
    }

    /// Where it is from the top of everything, with this much over the rows.
    fn edges(self, over: f32) -> (f32, f32) {
        match self {
            Self::Part(top, bottom) => (top, bottom),
            Self::Rows(least) => (over, over + least),
        }
    }
}

/// What is to come into view, with some space around it.
pub enum Target<T> {
    /// A row, or as much from its start as there is room for.
    Row(usize),
    /// The part of a row that this finds in what it is laid out as, by how far its top and bottom are from the row's.
    /// All of it where this finds none.
    In(usize, FindPart<T>),
    /// A part of everything, by how far its top and bottom are from the top: one over the rows or under them.
    Part(f64, f64),
    /// This much of the rows, where less of them shows.
    Rows(f32),
}

impl<T> Target<T> {
    /// The same where the rows are, which `had` another height as it was placed.
    fn moved<K: Clone + PartialEq + Hash, L: Lines>(
        self,
        list: &List<K, L>,
        had: Option<f64>,
    ) -> Self {
        match self {
            Self::Part(top, bottom) => {
                let by = list.has_grown(top, had);
                Self::Part(top + by, bottom + by)
            }
            own => own,
        }
    }
}

/// Finds where a part of a row is in what that is laid out as.
pub type FindPart<T> = Box<dyn FnOnce(&T) -> Option<(f32, f32)>>;

/// An accessibility tool, to be told of the rows of a list as they were shown. Only [`show_rows`] has one to give, once they
/// stand where they are painted.
pub struct Listener<'t, 'u, I>(pub(crate) &'t mut Ui<'u, I>);

/// Shows a list's rows in a place, with its scroll bar at the right: follows the pointer, the wheel, a finger, the bar, and the
/// keys that scroll the region it shows ([`Page::scrolls`](crate::Page::scrolls)), brings into view what is wanted,
/// paints, tells a tool, and measures a little of what is out of view.
pub fn show_rows<I: Clone + PartialEq + Hash, R: Rows<I>>(
    rows: &mut R,
    ui: &mut Ui<'_, I>,
    rect: Rect,
    look: &Look,
) {
    let had = rows.parts().0.rows_high();
    let (strokes, seen) = rows.parts().0.begin(ui, rect);
    if let Some(went) = rows.went(ui, &seen) {
        rows.parts().0.go_with(went);
    }
    let (lead, waits) = (rows.lead(), rows.waits());
    rows.parts().0.set_lead(ui, lead, waits, look);
    show(rows, ui, (rect, strokes), (look, Some(had)));
    let (list, mut lay) = rows.parts();
    if list.measure(ui.budget(), &mut lay) {
        ui.backend.wake();
    }
}

/// The same, for rows whose heights are all known. What stands under the rows was placed by whoever shows them where they `had`
/// this height, and is as far from their end now.
fn show<I: Clone + PartialEq + Hash, R: Rows<I>>(
    rows: &mut R,
    ui: &mut Ui<'_, I>,
    (rect, strokes): (Rect, Option<Vec<Stroke>>),
    (look, had): (&Look, Option<f64>),
) {
    let (view, track) = divide(rect);
    settle(rows, ui, view, look);
    let before = rows.parts().0.anchored();
    rows.follow(ui);
    let list = rows.parts().0;
    let is_free = list.scroll(ui, rect, strokes);
    list.note_scrolled(before);
    let is_scrolled = list.scrolled().is_some();
    let follows = list.is_followed();
    let Around { height, focus } = rows.around();
    let focus = focus.map(|it| it.moved(rows.parts().0, had));
    let has_gone = ui.has_gone();
    let list = rows.parts().0;
    let edges = focus.map(|it| it.edges(list.lead.0));
    let held = ui.focus().map(node_id).zip(edges);
    // What is under a press is where the person wants it, and what waits for them stays where they read it.
    let is_held = matches!(list.anchor, Anchor::Under { .. });
    let is_pressed = is_held && ui.pressing().is_on();
    let stays = std::mem::take(&mut list.stays) || is_held;
    let has_moved = list.kept.follow(height, held) && !stays;
    let gone = ui.focus().filter(|_| has_gone);
    let wanted = match gone.and_then(|id| rows.find(id)) {
        Some(found) => Some(Wanted::Asked(found)),
        None => rows.wanted(ui).or(match focus.map(Focused::target) {
            Some(own) if has_gone && !is_pressed => Some(Wanted::Asked(own)),
            Some(own) if has_moved => Some(Wanted::Moved(own)),
            _ => None,
        }),
    };
    let (part, focused) = (rows.came(), rows.focused(ui));
    let list = rows.parts().0;
    let part = part.map(|it| it.moved(list, had));
    let place = list.place_of_coming(part);
    let wanted = list
        .coming
        .choose(place, wanted, focused.as_ref(), (ui.landing(), is_scrolled));
    if list.coming.waits() && !list.is_held() {
        // They have just stopped.
        ui.backend.wake();
    }
    list.brought = 0.0;
    if let Some((wanted, has_come)) = wanted {
        // What is in view is told by where the wheel left it.
        settle(rows, ui, view, look);
        let from = rows.parts().0.offset;
        let (list, mut lay) = rows.parts();
        match wanted {
            Target::Row(row) => list.reveal(ui.budget(), row, &mut lay, |_| None),
            Target::In(row, find) => list.reveal(ui.budget(), row, &mut lay, find),
            Target::Part(top, bottom) => list.reveal_part((top, bottom)),
            Target::Rows(least) => list.reveal_rows(least),
        }
        drop(lay);
        // What came is new to the person where it stands now, though they asked for it by the same act that took the focus there.
        if ui.has_just_come() && !has_come {
            settle(rows, ui, view, look);
            let list = rows.parts().0;
            list.brought = list.offset - from;
        }
    }
    settle(rows, ui, view, look);
    let list = rows.parts().0;
    list.hold_what_waits(follows || list.anchor == Anchor::End);
    let by = list.scrolled().unwrap_or_default() as f32;
    let top = list.on_screen(0.0);
    list.kept.note(held, rect, (top, by), has_gone);
    if is_free {
        list.show_room(ui, rect);
    }
    let has_bar = list.has_bar();
    let area = rows.area(view, rect, has_bar);
    ui.within(area, |ui| rows.paint(ui, area));
    rows.parts().0.paint_bar(ui, track);
    rows.describe(Listener(ui));
}

fn settle<I: Clone + PartialEq + Hash, R: Rows<I>>(
    rows: &mut R,
    ui: &mut Ui<'_, I>,
    view: Rect,
    look: &Look,
) {
    let (list, mut lay) = rows.parts();
    list.settle(ui.budget(), view, look, &mut lay);
}

impl List<(), ()> {
    /// Shows all that scrolls as one row, this high, in a place with its scroll bar at the right. `focus` is where what
    /// has the focus is in it, from the top of it all, whether it has just gone there or not: it [comes into view](Around::focus) by
    /// itself. `came` is the part that was [brought](List::bring_part) last, and `went` says what became of what the person saw,
    /// before anything is shown. `paint` is given where that top is in the window; it may paint in all of the place, the bar's
    /// strip too.
    pub fn show_one<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        rect: Rect,
        look: &Look,
        (height, focus): (f32, Option<(f32, f32)>),
        (came, went): (
            Option<(f32, f32)>,
            impl FnOnce(&Ui<'_, I>, &Seen) -> Option<Went>,
        ),
        paint: impl FnOnce(&mut Ui<'_, I>, f32),
    ) {
        let (strokes, seen) = self.begin(ui, rect);
        if let Some(went) = went(ui, &seen) {
            self.go_with(went);
        }
        let is_same = |row: &super::Row<(), ()>| row.height.to_bits() == height.to_bits();
        if !self.rows.first().is_some_and(is_same) {
            self.replace(0..self.rows.len(), vec![((), height, (0.0, 0.0))], 0);
        }
        let mut one = One {
            list: self,
            height,
            focus,
            came,
            paint: Some(paint),
        };
        show(&mut one, ui, (rect, strokes), (look, None));
    }
}

/// The one row of a list that has no other.
struct One<'a, F> {
    list: &'a mut List<(), ()>,
    height: f32,
    focus: Option<(f32, f32)>,
    came: Option<(f32, f32)>,
    paint: Option<F>,
}

impl<I: Clone + PartialEq + Hash, F: FnOnce(&mut Ui<'_, I>, f32)> Rows<I> for One<'_, F> {
    type Key = ();
    type Laid = ();

    fn parts(&mut self) -> Laying<'_, (), (), impl LayRow<(), ()>> {
        let height = self.height;
        (self.list, move |_, (), ()| height)
    }

    fn around(&self) -> Around {
        Around {
            height: self.height,
            focus: self.focus.map(|(top, bottom)| Focused::Part(top, bottom)),
        }
    }

    fn came(&self) -> Option<Target<()>> {
        let (top, bottom) = self.came?;
        Some(Target::Part(top.into(), bottom.into()))
    }

    fn area(&self, _: Rect, whole: Rect, _: bool) -> Rect {
        whole
    }

    fn paint(&mut self, ui: &mut Ui<'_, I>, _: Rect) {
        if let Some(paint) = self.paint.take() {
            paint(ui, self.list.top(0));
        }
    }

    /// The controls that are painted in it are told of by the page.
    fn describe(&mut self, _: Listener<'_, '_, I>) {}
}
