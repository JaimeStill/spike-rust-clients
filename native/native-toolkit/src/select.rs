//! The list of a select, open over everything.
//!
//! [`Select`] owns which one is open, as a browser does: a program declares a [`Select`](native_controls::Kind::Select) and
//! hears only the command of the option that a person chose. The [focus](crate::focus) stays on the select, and a list is
//! open for one landing of it, so that whatever moves the focus closes the list, and none can be opened anywhere else, in
//! whatever order a frame's events come. An accessibility tool is told that the active option has the focus.
//!
//! A component says in each frame how the list of its select looks, as it says which hint a control has, and the frame's
//! end paints it over all that was shown: from inside a part that scrolls, and from inside a dialog, as well as from the
//! page. So nothing that is around the select cuts it off, and what lies under it gets neither a press nor the wheel.
//!
//! A press elsewhere closes the list and does what it does without one, since each press acts on what is under it. One on
//! the select itself only closes it. The list closes too where its select is gone, can't be used, is covered, or loses the
//! focus, and where the window loses it.

use crate::control::option_id;
use crate::focus::{Focus, Landing};
use crate::list::Look;
use crate::toolkit::{Drawn, Outcome, Part};
use crate::{Backend, Color, Control, Laid, List, Page, Painter, Point, Rect, Ui, node_id};
use native_controls::aria::{Action, Bounds, Node, NodeId, Role};
use native_controls::{Kind, Press, SelectOption, Selected, Selecting, opens, place_of};
use std::hash::Hash;
use std::rc::Rc;

/// The name of the list, of which one is open at most.
pub(crate) const LIST: &str = "options of a select";
/// The least height of the list, in points, where neither side of the select has room for more.
const LEAST: f32 = 40.0;

/// How the open list of a select looks.
pub struct Popup<I> {
    /// Where the select stands, which the list lies over or under.
    pub field: Rect,
    /// How wide the list is.
    pub width: f32,
    /// How far it stands from the select, and from the window's edges.
    pub gap: f32,
    /// What its options depend on. How wide those are is in it.
    pub look: Look,
    /// What it stands on.
    pub ground: Color,
    /// How wide its edge is, and in which color.
    pub edge: (f32, Color),
    /// Lays out and paints the options.
    pub painter: Box<dyn Painter<I, Laid = Laid>>,
}

impl<I> Popup<I> {
    /// How wide an option's words may be in a list as wide as this, with an edge like this: what its look has to say. The
    /// room of a scroll bar is kept free, so that no line breaks otherwise as one comes or goes.
    pub fn option_width(width: f32, edge: f32) -> f32 {
        let inside = Rect::new(0.0, 0.0, width, LEAST).inset(edge, edge);
        List::<usize, ()>::divide(inside).0.width()
    }
}

/// The list of a select, of which one is open at most.
///
/// It owns whether a list is open, where a person has come to in it, and where it was shown last. It derives which select the
/// list is of, and whether it is open still, from the [`Focus`]; and the options from the [`Page`]. It keeps the options as
/// they were laid out, how the list is scrolled, and, within a frame, how a component says that it looks.
pub(crate) struct Select<I> {
    list: Option<Open<I>>,
    popup: Option<Popup<I>>,
}

/// A list that was opened, and is open for as long as the focus stays.
struct Open<I> {
    landing: Landing,
    selecting: Selecting,
    /// The options as they were laid out last.
    laid: Vec<SelectOption<()>>,
    list: List<usize, Option<Rc<Laid>>>,
    /// Where the frame has shown it, and its options, if it has.
    drawn: Vec<Drawn<I>>,
    /// The name of the option that the pointer went down on. Where another stands there as it goes up, none is chosen.
    pressed: Option<String>,
    /// Whether the list lies over its select, which holds while that and the window stay as they are.
    side: Option<(Rect, Rect, bool)>,
    /// Whether the active option is to come into view: a person moved to it by a key.
    is_due: bool,
}

impl<I> Open<I> {
    /// Where the option is now that was at a place as the list was shown last, by its name: a person's press and a tool's
    /// ask mean the one they were shown and told of, and none where that is gone.
    fn now(&self, index: usize, names: &[&str]) -> Option<usize> {
        place_of(&self.laid.get(index)?.name, index, names)
    }
}

