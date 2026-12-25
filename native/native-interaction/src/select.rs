//! The list of a select, open over everything.
//!
//! [`Select`] owns which one is open, as a browser does: a program declares a [`Select`](native_interface::Kind::Select) and
//! hears only the command of the option that a person chose. The [focus](crate::focus) stays on the select, and a list is
//! open for one landing of it, so that whatever moves the focus closes the list, and none can be opened anywhere else, in
//! whatever order a frame's events come. An accessibility tool is told that the active option has the focus.
//!
//! It lies over all that was shown, wherever its select is: in a part that scrolls, in a dialog, or on the page. So what
//! lies under it gets neither a press nor the wheel. How it looks, how far it is scrolled and where it lies are for whoever
//! shows it, who hands back where it and its options came to stand.
//!
//! A press elsewhere closes the list and does what it does without one, since each press acts on what is under it. One on
//! the select itself only closes it. The list closes too where its select is gone, can't be used, is covered, or loses the
//! focus, and where the window loses it.

use super::focus::{Focus, Landing};
use super::lent::Opened;
use super::outcome::Outcome;
use super::places::{Part, Places};
use crate::Used;
use native_interface::aria::{Action, Bounds, Node, NodeId, Role};
use native_interface::{
    Control, Kind, Press, Selected, Selecting, node_id, opens, option_id, place_of,
};
use native_surface::Point;
use std::hash::Hash;

/// The name of the list, of which one is open at most.
pub const LIST: &str = "options of a select";

/// The list of a select, of which one is open at most.
///
/// It owns whether a list is open, where a person has come to in it, and where it was shown last. It derives which select the
/// list is of, and whether it is open still, from the [`Focus`], which it asks and never moves: what an event means for that
/// it [says](Outcome). It derives the options from the [page](Used). It keeps their names as they were shown.
pub struct Select<I> {
    list: Option<Open<I>>,
    /// How many were opened.
    opened: u64,
}

/// A list that was opened, and is open for as long as the focus stays.
struct Open<I> {
    landing: Landing,
    /// Which opening this is, for whoever shows it to tell it from the one before.
    opening: u64,
    selecting: Selecting,
    /// The names of the options as they were shown last.
    names: Vec<String>,
    /// Where the last frame has shown it, and its options, if it has.
    places: Places<I>,
    /// The name of the option that the pointer went down on. Where another stands there as it goes up, none is chosen.
    pressed: Option<String>,
    /// Why the active option is to come into view, where it is.
    due: Option<Due>,
}

/// Why the active option of an open list is to come into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// The person opened the list, or moved in it.
    Asked,
    /// The options changed around it, and it stands elsewhere among them.
    Moved,
}

/// What came of the button that went up on a select.
pub(crate) enum Released<C> {
    /// Nothing that is asked for.
    Nothing,
    /// An option was chosen, which closed the list. It has no command where it was chosen before.
    Chose(Option<C>),
}

impl<I> Open<I> {
    /// Where the option is now that was at a place as the list was shown last, by its name: a person's press and a tool's
    /// ask mean the one they were shown and told of, and none where that is gone.
    fn now(&self, index: usize, names: &[&str]) -> Option<usize> {
        place_of(self.names.get(index)?, index, names)
    }
}

impl<I> Default for Select<I> {
    fn default() -> Self {
        Self {
            list: None,
            opened: 0,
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
    pub fn places<'a>(&'a self, focus: &'a Focus<I>) -> Option<&'a Places<I>> {
        self.open(focus).map(|(_, open)| &open.places)
    }

    /// The list that is open, as it is to be shown, with the options that its `control` has.
    pub fn opened<'a>(
        &'a self,
        focus: &'a Focus<I>,
        control: impl FnOnce(&I) -> Option<&'a Control<()>>,
    ) -> Option<Opened<'a, I>> {
        let (id, open) = self.open(focus)?;
        let Kind::Select { options, .. } = &control(id)?.kind else {
            return None;
        };
        Some(Opened {
            id,
            opening: open.opening,
            options,
            active: open.selecting.active(),
            due: open.due,
        })
    }

    /// Takes in where a frame has shown the list, by its select as that was then. Closes it where the frame had no place for
    /// it: nobody would see what the keys do. Says whether it did.
    pub fn shown(
        &mut self,
        focus: &Focus<I>,
        places: Places<I>,
        control: Option<&Control<()>>,
    ) -> bool {
        let Some(open) = self.open_mut(focus) else {
            return false;
        };
        if places.is_empty() {
            self.close();
            return true;
        }
        let names = control.and_then(names).unwrap_or_default();
        if open.names != names {
            open.names = names.into_iter().map(str::to_owned).collect();
        }
        (open.places, open.due) = (places, None);
        false
    }

    /// Closes the list. What is left of the frame's events finds what was under it.
    pub fn close(&mut self) {
        self.list = None;
    }

