//! The controls there are, declared once: the order of Tab, what a key or a click sends, and what an
//! accessibility tool reads all come from here, and none of it from what is drawn.

use accesskit::{Action, Live, Node, NodeId, Role as Access};
use native_router::{Press, Role, Shortcut};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// A control as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Control<C> {
    /// Its name, for an accessibility tool, and for its text where it has no other.
    pub name: String,
    /// What it is, and the command each way of using it sends.
    pub role: Role<C>,
    /// Why it can't be used now.
    pub refused: Option<String>,
    /// What can take the focus there.
    pub stop: Stop,
    /// What it is to an accessibility tool, where `role` doesn't say.
    pub access: Option<Access>,
    /// Its place, where it's a row of a tree.
    pub branch: Option<Branch>,
    /// What more a tool reads of it, after its name and after why it can't be used: a live region's detail,
    /// which may change without its being told again.
    pub about: Option<String>,
}

/// How a tool tells a node of this role when it comes or its name changes, by ARIA's implicit live regions: a
/// status when a person is free, an alert at once. A tool tells one when it comes and when its name changes, so a
/// lasting one is told once. The one place that decides it, for every node that is either.
pub fn politeness(role: Access) -> Option<Live> {
    match role {
        Access::Status => Some(Live::Polite),
        Access::Alert => Some(Live::Assertive),
        _ => None,
    }
}

/// What can take the focus to a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Tab, a click, and the program.
    Tab,
    /// The program alone, as to a heading where reading starts. Tab goes on from there.
    Program,
    /// Nothing.
    Never,
}

/// Where a row stands in its tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Branch {
    /// How deep it is, counted from 1.
    pub level: usize,
    /// Its place among its siblings, counted from 1.
    pub position: usize,
    /// How many siblings there are, itself included.
    pub siblings: usize,
    /// Whether it is open, where there is something to open.
    pub is_open: Option<bool>,
    /// Whether it is the chosen one.
    pub is_chosen: bool,
}

impl<C> Control<C> {
    /// A control where Tab stops.
    pub fn new(name: impl Into<String>, role: Role<C>) -> Self {
        Self {
            name: name.into(),
            role,
            refused: None,
            stop: Stop::Tab,
            access: None,
            branch: None,
            about: None,
        }
    }

    /// A button.
    pub fn button(name: impl Into<String>, command: C) -> Self {
        Self::new(name, Role::Button(command))
    }

    /// Something to read, or a region around others, which Tab passes by.
    pub fn inert(name: impl Into<String>, access: Access) -> Self {
        Self {
            stop: Stop::Never,
            access: Some(access),
            ..Self::new(name, Role::Inert)
        }
    }

    /// Whether a click gives it the focus.
    pub(crate) fn takes_focus(&self) -> bool {
        self.stop == Stop::Tab
    }

    /// What an accessibility tool is told of it.
    pub fn node(&self) -> Node {
        let role = self.access.unwrap_or(match &self.role {
            Role::Inert => Access::Group,
            Role::Button(_) => Access::Button,
            Role::Link(_) => Access::Link,
            Role::Check { .. } => Access::CheckBox,
            Role::Field { .. } => Access::TextInput,
            Role::Area { .. } => Access::MultilineTextInput,
            Role::Choice { .. } => Access::RadioGroup,
            Role::Row { .. } => Access::TreeItem,
        });
        let mut node = Node::new(role);
        if role == Access::Label {
            node.set_value(self.name.as_str());
        } else if !self.name.is_empty() {
            node.set_label(self.name.as_str());
        }
        if let Role::Check { checked, .. } = self.role {
            node.set_toggled(checked.into());
        }
        // AccessKit reads a set's size from the set, its options' container, and not from each option.
        if let Role::Choice { options, .. } = &self.role {
            node.set_size_of_set(options.len());
        }
        if role == Access::Dialog {
            node.set_modal();
        }
        if let Some(live) = politeness(role) {
            node.set_live(live);
        }
        if self.stop != Stop::Never {
            node.add_action(Action::Focus);
        }
        let about = match (&self.refused, &self.about) {
            (Some(reason), Some(about)) => Some(format!("{reason} {about}")),
            (Some(said), None) | (None, Some(said)) => Some(said.clone()),
            (None, None) => None,
        };
        if let Some(about) = about {
            node.set_description(about);
        }
        if self.refused.is_some() {
            node.set_disabled();
        } else if self.role.click().is_some() {
            node.add_action(Action::Click);
        }
        if let Some(branch) = self.branch {
            node.set_level(branch.level);
            // AccessKit counts the place from 0 where ARIA counts it from 1, and its adapters add the 1.
            node.set_position_in_set(branch.position.saturating_sub(1));
            node.set_size_of_set(branch.siblings);
            node.set_selected(branch.is_chosen);
            if let Some(is_open) = branch.is_open {
                node.set_expanded(is_open);
                let change = if is_open {
                    Action::Collapse
                } else {
                    Action::Expand
                };
                node.add_action(change);
            }
        }
        node
    }
}

