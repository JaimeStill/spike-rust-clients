//! The list of a select or a menu, open over everything.
//!
//! [`Select`] owns which one is open, as a browser does: a program declares a [`Select`](native_interface::Kind::Select) and
//! hears only the command of the option that a person chose. The [focus](crate::focus) stays on the select, and a list is
//! open for one landing of it, so that whatever moves the focus closes the list, and none can be opened anywhere else, in
//! whatever order a frame's events come. An accessibility tool is told that the active option has the focus.
//!
//! A [menu](native_interface::Kind::Menu)'s list is the same one, of actions: what is said here of a select holds of the button
//! that opens it. Nothing in it is chosen, a tool is told of it only while it is open, and an action that can't be done
//! now stays in it, says why, and leaves it open.
//!
//! It lies over all that was shown, wherever its select is: in a part that scrolls, in a dialog, or on the page. So what
//! lies under it gets neither a press nor the wheel. How it looks, how far it is scrolled and where it lies are for whoever
//! shows it, who hands back where it and its options came to stand.
//!
//! An open list stands as it was when it opened, as a system's does: what comes meanwhile shows at the next opening, and what
//! goes can't be chosen, and is [said to be gone](Offer::is_gone). So nothing moves under a pointer, and each press means the
//! option that a person sees there. What it does is asked of the page as it is by then.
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
    Control, Kind, Press, SelectOption, Selected, Selecting, node_id, option_id,
};
use native_surface::Point;
use std::collections::HashSet;
use std::hash::Hash;

/// The name of the list, of which one is open at most.
pub const LIST: &str = "open list";

/// What is said of an option that is gone, on the screen and to a tool.
pub const GONE: &str = "Gone";

/// The list of a select, of which one is open at most.
///
/// It owns whether a list is open, how it stood as it opened, where a person has come to in it, and where it was shown last. It derives which select the
/// list is of, and whether it is open still, from the [`Focus`], which it asks and never moves: what an event means for that
/// it [says](Outcome). It derives from the [page](Used) which of the options are gone, and what one of them does.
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
    /// The options as it opened, and which of them was chosen.
    offers: Vec<Offer>,
    chosen: Option<usize>,
    /// Where the last frame has shown it, and its options, if it has.
    places: Places<I>,
    /// The option that the pointer went down on.
    pressed: Option<usize>,
    /// Whether the active option is to come into view: the person opened the list, or moved in it.
    is_due: bool,
}

/// An option of an open list, as it was when that opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// The option.
    pub option: SelectOption<()>,
    /// Whether it is no option of the select any more, and so can't be chosen.
    pub is_gone: bool,
}

/// What came of the button that went up on a select.
pub(crate) enum Released<C> {
    /// Nothing that is asked for.
    Nothing,
    /// An option was chosen, which closed the list. It has no command where it was chosen before.
    Chose(Option<C>),
}

impl<I> Open<I> {
    /// Where the option of the list is among those that the select has now, and `None` where it has gone.
    fn now<C>(&self, index: usize, control: &Control<C>) -> Option<usize> {
        let id = self.offers.get(index)?.option.id();
        let (options, _) = control.kind.opens()?;
        if options.get(index).is_some_and(|it| it.id() == id) {
            return Some(index);
        }
        options.iter().position(|it| it.id() == id)
    }

    fn names(&self) -> Vec<&str> {
        let offers = self.offers.iter();
        offers.map(|it| it.option.name.as_str()).collect()
    }