    /// Opens the list of the select that has the focus now, for a tool.
    pub fn open_here<C: Clone>(&mut self, focus: &Focus<I>, page: &Used<'_, I, C>) {
        if let Some(control) = focus.id().and_then(|id| page.find(id)) {
            self.begin(focus, &control, None);
        }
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
        self.opened += 1;
        self.list = Some(Open {
            landing: focus.landing(),
            opening: self.opened,
            selecting: Selecting::open(press, now.unwrap_or_default(), &names, chosen),
            names: Vec::new(),
            places: Places::default(),
            pressed: None,
            due: Some(Due::Asked),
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
        page: &Used<'_, I, C>,
    ) -> Option<C> {
        let (id, open) = self.open(focus)?;
        let active = open.selecting.active();
        let control = page.find(id)?;
        self.choose(&control, active)
    }

    /// Keeps the list to its select as the page is now: closes it where that can't have one any more, and else follows the
    /// options.
    pub fn follow<C: Clone>(&mut self, focus: &Focus<I>, page: &Used<'_, I, C>) {
        self.follow_by(focus, page, Selecting::follow);
    }

    /// Has one option active before the list is shown, where the active one has gone.
    pub fn settle<C: Clone>(&mut self, focus: &Focus<I>, page: &Used<'_, I, C>) {
        self.follow_by(focus, page, Selecting::settle);
    }

    fn follow_by<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        page: &Used<'_, I, C>,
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
            if open.selecting.active() != before {
                open.due = open.due.or(Some(Due::Moved));
            }
        } else {
            self.close();
        }
    }

    /// What a press means to a select that has the focus, or `None` where it isn't the select's. The select comes into view
    /// where its list opens.
    pub fn press<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        press: &Press,
        now: f64,
        page: &Used<'_, I, C>,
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
                return Some(Outcome::Reveal);
            }
            // Held down, it means nothing else.
            return opens(&first).then_some(Outcome::Nothing);
        };
        let done = open.selecting.press(press, now, &names);
        open.due = Some(Due::Asked);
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
                open.pressed = open.names.get(index).cloned();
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
    ) -> Released<C> {
        let is_open = self.is_open_on(focus, id);
        match part {
            Part::Whole if !is_open && focus.id() == Some(id) => self.begin(focus, control, None),
            Part::Option(index) if is_open => {
                if let Some(now) = self.released_on(focus, index, control) {
                    return Released::Chose(self.choose(control, Some(now)));
                }
            }
            _ => {}
        }
        Released::Nothing
    }

    /// Where the option is now on which the button went down and up, by its place as the list was shown.
    fn released_on<C>(
        &mut self,
        focus: &Focus<I>,
        index: usize,
        control: &Control<C>,
    ) -> Option<usize> {
        let open = self.open_mut(focus)?;
        let pressed = open.pressed.take()?;
        // Another may have come to stand there since.
        let is_there = open.names.get(index) == Some(&pressed);
        open.now(index, &names(control)?).filter(|_| is_there)
    }

    /// Makes the option at a place active, as the pointer passes over it.
    pub fn point_at<C: Clone>(&mut self, focus: &Focus<I>, at: Point, page: &Used<'_, I, C>) {
        let Some(Part::Option(index)) = self.places(focus).and_then(|it| Some(it.hit(at)?.part))
        else {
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
        focus: &Focus<I>,
        action: Action,
        node: NodeId,
        page: &Used<'_, I, C>,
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
                    open.due = Some(Due::Asked);
                }
            }
            (Action::Click, _) if is_open => self.close(),
            (Action::Collapse, _) => self.close(),
            (Action::Click | Action::Expand, _) if !is_open => {
                // Only what has the focus has an open list.
                return Some(Outcome::Open(id));
            }
            (Action::ScrollIntoView, _) => return None,
            _ => {}
        }
        Some(Outcome::Focus(id, true))
    }

    /// What an accessibility tool reads in a select: the list, first, and its options. While that is closed it holds the chosen
    /// one alone, for the tools that learn from there what is chosen (AT-SPI has no other place for that).
    pub fn told<C>(&self, focus: &Focus<I>, id: &I, control: &Control<C>) -> Vec<(NodeId, Node)> {
        let Kind::Select { chosen, options } = &control.kind else {
            return Vec::new();
        };
        let open = self.places(focus).filter(|_| self.is_open_on(focus, id));
        let bounds = |part: Part| open.and_then(|it| it.of(id, part)).map(Bounds::from);
        let mut list = Node::new(Role::Listbox);
        list.label = Some(control.name.clone());
        list.size = Some(options.len());
        list.bounds = bounds(Part::List);
        let mut told = Vec::new();
        for (index, option) in options.iter().enumerate() {
            let is_chosen = *chosen == Some(index);
            if open.is_none() && !is_chosen {
                continue;
            }
            let mut node = Node::new(Role::Option);
            node.label = Some(option.said().into());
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
}

/// The accessibility node of a select's list.
fn list_id(id: &impl Hash) -> NodeId {
    node_id(&("options", node_id(id).0))
}