impl<C: Clone> Control<C> {
    /// The same without its commands.
    fn plain(&self) -> Control<()> {
        Control {
            name: self.name.clone(),
            role: self.role.clone().map(|_| ()),
            refused: self.refused.clone(),
            stop: self.stop,
            access: self.access,
            branch: self.branch,
            about: self.about.clone(),
        }
    }
}

/// Many controls in a [`List`](crate::List), each asked for only when it's needed.
pub trait Many<I, C> {
    /// How many there are.
    fn count(&self) -> usize;
    /// The name of one, by its place.
    fn id(&self, index: usize) -> I;
    /// Its place, if it's one of them.
    fn index(&self, id: &I) -> Option<usize>;
    /// What it is.
    fn control(&self, index: usize) -> Control<C>;
    /// Changes whenever one of them may have.
    fn version(&self) -> u64;
    /// The only one where Tab stops, or `None` where it stops at each.
    fn stop(&self) -> Option<usize>;
    /// Whether they are the rows of a tree, in order, each with its [`Branch`]: a tool is then told each row's
    /// children in a group inside it, as WAI-ARIA's tree view has them, so that it reads a row's set from there.
    fn nests(&self) -> bool {
        false
    }
}

/// Why what is added can't be reached now, where something covers it.
type Cover = Option<Rc<str>>;

enum Item<'a, I, C> {
    /// Begins a region: a control that others are in, with the keys heard in all of it.
    Open(I, Control<C>, Vec<(Press, C)>),
    Close,
    One(I, Control<C>),
    /// The controls in a list, by the list's name.
    Many(&'static str, Box<dyn Many<I, C> + 'a>),
    /// The region is shown in the list that has this name.
    Scrolls(&'static str),
}

/// Everything a window has for a person to use, in order.
pub struct Page<'a, I, C> {
    items: Vec<(Cover, Item<'a, I, C>)>,
    cover: Cover,
    /// Where Tab goes from a control, where that isn't the next one.
    pub(crate) detours: Vec<(I, I)>,
    /// Keys heard wherever the focus is, but where they are letters.
    keys: Vec<(Press, C)>,
    /// Letters that mean a command.
    pub shortcuts: Vec<Shortcut<C>>,
    /// What Escape does.
    pub leave: Option<C>,
    /// The command that says what is now in a field, whenever a person has changed that.
    pub write: Option<Write<I, C>>,
    /// What the window is called, which a tool reads as the name of its frame.
    pub title: String,
    /// The command a control sends as the focus lands on it, however it got there, such as a tree's row that
    /// becomes the current one (selection follows focus).
    pub on_focus: Option<fn(&I) -> Option<C>>,
    /// Where the focus goes from a control once it is gone or covered, in order: the first of them that can have it,
    /// or the first control in it where one is a region. It is asked of the control that has the focus, in each
    /// frame that has it, so that it may name what stood around it then.
    pub fallback: Option<Fallback<I>>,
    /// The layers that are open over the rest, the outermost first: see [`Page::layer`].
    pub(crate) layers: Vec<(I, u64, Option<I>)>,
    /// Regions whose controls are new ones whenever their generation changes: see [`Page::generation`].
    pub(crate) generations: Vec<(I, u64)>,
}