impl<I> Default for Select<I> {
    fn default() -> Self {
        Self {
            list: None,
            popup: None,
        }
    }
}

/// The names of a select's options, unless the control is no select.
fn names<C>(control: &Control<C>) -> Option<Vec<&str>> {
    match &control.kind {
        Kind::Select { options, .. } => Some(options.iter().map(|it| it.name.as_str()).collect()),
        _ => None,
    }
}

/// The same where the select can have a list: it can be used, and has options.
fn openable<C>(control: &Control<C>) -> Option<Vec<&str>> {
    let names = names(control)?;
    (control.refused.is_none() && !names.is_empty()).then_some(names)
}

impl<I: Clone + PartialEq + Hash> Select<I> {
    /// The list that is open, with its select.
    fn open<'a>(&'a self, focus: &'a Focus<I>) -> Option<(&'a I, &'a Open<I>)> {
        let list = self.list.as_ref();
        focus
            .id()
            .zip(list.filter(|it| it.landing == focus.landing()))
    }

    /// The same, to change.
    fn open_mut(&mut self, focus: &Focus<I>) -> Option<&mut Open<I>> {
        let list = self.list.as_mut();
        list.filter(|it| it.landing == focus.landing())
    }

    /// Whether a list is open.
    pub fn is_open(&self, focus: &Focus<I>) -> bool {
        self.open(focus).is_some()
    }

    /// Whether this select's is.
    pub fn is_open_on(&self, focus: &Focus<I>, id: &I) -> bool {
        self.open(focus).is_some_and(|(own, _)| own == id)
    }

    /// The option that is active in the open list, with its select. A tool is told that it has the focus.
    pub fn active<'a>(&'a self, focus: &'a Focus<I>) -> Option<(&'a I, usize)> {
        let (id, open) = self.open(focus)?;
        Some((id, open.selecting.active()?))
    }

    /// Where the open list and its options were shown last, the topmost last. They lie over all else that was.
    pub fn drawn<'a>(&'a self, focus: &'a Focus<I>) -> &'a [Drawn<I>] {
        self.open(focus).map_or(&[], |(_, open)| &open.drawn)
    }

    /// Says how the list of a select looks in this frame, where it is open.
    pub fn look(&mut self, focus: &Focus<I>, id: &I, popup: Popup<I>) {
        if self.is_open_on(focus, id) {
            self.popup = Some(popup);
        }
    }

    /// Forgets where the list was shown, as another frame shows it.
    pub fn start_showing(&mut self) {
        if let Some(open) = &mut self.list {
            open.drawn.clear();
        }
    }

    /// Closes the list where the frame had no place for its select: nobody would see what the keys do. Says whether it did.
    pub fn close_unseen(&mut self, focus: &Focus<I>) -> bool {
        let is_unseen = self
            .open(focus)
            .is_some_and(|(_, open)| open.drawn.is_empty());
        if is_unseen {
            self.close();
        }
        is_unseen
    }

    /// Closes the list. What is left of the frame's events finds what was under it.
    pub fn close(&mut self) {
        self.list = None;
    }

    /// Opens the list of the select that has the focus, by a press where one did, if it is [openable].
    fn begin<C>(&mut self, focus: &Focus<I>, control: &Control<C>, by: Option<(&Press, f64)>) {
        let Kind::Select { chosen, .. } = control.kind else {
            return;
        };
        let Some(names) = openable(control) else {
            return;
        };
        let (press, now) = by.unzip();
        self.list = Some(Open {
            landing: focus.landing(),
            selecting: Selecting::open(press, now.unwrap_or_default(), &names, chosen),
            laid: Vec::new(),
            list: List::new(LIST, false),
            drawn: Vec::new(),
            pressed: None,
            side: None,
            is_due: true,
        });
    }

    /// Closes the list and chooses the option at a place. Says the command for it, if it wasn't chosen already.
    fn choose<C: Clone>(&mut self, control: &Control<C>, index: Option<usize>) -> Option<C> {
        self.close();
        control.kind.pick(index?).cloned()
    }

    /// Chooses the active option of the list that is open, as Tab does before it goes on.
    pub fn choose_active<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        page: &Page<'_, I, C>,
    ) -> Option<C> {
        let (id, open) = self.open(focus)?;
        let active = open.selecting.active();
        let control = page.find(id)?;
        self.choose(&control, active)
    }

    /// Keeps the list to its select as the page is now: closes it where that can't have one any more, and else follows the
    /// options.
    pub fn follow<C: Clone>(&mut self, focus: &Focus<I>, page: &Page<'_, I, C>) {
        self.follow_by(focus, page, Selecting::follow);
    }

    /// Has one option active before the list is shown, where the active one has gone.
    pub fn settle<C: Clone>(&mut self, focus: &Focus<I>, page: &Page<'_, I, C>) {
        self.follow_by(focus, page, Selecting::settle);
    }

    fn follow_by<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        page: &Page<'_, I, C>,
        follow: impl Fn(&mut Selecting, &[&str]),
    ) {
        let Some((id, _)) = self.open(focus) else {
            return;
        };
        let control = page.find(id);
        let names = control.as_ref().and_then(openable);
        if let (Some(names), Some(open)) = (names, self.open_mut(focus)) {
            let before = open.selecting.active();
            follow(&mut open.selecting, &names);
            open.is_due |= open.selecting.active() != before;
        } else {
            self.close();
        }
    }

    /// What a press means to a select that has the focus, or `None` where it isn't the select's. The select comes into view
    /// where its list opens.
    pub fn press<C: Clone>(
        &mut self,
        focus: &mut Focus<I>,
        press: &Press,
        now: f64,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        let control = page.find(focus.id()?)?;
        let names = names(&control)?;
        let Some(open) = self.open_mut(focus) else {
            let first = Press {
                repeated: false,
                ..*press
            };
            if opens(press) {
                self.begin(focus, &control, Some((press, now)));
                // Part of it may be scrolled out of view. Where all of it is, the press never comes here.
                focus.bring();
            }
            // Held down, it means nothing else.
            return opens(&first).then_some(Outcome::Nothing);
        };
        let done = open.selecting.press(press, now, &names);
        open.is_due = true;
        let active = open.selecting.active();
        let command = match done {
            Selected::Stays => None,
            Selected::Chooses => self.choose(&control, active),
            Selected::Closes | Selected::Passes => {
                self.close();
                None
            }
        };
        let outcome = command.map_or(Outcome::Nothing, Outcome::Command);
        (done != Selected::Passes).then_some(outcome)
    }

    /// Takes in that the button went down, on this or on nothing. Says whether that is the open list's own.
    pub fn press_on(&mut self, focus: &Focus<I>, hit: Option<(&I, Part)>) -> bool {
        let own = hit.filter(|(id, _)| self.is_open_on(focus, id));
        let own = own.map(|(_, part)| part);
        match (self.open_mut(focus), own) {
            (Some(open), Some(Part::Option(index))) => {
                open.pressed = open.laid.get(index).map(|it| it.name.clone());
            }
            (Some(open), Some(Part::List)) => open.pressed = None,
            _ => self.close(),
        }
        own.is_some()
    }

    /// What the button that goes up on a select means, where it went down on the same part of it.
    pub fn release_on<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        (id, part): (&I, Part),
        control: &Control<C>,
    ) -> Option<C> {
        let is_open = self.is_open_on(focus, id);
        match part {
            Part::Whole if !is_open => {
                if focus.id() == Some(id) {
                    self.begin(focus, control, None);
                }
                None
            }
            Part::Option(index) if is_open => {
                let open = self.open_mut(focus)?;
                let pressed = open.pressed.take()?;
                // Another may have come to stand there since.
                let is_there = open.laid.get(index).is_some_and(|it| it.name == pressed);
                let now = open.now(index, &names(control)?).filter(|_| is_there)?;
                self.choose(control, Some(now))
            }
            _ => None,
        }
    }

    /// Makes the option at a place active, as the pointer passes over it.
    pub fn point_at<C: Clone>(&mut self, focus: &Focus<I>, at: Point, page: &Page<'_, I, C>) {
        let Some(Part::Option(index)) = hit(self.drawn(focus), at).map(|it| it.part) else {
            return;
        };
        let control = focus.id().and_then(|id| page.find(id));
        if let (Some(names), Some(open)) = (control.as_ref().and_then(names), self.open_mut(focus))
            && let Some(now) = open.now(index, &names)
        {
            open.selecting.go(now, &names);
        }
    }

    /// What an accessibility tool asks of a select or one of its options, or `None` where that isn't one's to do. The focus
    /// goes to a select whose list a tool opens.
    pub fn ask<C: Clone>(
        &mut self,
        focus: &mut Focus<I>,
        action: Action,
        node: NodeId,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        let id = page.named(node).filter(|id| !page.covers(id))?;
        let control = page.find(&id)?;
        let names = names(&control)?;
        if control.refused.is_some() {
            return (action != Action::Focus).then_some(Outcome::Nothing);
        }
        let index = (0..names.len()).find(|index| option_id(&id, *index) == node);
        let open = self.open(focus).filter(|(own, _)| **own == id);
        let is_open = open.is_some();
        let now = open
            .zip(index)
            .and_then(|((_, it), index)| it.now(index, &names));
        match (action, index) {
            (Action::Click, Some(_)) if is_open => {
                let command = now.and_then(|now| self.choose(&control, Some(now)));
                return Some(command.map_or(Outcome::Nothing, Outcome::Command));
            }
            (Action::Focus, Some(_)) if is_open => {
                if let (Some(open), Some(now)) = (self.open_mut(focus), now) {
                    open.selecting.go(now, &names);
                    open.is_due = true;
                }
            }
            (Action::Click, _) if is_open => self.close(),
            (Action::Collapse, _) => self.close(),
            (Action::Click | Action::Expand, _) if !is_open => {
                // Only what has the focus has an open list.
                focus.go(id.clone(), true);
                self.begin(focus, &control, None);
            }
            (Action::ScrollIntoView, _) => return None,
            _ => {}
        }
        Some(Outcome::Focus(id, true))
    }
}

