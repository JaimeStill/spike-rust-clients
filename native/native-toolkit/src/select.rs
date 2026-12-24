//! The list of a select, open over everything.
//!
//! The toolkit owns which one is open, as a browser does and as it owns the focus: a program declares a
//! [`Select`](native_controls::Kind::Select) and hears only the command of the option that a person chose. The focus stays on
//! the select, and an accessibility tool is told that the active option has it.
//!
//! A component says in each frame how the list of its select looks, as it says which hint a control has, and the frame's
//! end paints it over all that was shown: from inside a part that scrolls, and from inside a dialog, as well as from the
//! page. So nothing that is around the select cuts it off, and what lies under it gets neither a press nor the wheel.
//!
//! A press elsewhere closes the list and does what it does without one, since each press acts on what is under it. One on
//! the select itself only closes it. The list closes too where its select is gone, can't be used, is covered, or loses the
//! focus, and where the window loses it.

use crate::control::option_id;
use crate::list::Look;
use crate::toolkit::{Drawn, Outcome, Part, Toolkit};
use crate::{Color, Control, Laid, List, Page, Painter, Point, Rect, Ui, node_id};
use native_controls::aria::{Action, Bounds, Node, NodeId, Role};
use native_controls::{Kind, Press, SelectOption, Selected, Selecting, opens};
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
    /// How wide an option is in a list as wide as this, with an edge like this: what its look has to say.
    pub fn option_width(width: f32, edge: f32) -> f32 {
        let inside = Rect::new(0.0, 0.0, width, LEAST).inset(edge, edge);
        List::<usize, ()>::divide(inside).0.width()
    }
}

/// The select whose list is open.
pub(crate) struct Open<I> {
    id: I,
    selecting: Selecting,
    /// The options as they were laid out last.
    laid: Vec<SelectOption<()>>,
    list: List<usize, Option<Rc<Laid>>>,
    /// The name of the option that the pointer went down on. Where another stands there as it goes up, none is chosen.
    pressed: Option<String>,
    /// Whether the list lies over its select, which holds while that and the window stay as they are.
    side: Option<(Rect, Rect, bool)>,
    /// Whether the active option is to come into view: a person moved to it by a key.
    is_due: bool,
    /// The last frame that showed it.
    frame: u64,
}