/// Makes the command for the text that is in a field now, or none where the field isn't one.
pub type Write<I, C> = fn(&I, String) -> Option<C>;

/// Where the focus goes from a control once it is gone or covered: see [`Page::fallback`].
pub type Fallback<I> = fn(&I) -> Vec<I>;

impl<I, C> Default for Page<'_, I, C> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            cover: None,
            detours: Vec::new(),
            keys: Vec::new(),
            shortcuts: Vec::new(),
            leave: None,
            write: None,
            title: String::new(),
            on_focus: None,
            fallback: None,
            layers: Vec::new(),
            generations: Vec::new(),
        }
    }
}

/// What stands where in the accessibility tree.
pub(crate) enum Told<'p, I, C> {
    Open(&'p I, &'p Control<C>),
    Close,
    One(&'p I, &'p Control<C>),
    List(&'static str, &'p (dyn Many<I, C> + 'p)),
}

impl<'a, I: Clone + PartialEq + Hash, C: Clone> Page<'a, I, C> {
    /// Says that something covers all that is added from here on, and why it can't be used then, or with `None`
    /// that nothing does. A list is covered with a region around it. What is covered is drawn as before. Tab passes it
    /// by, and no press, click, key, or wheel reaches it, nor what an accessibility tool asks for. A tool is told it is
    /// hidden, as HTML's `inert` hides what is beneath a modal dialog, so what covers it has to be a dialog, which says
    /// that it's modal.
    pub fn cover(&mut self, reason: Option<String>) {
        self.cover = reason.map(Rc::from);
    }

    fn push(&mut self, item: Item<'a, I, C>) {
        self.items.push((self.cover.clone(), item));
    }

    /// Adds a key that is heard wherever the focus is, but where it's a letter.
    pub fn hear(&mut self, press: Press, command: C) {
        if self.cover.is_none() {
            self.keys.push((press, command));
        }
    }

    /// Says that the list with this name shows the open region, so that the wheel over a control in it is that
    /// list's. It isn't needed for a list whose rows are controls.
    pub fn scrolls(&mut self, list: &'static str) {
        self.push(Item::Scrolls(list));
    }

    /// Adds a control.
    pub fn add(&mut self, id: I, control: Control<C>) {
        self.push(Item::One(id, control));
    }

    /// Begins a region, which is a control itself. Each of `keys` is heard while the focus is in it, after
    /// the control that has it.
    pub fn open(&mut self, id: I, control: Control<C>, keys: Vec<(Press, C)>) {
        self.push(Item::Open(id, control, keys));
    }

    /// Ends the region that began last.
    pub fn close(&mut self) {
        self.push(Item::Close);
    }

    /// Adds the controls of the list that has this name, which shows them.
    pub fn add_many(&mut self, list: &'static str, many: impl Many<I, C> + 'a) {
        self.push(Item::Many(list, Box::new(many)));
    }

    /// Says that a layer is open over the rest, over those declared before it, and the control it focuses as it
    /// opens. As HTML's modal dialog does, a layer that opens takes the focus there, and gives it back to what had it
    /// before as it closes, where the focus was inside it. `key` says which layer it is: one whose key changes is
    /// another that takes the first one's place, as a dialog that follows another, even where its `id` is the same.
    pub fn layer(&mut self, id: I, key: u64, first: Option<I>) {
        self.layers.push((id, key, first));
    }

    /// Says that the controls of a region are new ones whenever `generation` changes, as what an outlet shows is
    /// new after a navigation: the focus on a control in it is gone then, even where a control of the same name
    /// stands there.
    pub fn generation(&mut self, region: I, generation: u64) {
        self.generations.push((region, generation));
    }

    /// The keys of the regions around a control.
    pub(crate) fn keys_of(&self, id: &I) -> Vec<(I, u64)> {
        if self.generations.is_empty() {
            return Vec::new();
        }
        let (around, _) = self.reach(id);
        let keyed = self
            .generations
            .iter()
            .filter(|(region, _)| around.contains(region));
        keyed.cloned().collect()
    }

    /// Whether the regions that had these keys still have them.
    pub(crate) fn has_keys(&self, keys: &[(I, u64)]) -> bool {
        keys.iter().all(|kept| self.generations.contains(kept))
    }

    /// Where the focus can go for `id`: there, where it can have it, or else the first control in it that can,
    /// where it's a region.
    pub(crate) fn resolve(&self, id: &I) -> Option<I> {
        if self.place(id).is_some() {
            return Some(id.clone());
        }
        let mut depth = None;
        for item in &self.items {
            match (&item.1, depth) {
                (Item::Open(own, ..), None) if own == id => depth = Some(0),
                (_, None) => {}
                (Item::Close, Some(0)) => return None,
                (Item::Close, Some(at)) => depth = Some(at - 1),
                (Item::Open(..), Some(at)) => {
                    if self.stops_in(item) > 0 {
                        return self.first_of(item);
                    }
                    depth = Some(at + 1);
                }
                (_, Some(_)) if self.stops_in(item) > 0 => return self.first_of(item),
                _ => {}
            }
        }
        None
    }

    fn first_of(&self, item: &(Cover, Item<'_, I, C>)) -> Option<I> {
        match &item.1 {
            Item::Open(id, ..) | Item::One(id, _) => Some(id.clone()),
            Item::Many(_, many) => Some(many.id(many.stop().unwrap_or(0))),
            Item::Close | Item::Scrolls(_) => None,
        }
    }

    /// Takes Tab from one control to another that isn't the next.
    pub fn detour(&mut self, from: I, to: I) {
        self.detours.push((from, to));
    }

    pub(crate) fn told(&self) -> impl Iterator<Item = Told<'_, I, C>> {
        self.items.iter().filter_map(|(_, item)| {
            Some(match item {
                Item::Open(id, control, _) => Told::Open(id, control),
                Item::Close => Told::Close,
                Item::One(id, control) => Told::One(id, control),
                Item::Many(list, many) => Told::List(list, &**many),
                Item::Scrolls(_) => return None,
            })
        })
    }

    /// Every key that is heard around controls.
    #[cfg(feature = "contract")]
    pub(crate) fn around(&self) -> impl Iterator<Item = &Press> {
        let regions = self.items.iter().filter_map(|(_, item)| match item {
            Item::Open(_, _, keys) => Some(keys),
            _ => None,
        });
        let all = regions.flatten().chain(&self.keys);
        all.map(|(known, _)| known)
    }

    fn singles(&self) -> impl Iterator<Item = (&I, &Control<C>, &Cover)> {
        self.items.iter().filter_map(|(cover, item)| match item {
            Item::Open(id, control, _) | Item::One(id, control) => Some((id, control, cover)),
            _ => None,
        })
    }

    /// The controls that aren't in a list, without their commands, as they are but for what covers them, and whether
    /// something does.
    pub(crate) fn plain(&self) -> Vec<(I, Control<()>, bool)> {
        let all = self.singles();
        all.map(|(id, control, cover)| (id.clone(), control.plain(), cover.is_some()))
            .collect()
    }

    fn lists(&self) -> impl Iterator<Item = (&dyn Many<I, C>, &Cover)> {
        self.items.iter().filter_map(|(cover, item)| match item {
            Item::Many(_, many) => Some((&**many, cover)),
            _ => None,
        })
    }

    /// The lists that are covered, and can't scroll.
    pub(crate) fn covered_lists(&self) -> Vec<&'static str> {
        let covered = self.items.iter().filter(|(cover, _)| cover.is_some());
        let lists = covered.filter_map(|(_, item)| match item {
            Item::Many(list, _) | Item::Scrolls(list) => Some(*list),
            _ => None,
        });
        lists.collect()
    }

    /// The control with this name, if there is one now. One that is covered is refused, and Tab doesn't stop there.
    pub fn find(&self, id: &I) -> Option<Control<C>> {
        let single = self.singles().find(|(own, ..)| *own == id);
        let single = single.map(|(_, control, cover)| (control.clone(), cover));
        let (control, cover) = single.or_else(|| {
            self.lists()
                .find_map(|(many, cover)| Some((many.control(many.index(id)?), cover)))
        })?;
        Some(match cover {
            Some(reason) => Control {
                refused: Some(reason.to_string()),
                stop: Stop::Never,
                ..control
            },
            None => control,
        })
    }

    /// Whether something covers a control.
    pub(crate) fn covers(&self, id: &I) -> bool {
        let is_it = |item: &Item<'_, I, C>| match item {
            Item::Open(own, ..) | Item::One(own, _) => own == id,
            Item::Many(_, many) => many.index(id).is_some(),
            _ => false,
        };
        let found = self.items.iter().find(|(_, item)| is_it(item));
        found.is_some_and(|(cover, _)| cover.is_some())
    }

    /// The control an accessibility tool names.
    pub(crate) fn named(&self, node: NodeId) -> Option<I> {
        // A choice's options name the choice, which has the focus for each of them.
        let single = self.singles().find(|(id, control, _)| {
            let options = match &control.role {
                Role::Choice { options, .. } => options.len(),
                _ => 0,
            };
            node_id(*id) == node || (0..options).any(|index| option_id(id, index) == node)
        });
        single.map(|(id, ..)| id.clone()).or_else(|| {
            self.lists().find_map(|(many, _)| {
                let mut ids = (0..many.count()).map(|index| many.id(index));
                ids.find(|id| node_id(id) == node)
            })
        })
    }

    /// The command that an accessibility tool means by a click on one of a choice's options.
    pub(crate) fn picked(&self, node: NodeId) -> Option<C> {
        self.singles().find_map(|(id, control, cover)| {
            let Role::Choice { options, .. } = &control.role else {
                return None;
            };
            let is_usable = cover.is_none() && control.refused.is_none();
            let index = (0..options.len()).find(|index| option_id(id, *index) == node)?;
            control.role.pick(index).filter(|_| is_usable).cloned()
        })
    }

    /// How many stops there are for Tab.
    pub fn stops(&self) -> usize {
        self.items.iter().map(|it| self.stops_in(it)).sum()
    }

    fn stops_in(&self, (cover, item): &(Cover, Item<'_, I, C>)) -> usize {
        if cover.is_some() {
            return 0;
        }
        match item {
            Item::Open(_, control, _) | Item::One(_, control) => {
                usize::from(control.stop == Stop::Tab)
            }
            Item::Close | Item::Scrolls(_) => 0,
            Item::Many(_, many) => match many.stop() {
                Some(_) => many.count().min(1),
                None => many.count(),
            },
        }
    }

    /// One of them, by its place.
    pub fn stop(&self, mut place: usize) -> Option<I> {
        for item in &self.items {
            let stops = self.stops_in(item);
            if place < stops {
                return match &item.1 {
                    Item::Open(id, ..) | Item::One(id, _) => Some(id.clone()),
                    Item::Many(_, many) => Some(many.id(many.stop().unwrap_or(place))),
                    Item::Close | Item::Scrolls(_) => None,
                };
            }
            place -= stops;
        }
        None
    }

    /// Where a control that can have the focus stands among the stops. A row stands where its tree's one stop does,
    /// and what Tab passes by where the next one does.
    pub fn place(&self, id: &I) -> Option<usize> {
        let mut before = 0;
        for item in &self.items {
            let is_covered = item.0.is_some();
            match &item.1 {
                Item::Open(own, control, _) | Item::One(own, control) if own == id => {
                    return (control.stop != Stop::Never && !is_covered).then_some(before);
                }
                Item::Many(_, many) => {
                    if let Some(index) = many.index(id) {
                        let within = if many.stop().is_some() { 0 } else { index };
                        return (!is_covered).then_some(before + within);
                    }
                }
                _ => {}
            }
            before += self.stops_in(item);
        }
        None
    }

    /// Where Tab goes from a control.
    pub fn next(&self, from: &I, back: bool) -> Option<I> {
        let detour = self.detours.iter().find(|(own, _)| !back && own == from);
        if let Some((_, to)) = detour
            && self.place(to).is_some()
        {
            return Some(to.clone());
        }
        let count = self.stops().max(1);
        let place = self.place(from)?;
        let is_passed = self.find(from)?.stop != Stop::Tab;
        let step = match (back, is_passed) {
            (true, _) => count - 1,
            (false, true) => 0,
            (false, false) => 1,
        };
        // Of what was added twice under one name only the first is a stop. The focus can't be on the second, and would
        // go from there to what follows the first, again and again.
        (0..count).find_map(|more| {
            let way = if back { count - more } else { more };
            let at = (place + step + way) % count;
            self.stop(at).filter(|id| self.place(id) == Some(at))
        })
    }

    /// The regions around a control, itself included, and the lists that it's in or that are in it.
    pub(crate) fn reach(&self, id: &I) -> (Vec<I>, Vec<&'static str>) {
        // Each with the list that shows it.
        let mut around: Vec<(&I, Option<&'static str>)> = Vec::new();
        let mut lists = Vec::new();
        // How deep the control itself is, where it's a region.
        let mut own = None;
        for (_, item) in &self.items {
            match item {
                Item::Open(region, ..) => {
                    around.push((region, None));
                    if region == id {
                        own = Some(around.len());
                    }
                }
                Item::Close if own == Some(around.len()) => break,
                Item::Close => _ = around.pop(),
                Item::One(one, _) if one == id => {
                    around.push((one, None));
                    break;
                }
                Item::Many(list, many) => {
                    let is_in = many.index(id).is_some();
                    if is_in || own.is_some() {
                        lists.push(*list);
                    }
                    if is_in {
                        break;
                    }
                }
                Item::Scrolls(list) => {
                    if let Some((_, shown_by)) = around.last_mut() {
                        *shown_by = Some(list);
                    }
                }
                Item::One(..) => {}
            }
        }
        lists.extend(around.iter().filter_map(|(_, list)| *list));
        (
            around.into_iter().map(|(id, _)| id.clone()).collect(),
            lists,
        )
    }

    /// What a press means to the regions around a control, from the innermost out.
    pub(crate) fn heard(&self, id: &I, press: &Press) -> Option<C> {
        let mut around: Vec<&[(Press, C)]> = vec![&self.keys];
        for (_, item) in &self.items {
            let is_here = match item {
                Item::Open(own, _, keys) => {
                    around.push(keys);
                    own == id
                }
                Item::Close => {
                    around.pop();
                    false
                }
                Item::One(own, _) => own == id,
                Item::Many(_, many) => many.index(id).is_some(),
                Item::Scrolls(_) => false,
            };
            if is_here {
                break;
            }
        }
        let is_it = |(known, _): &&(Press, C)| {
            (known.key, known.modifiers) == (press.key, press.modifiers)
                // `repeated` in a declared key says that holding it goes on.
                && (known.repeated || !press.repeated)
        };
        let mut around = around.into_iter().rev();
        let found = around.find_map(|keys| keys.iter().find(is_it));
        found.map(|(_, command)| command.clone())
    }
}

/// The accessibility node a tool is told has the focus when the control of this name has it: a choice's
/// chosen option, as a radio group's focus is on its checked radio (WAI-ARIA APG), so that a tool reads the group's
/// value with its name; otherwise its own.
pub fn focus_node<C>(id: &impl Hash, control: Option<&Control<C>>) -> NodeId {
    match control.map(|control| &control.role) {
        Some(Role::Choice {
            chosen: Some(index),
            ..
        }) => option_id(id, *index),
        _ => node_id(id),
    }
}

/// The accessibility node of one of a choice's options.
pub(crate) fn option_id(id: &impl Hash, index: usize) -> NodeId {
    node_id(&("option", node_id(id).0, index))
}

/// The accessibility node that stands for a name.
pub fn node_id(id: &(impl Hash + ?Sized)) -> NodeId {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    NodeId(hasher.finish())
}