/// What of these is drawn at a place, on top.
pub(crate) fn hit<I>(drawn: &[Drawn<I>], at: Point) -> Option<&Drawn<I>> {
    drawn.iter().rev().find(|it| it.shown.contains(at))
}

/// What an accessibility tool reads in a select: the list, first, and its options. While that is closed it holds the chosen
/// one alone, for the tools that learn from there what is chosen (AT-SPI has no other place for that).
pub(crate) fn told<I: PartialEq + Hash, C>(
    drawn: &[Drawn<I>],
    id: &I,
    control: &Control<C>,
    is_open: bool,
) -> Vec<(NodeId, Node)> {
    let Kind::Select { chosen, options } = &control.kind else {
        return Vec::new();
    };
    let bounds = |part: Part| {
        let own = drawn.iter().find(|it| it.id == *id && it.part == part);
        own.map(|it| Bounds::from(it.rect))
    };
    let mut list = Node::new(Role::Listbox);
    list.label = Some(control.name.clone());
    list.size = Some(options.len());
    list.bounds = bounds(Part::List);
    let mut told = Vec::new();
    for (index, option) in options.iter().enumerate() {
        let is_chosen = *chosen == Some(index);
        if !is_open && !is_chosen {
            continue;
        }
        let mut node = Node::new(Role::Option);
        node.label = Some(option.said());
        node.selected = Some(is_chosen);
        // Counted from 1, as ARIA counts. The size is the list's.
        node.position = Some(index + 1);
        node.disabled = control.refused.is_some();
        if !node.disabled {
            node.actions = vec![Action::Click, Action::Focus];
        }
        node.bounds = bounds(Part::Option(index));
        let own = option_id(id, index);
        list.children.push(own);
        told.push((own, node));
    }
    told.insert(0, (list_id(id), list));
    told
}