impl<I: PartialEq> Open<I> {
    /// Whether it is this one's list.
    pub(crate) fn is_of(&self, id: &I) -> bool {
        self.id == *id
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

impl<I: Clone + PartialEq + Hash> Toolkit<I> {
    /// Opens the list of a select that has the focus or is about to, by a press where one did, if it
    /// is [openable].
    fn open_select<C>(&mut self, id: &I, control: &Control<C>, by: Option<(&Press, f64)>) {
        let Kind::Select { chosen, .. } = control.kind else {
            return;
        };
        let Some(names) = openable(control) else {
            return;
        };
        let (press, now) = by.unzip();
        self.select = Some(Open {
            id: id.clone(),
            selecting: Selecting::open(press, now.unwrap_or_default(), &names, chosen),
            laid: Vec::new(),
            list: List::new(LIST, false),
            pressed: None,
            side: None,
            is_due: true,
            frame: 0,
        });
    }

    /// Closes the list where the frame had no place for its select: nobody would see what the keys do. Says whether it did.
    pub(crate) fn close_unseen(&mut self) -> bool {
        let is_unseen = |open: &mut Open<I>| open.frame != self.frame;
        self.select.take_if(is_unseen).is_some()
    }

    pub(crate) fn close_select(&mut self) {
        if let Some(open) = self.select.take() {
            // What is left of the frame's events finds what was under the list.
            self.drawn
                .retain(|it| it.id != open.id || !is_in_list(it.part));
        }
    }

    /// Closes the list and chooses the option at a place. Says the command for it, if it wasn't chosen already.
    fn choose<C: Clone>(&mut self, control: &Control<C>, index: Option<usize>) -> Option<C> {
        self.close_select();
        control.kind.pick(index?).cloned()
    }

    /// Chooses the active option of the list that is open, as Tab does before it goes on.
    pub(crate) fn choose_active<C: Clone>(&mut self, page: &Page<'_, I, C>) -> Option<C> {
        let open = self.select.as_ref()?;
        let active = open.selecting.active();
        let control = page.find(&open.id)?;
        self.choose(&control, active)
    }

    /// Keeps the list to its select as the page is now: closes it where that can't have one any more, and else follows the
    /// options.
    pub(crate) fn keep_select<C: Clone>(&mut self, page: &Page<'_, I, C>) {
        let Some(open) = &mut self.select else {
            return;
        };
        let control = page.find(&open.id);
        let names = control.as_ref().and_then(openable);
        let has_focus = self.focus.as_ref() == Some(&open.id);
        match names.filter(|_| has_focus) {
            Some(names) => {
                let before = open.selecting.active();
                open.selecting.follow(&names);
                open.is_due |= open.selecting.active() != before;
            }
            None => self.close_select(),
        }
    }

    /// What a press means to a select that has the focus, or `None` where it isn't the select's.
    pub(crate) fn press_select<C: Clone>(
        &mut self,
        press: &Press,
        now: f64,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        let id = self.focus.clone()?;
        let control = page.find(&id)?;
        let names = names(&control)?;
        let Some(open) = &mut self.select else {
            let first = Press {
                repeated: false,
                ..*press
            };
            if opens(press) {
                self.open_select(&id, &control, Some((press, now)));
                // Part of it may be scrolled out of view. Where all of it is, the press never comes here.
                self.has_gone = true;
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
                self.close_select();
                None
            }
        };
        let outcome = command.map_or(Outcome::Nothing, Outcome::Command);
        (done != Selected::Passes).then_some(outcome)
    }

    /// Takes in that the button went down, on this or on nothing. Says whether that is the open list's own.
    pub(crate) fn press_on_list(&mut self, hit: Option<(&I, Part)>) -> bool {
        let Some(open) = &mut self.select else {
            return false;
        };
        let own = hit.filter(|(id, _)| **id == open.id).map(|(_, part)| part);
        match own {
            Some(Part::Option(index)) => {
                open.pressed = open.laid.get(index).map(|it| it.name.clone());
            }
            Some(Part::List) => open.pressed = None,
            _ => self.close_select(),
        }
        own.is_some()
    }

    /// What the button that goes up on a select means, where it went down on the same part of it.
    pub(crate) fn release_on_select<C: Clone>(
        &mut self,
        id: &I,
        part: Part,
        control: &Control<C>,
    ) -> Option<C> {
        match (&mut self.select, part) {
            (None, Part::Whole) => {
                self.open_select(id, control, None);
                None
            }
            (Some(open), Part::Option(index)) => {
                let pressed = open.pressed.take()?;
                let is_there = open.laid.get(index).is_some_and(|it| it.name == pressed);
                let names = names(control)?;
                let now = names.iter().position(|name| *name == pressed);
                if !is_there {
                    return None;
                }
                self.choose(control, now)
            }
            _ => None,
        }
    }

    /// Makes the option at a place active, as the pointer passes over it.
    pub(crate) fn point_at_option(&mut self, at: Point) {
        let on = self.hit(at).map(|hit| (hit.id.clone(), hit.part));
        if let (Some(open), Some((id, Part::Option(index)))) = (&mut self.select, on)
            && id == open.id
        {
            let names: Vec<&str> = open.laid.iter().map(|it| it.name.as_str()).collect();
            open.selecting.go(index, &names);
        }
    }

    /// What an accessibility tool asks of a select or one of its options, or `None` where that isn't one's to do.
    pub(crate) fn ask_select<C: Clone>(
        &mut self,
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
        let is_open = self.select.as_ref().is_some_and(|open| open.id == id);
        match (action, index) {
            (Action::Click, Some(_)) if is_open => {
                let command = self.choose(&control, index);
                return Some(command.map_or(Outcome::Nothing, Outcome::Command));
            }
            (Action::Focus, Some(index)) if is_open => {
                if let Some(open) = &mut self.select {
                    open.selecting.go(index, &names);
                    open.is_due = true;
                }
            }
            (Action::Click, _) if is_open => self.close_select(),
            (Action::Collapse, _) => self.close_select(),
            (Action::Click | Action::Expand, _) if !is_open => {
                self.open_select(&id, &control, None);
            }
            (Action::ScrollIntoView, _) => return None,
            _ => {}
        }
        Some(Outcome::Focus(id, true))
    }

    /// Whether something is of the list that is open, and which list a press or the wheel there is for then.
    pub(crate) fn list_at(&self, hit: &Drawn<I>) -> Option<&'static str> {
        let open = self.select.as_ref()?;
        (hit.id == open.id && is_in_list(hit.part)).then_some(LIST)
    }

    /// The option that a tool is told has the focus.
    pub(crate) fn active_option(&self) -> Option<(&I, usize)> {
        let open = self.select.as_ref()?;
        Some((&open.id, open.selecting.active()?))
    }
}

fn is_in_list(part: Part) -> bool {
    matches!(part, Part::List | Part::Option(_))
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
        let open = self.toolkit.select.as_ref();
        open.is_some_and(|open| open.id == *id)
    }

    /// The place of the active option in a select's open list: what a person has come to, and hasn't chosen yet.
    pub fn active_option(&self, id: &I) -> Option<usize> {
        let (own, active) = self.toolkit.active_option()?;
        (own == id).then_some(active)
    }

    /// Says how the list of a select looks, which shows over everything where it [is open](Self::is_open).
    pub fn options(&mut self, id: &I, popup: Popup<I>) {
        if self.is_open(id) {
            self.toolkit.popup = Some(popup);
        }
    }

    /// Shows what lies over all that was shown: the open list of a select, or else the hint that is due.
    pub(crate) fn show_over(&mut self) {
        let popup = self.toolkit.popup.take();
        let Some(mut open) = self.toolkit.select.take() else {
            return self.show_hint();
        };
        self.toolkit.hints.clear();
        let options = self.control(&open.id).map(|it| it.kind);
        if let (Some(popup), Some(Kind::Select { options, .. })) = (popup, options) {
            self.show_options(&mut open, &popup, options);
            open.frame = self.toolkit.frame;
        }
        self.toolkit.select = Some(open);
    }

    fn show_options(
        &mut self,
        open: &mut Open<I>,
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
        let mut lay = |backend: &mut dyn crate::Backend, index: &usize, laid: &mut _| {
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
        self.draw(&open.id, rect, Part::List, false);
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
        self.within(view, |ui| {
            for index in list.shown() {
                let row = &list.rows()[index];
                let at = Point::new(view.left, list.top(index));
                let rect = Rect::sized(at, view.width(), row.height);
                ui.place_option(&open.id, index, rect);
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