    /// Does something to where the person is in it, by its names.
    fn select<T>(&mut self, act: impl FnOnce(&mut Selecting, &[&str]) -> T) -> T {
        let mut selecting = std::mem::take(&mut self.selecting);
        let done = act(&mut selecting, &self.names());
        self.selecting = selecting;
        done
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

/// The options of a select or a menu that can have a list, and the one that is chosen: it can be used, and has options.
fn openable<C>(control: &Control<C>) -> Option<(&[SelectOption<C>], Option<usize>)> {
    let list = control
        .kind
        .opens()
        .filter(|(options, _)| !options.is_empty());
    list.filter(|_| control.refused.is_none())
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

    /// The list that is open, as it is to be shown.
    pub fn opened<'a>(&'a self, focus: &'a Focus<I>) -> Option<Opened<'a, I>> {
        let (id, open) = self.open(focus)?;
        Some(Opened {
            id,
            opening: open.opening,
            offers: &open.offers,
            chosen: open.chosen,
            active: open.selecting.active(),
            is_due: open.is_due,
        })
    }

    /// Takes in where a frame has shown the list. Closes it where the frame had no place for it: nobody would see what the keys
    /// do. Says whether it did.
    pub fn shown(&mut self, focus: &Focus<I>, places: Places<I>) -> bool {
        let Some(open) = self.open_mut(focus) else {
            return false;
        };
        if places.is_empty() {
            self.close();
            return true;
        }
        (open.places, open.is_due) = (places, false);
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
        let Some((options, chosen)) = openable(control) else {
            return;
        };
        let (press, now) = by.unzip();
        self.opened += 1;
        let names: Vec<_> = options.iter().map(|it| it.name.as_str()).collect();
        let offers = options.iter().map(|it| Offer {
            option: it.without_command(),
            is_gone: false,
        });
        let selecting = if matches!(control.kind, Kind::Menu { .. }) {
            Selecting::open_menu(press, &names)
        } else {
            Selecting::open(press, now.unwrap_or_default(), &names, chosen)
        };
        self.list = Some(Open {
            landing: focus.landing(),
            opening: self.opened,
            selecting,
            offers: offers.collect(),
            chosen,
            places: Places::default(),
            pressed: None,
            is_due: true,
        });
    }

    /// Chooses the option at a place of the open list, by the select as it is now, and closes the list. One that is gone chooses
    /// nothing, nor one that says why it can't be chosen or can't be by now, and the list stays. Says the command for it, if it wasn't chosen already.
    fn choose<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        control: &Control<C>,
        index: Option<usize>,
    ) -> Option<C> {
        let (_, open) = self.open(focus)?;
        let now = open.now(index?, control)?;
        let refused =
            |option: Option<&SelectOption<_>>| option.is_some_and(|it| it.refused.is_some());
        let is_said = open.offers[index?].option.refused.is_some();
        if is_said || refused(control.kind.opens()?.0.get(now)) {
            return None;
        }
        self.close();
        control.kind.pick(now).cloned()
    }

    /// Chooses the active option of the list that is open, as Tab does before it goes on. In a menu it only goes on.
    pub fn choose_active<C: Clone>(
        &mut self,
        focus: &Focus<I>,
        page: &Used<'_, I, C>,
    ) -> Option<C> {
        let (id, open) = self.open(focus)?;
        if !open.selecting.tab_chooses() {
            return None;
        }
        let active = open.selecting.active();
        let control = page.find(id)?;
        self.choose(focus, &control, active)
    }

    /// Closes the list where its select can't have one any more.
    pub fn follow<C: Clone>(&mut self, focus: &Focus<I>, page: &Used<'_, I, C>) {
        let Some((id, _)) = self.open(focus) else {
            return;
        };
        let control = page.find(id);
        if control.as_ref().and_then(openable).is_none() {
            self.close();
        }
    }

    /// Takes in which options of the list are gone, before it is shown. The list stands as it opened all the same.
    pub fn settle<C: Clone>(&mut self, focus: &Focus<I>, page: &Used<'_, I, C>) {
        self.follow(focus, page);
        let control = focus.id().and_then(|id| page.find(id));
        let now = control.as_ref().and_then(openable);
        let (Some((options, _)), Some(open)) = (now, self.open_mut(focus)) else {
            return;
        };
        let there: HashSet<NodeId> = options.iter().map(SelectOption::id).collect();
        for offer in &mut open.offers {
            offer.is_gone = !there.contains(&offer.option.id());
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
        control.kind.opens()?;
        let Some(open) = self.open_mut(focus) else {
            let first = Press {
                repeated: false,
                ..*press
            };
            if control.kind.opened_by(press) {
                self.begin(focus, &control, Some((press, now)));
                // Part of it may be scrolled out of view. Where all of it is, the press never comes here.
                return Some(Outcome::Reveal);
            }
            // Held down, it means nothing else.
            return control.kind.opened_by(&first).then_some(Outcome::Nothing);
        };
        let done = open.select(|it, names| it.press(press, now, names));
        open.is_due = true;
        let active = open.selecting.active();
        let command = match done {
            Selected::Stays => None,
            Selected::Chooses => self.choose(focus, &control, active),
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
                open.pressed = Some(index);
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
                let pressed = self.open_mut(focus).and_then(|it| it.pressed.take());
                let is_there = pressed == Some(index)
                    && self
                        .open(focus)
                        .is_some_and(|(_, it)| it.now(index, control).is_some());
                if is_there {
                    return Released::Chose(self.choose(focus, control, pressed));
                }
            }
            _ => {}
        }
        Released::Nothing
    }

    /// Makes the option at a place active, as the pointer passes over it.
    pub fn point_at(&mut self, focus: &Focus<I>, at: Point) {
        let hit = self.places(focus).and_then(|it| Some(it.hit(at)?.part));
        if let (Some(Part::Option(index)), Some(open)) = (hit, self.open_mut(focus)) {
            open.select(|it, names| it.go(index, names));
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
        let (options, _) = control.kind.opens()?;
        if control.refused.is_some() {
            return (action != Action::Focus).then_some(Outcome::Nothing);
        }
        let open = self.open(focus).filter(|(own, _)| **own == id);
        let is_open = open.is_some();
        let count = open.map_or(options.len(), |(_, it)| it.offers.len());
        let index = (0..count).find(|index| option_id(&id, *index) == node);
        match (action, index) {
            (Action::Click, Some(_)) if is_open => {
                let command = self.choose(focus, &control, index);
                return Some(command.map_or(Outcome::Nothing, Outcome::Command));
            }
            (Action::Focus, Some(index)) if is_open => {
                if let Some(open) = self.open_mut(focus) {
                    open.select(|it, names| it.go(index, names));
                    open.is_due = true;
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
    /// one alone, for the tools that learn from there what is chosen (AT-SPI has no other place for that). Of a closed menu there
    /// is nothing to read.
    pub fn told<C>(&self, focus: &Focus<I>, id: &I, control: &Control<C>) -> Vec<(NodeId, Node)> {
        let Some((options, chosen)) = control.kind.opens() else {
            return Vec::new();
        };
        let open = self.open(focus).filter(|(own, _)| *own == id);
        let open = open.map(|(_, open)| open);
        let is_menu = matches!(control.kind, Kind::Menu { .. });
        if is_menu && open.is_none() {
            return Vec::new();
        }
        let (whole, each) = if is_menu {
            (Role::Menu, Role::MenuItem)
        } else {
            (Role::Listbox, Role::Option)
        };
        let bounds = |part: Part| open.and_then(|it| it.places.of(id, part)).map(Bounds::from);
        let mut list = Node::new(whole);
        list.label = Some(control.name.clone());
        list.size = Some(open.map_or(options.len(), |it| it.offers.len()));
        list.bounds = bounds(Part::List);
        let mut told = Vec::new();
        let shown: Vec<(usize, String, Option<String>)> = match open {
            Some(open) => {
                let offers = open.offers.iter().enumerate();
                let why = |it: &Offer| match it.is_gone {
                    true => Some(GONE.to_owned()),
                    false => it.option.refused.clone(),
                };
                let offers = offers.map(|(index, it)| (index, it.option.said(), why(it)));
                offers.collect()
            }
            None => {
                let own = chosen.and_then(|index| Some((index, options.get(index)?)));
                own.map(|(index, it)| (index, it.said(), None))
                    .into_iter()
                    .collect()
            }
        };
        let chosen = open.map_or(chosen, |it| it.chosen);
        for (index, said, why) in shown {
            let mut node = Node::new(each);
            node.label = Some(said.into());
            node.selected = (!is_menu).then_some(chosen == Some(index));
            // Counted from 1, as ARIA counts. The size is the list's.
            node.position = Some(index + 1);
            node.disabled = control.refused.is_some() || why.is_some();
            if !node.disabled {
                node.actions = vec![Action::Click, Action::Focus];
            }
            node.description = why;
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