/// The accessibility node of a select's list.
fn list_id(id: &impl Hash) -> NodeId {
    node_id(&("options", node_id(id).0))
}

impl<I: Clone + PartialEq + Hash> Ui<'_, I> {
    /// Whether a select's list is open.
    pub fn is_open(&self, id: &I) -> bool {
        self.toolkit.select.is_open_on(&self.toolkit.focus, id)
    }

    /// The place of the active option in a select's open list: what a person has come to, and hasn't chosen yet.
    pub fn active_option(&self, id: &I) -> Option<usize> {
        let (own, active) = self.toolkit.active_option()?;
        (own == id).then_some(active)
    }

    /// Says how the list of a select looks, which shows over everything where it [is open](Self::is_open).
    pub fn options(&mut self, id: &I, popup: Popup<I>) {
        self.toolkit.select.look(&self.toolkit.focus, id, popup);
    }

    /// Shows what lies over all that was shown: the open list of a select, or else the hint that is due.
    pub(crate) fn show_over(&mut self) {
        let popup = self.toolkit.select.popup.take();
        let id = self.toolkit.select.open(&self.toolkit.focus);
        let id = id.map(|(id, _)| id.clone());
        let open = self.toolkit.select.list.take();
        let Some((id, mut open)) = id.zip(open) else {
            return self.show_hint();
        };
        self.toolkit.hints.clear();
        let options = self.control(&id).map(|it| it.kind);
        if let (Some(popup), Some(Kind::Select { options, .. })) = (popup, options) {
            self.show_options((&id, &mut open), &popup, options);
        }
        self.toolkit.select.list = Some(open);
    }

    fn show_options(
        &mut self,
        (id, open): (&I, &mut Open<I>),
        popup: &Popup<I>,
        options: Vec<SelectOption<()>>,
    ) {
        let list = &mut open.list;
        if open.laid != options {
            let estimate = popup.look.scale * 30.0;
            list.sync(options.len(), |index| index, estimate, |_| (0.0, 0.0));
            open.laid = options;
        }
        let painter = &*popup.painter;
        let mut lay = |backend: &mut dyn Backend, index: &usize, laid: &mut _| {
            let (own, height) = painter.lay(backend, *index);
            *laid = Some(own);
            height
        };
        let (thin, edge) = popup.edge;
        let (field, gap) = (popup.field, popup.gap);
        let window = self.window();
        let within = window.inset(gap, gap);
        let below = within.bottom - field.bottom - gap;
        let above = field.top - gap - within.top;
        // As much of it as either side has room for is measured, and no more is laid out than shows.
        // A select that is scrolled out of the window has it all.
        let most = below.max(above).max(LEAST).min(within.height());
        let view = Rect::new(0.0, 0.0, popup.look.width, most - 2.0 * thin);
        list.settle(self.budget(), view, &popup.look, &mut lay);
        let whole = list.height().min(view.height()) + 2.0 * thin;
        let side = open.side.filter(|it| (it.0, it.1) == (field, window));
        // Which side it is on doesn't change as the options do, under a person's pointer.
        let is_above = side.map_or(whole > below && above > below, |it| it.2);
        open.side = Some((field, window, is_above));
        let room = if is_above { above } else { below };
        let high = whole.min(room.max(LEAST)).min(within.height());
        let top = if is_above {
            field.top - gap - high
        } else {
            field.bottom + gap
        };
        let held = |at: f32, from: f32, to: f32| at.min(to).max(from).round();
        let place = Point::new(
            held(field.left, within.left, within.right - popup.width),
            held(top, within.top, within.bottom - high),
        );
        let rect = Rect::sized(place, popup.width, high.ceil());
        self.backend.fill(rect, 0.0, popup.ground);
        self.backend.edge(rect, 0.0, thin, edge);
        open.drawn.push(self.drawn_at(id, rect, Part::List));
        let inside = rect.inset(thin, thin);
        let (view, track) = List::<usize, ()>::divide(inside);
        list.settle(self.budget(), view, &popup.look, &mut lay);
        list.scroll(self, inside);
        if std::mem::take(&mut open.is_due)
            && let Some(active) = open.selecting.active()
        {
            list.settle(self.budget(), view, &popup.look, &mut lay);
            list.reveal(self.budget(), active, &mut lay, |_| None);
        }
        list.settle(self.budget(), view, &popup.look, &mut lay);
        // Where nothing scrolls, the options have the bar's room too.
        let right = if list.has_bar() {
            view.right
        } else {
            inside.right
        };
        self.within(Rect { right, ..view }, |ui| {
            for index in list.shown() {
                let row = &list.rows()[index];
                let at = Point::new(view.left, list.top(index));
                let rect = Rect::sized(at, right - view.left, row.height);
                open.drawn.push(ui.drawn_at(id, rect, Part::Option(index)));
                if let Some(laid) = &row.laid {
                    painter.paint(ui, index, rect, laid);
                }
            }
        });
        list.paint_bar(self, track);
        if list.measure(self.budget(), &mut lay) {
            self.backend.wake();
        }
    }
}
