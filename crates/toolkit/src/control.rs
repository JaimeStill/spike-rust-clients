//! The controls there are, declared once: the order of Tab, what a key or a click sends, and what an
//! accessibility tool reads all come from here, and none of it from what is drawn.

use accesskit::{Action, Node, NodeId, Role as Access};
use native_router::{Press, Role, Shortcut};
use std::hash::{DefaultHasher, Hash, Hasher};

/// A control as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Control<C> {
    /// Its name, for an accessibility tool, and for its text where it has no other.
    pub name: String,
    /// What it is, and the command each way of using it sends.
    pub role: Role<C>,
    /// Why it can't be used now.
    pub refused: Option<String>,
    /// Whether Tab stops at it.
    pub stop: bool,
    /// What it is to an accessibility tool, where `role` doesn't say.
    pub access: Option<Access>,
    /// Its place, where it's a row of a tree.
    pub branch: Option<Branch>,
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
            stop: true,
            access: None,
            branch: None,
        }
    }

    /// A button.
    pub fn button(name: impl Into<String>, command: C) -> Self {
        Self::new(name, Role::Button(command))
    }

    /// Something to read, or a region around others, which Tab passes by.
    pub fn inert(name: impl Into<String>, access: Access) -> Self {
        Self {
            stop: false,
            access: Some(access),
            ..Self::new(name, Role::Inert)
        }
    }

    /// Whether a click gives it the focus. A button leaves the focus where it is, so that typing goes on.
    pub(crate) fn takes_focus(&self) -> bool {
        let is_pressed = matches!(
            self.role,
            Role::Button(_) | Role::Check { .. } | Role::Choice { .. }
        );
        self.stop && !is_pressed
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
        if self.stop {
            node.add_action(Action::Focus);
        }
        if let Some(reason) = &self.refused {
            node.set_disabled();
            node.set_description(reason.as_str());
        } else if self.role.click().is_some() {
            node.add_action(Action::Click);
        }
        if let Some(branch) = self.branch {
            node.set_level(branch.level);
            node.set_position_in_set(branch.position);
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
}

enum Item<'a, I, C> {
    /// Begins a region: a control that others are in, with the keys heard in all of it.
    Open(I, Control<C>, Vec<(Press, C)>),
    Close,
    One(I, Control<C>),
    /// The controls in a list, by the list's name.
    Many(&'static str, Box<dyn Many<I, C> + 'a>),
}

/// Everything a window has for a person to use, in order.
pub struct Page<'a, I, C> {
    items: Vec<Item<'a, I, C>>,
    /// Where Tab goes from a control, where that isn't the next one.
    pub(crate) detours: Vec<(I, I)>,
    /// Keys heard wherever the focus is, but where they are letters.
    pub keys: Vec<(Press, C)>,
    /// Letters that mean a command.
    pub shortcuts: Vec<Shortcut<C>>,
    /// What Escape does.
    pub leave: Option<C>,
}

impl<I, C> Default for Page<'_, I, C> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            detours: Vec::new(),
            keys: Vec::new(),
            shortcuts: Vec::new(),
            leave: None,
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
    /// Adds a control.
    pub fn add(&mut self, id: I, control: Control<C>) {
        self.items.push(Item::One(id, control));
    }

    /// Begins a region, which is a control itself. Each of `keys` is heard while the focus is in it, after
    /// the control that has it.
    pub fn open(&mut self, id: I, control: Control<C>, keys: Vec<(Press, C)>) {
        self.items.push(Item::Open(id, control, keys));
    }

    /// Ends the region that began last.
    pub fn close(&mut self) {
        self.items.push(Item::Close);
    }

    /// Adds the controls of the list that has this name, which shows them.
    pub fn add_many(&mut self, list: &'static str, many: impl Many<I, C> + 'a) {
        self.items.push(Item::Many(list, Box::new(many)));
    }

    /// Takes Tab from one control to another that isn't the next.
    pub fn detour(&mut self, from: I, to: I) {
        self.detours.push((from, to));
    }

    pub(crate) fn told(&self) -> impl Iterator<Item = Told<'_, I, C>> {
        self.items.iter().map(|item| match item {
            Item::Open(id, control, _) => Told::Open(id, control),
            Item::Close => Told::Close,
            Item::One(id, control) => Told::One(id, control),
            Item::Many(list, many) => Told::List(list, &**many),
        })
    }

    /// Every key that is heard around controls.
    #[cfg(feature = "contract")]
    pub(crate) fn around(&self) -> impl Iterator<Item = &Press> {
        let regions = self.items.iter().filter_map(|item| match item {
            Item::Open(_, _, keys) => Some(keys),
            _ => None,
        });
        let all = regions.flatten().chain(&self.keys);
        all.map(|(known, _)| known)
    }

    fn singles(&self) -> impl Iterator<Item = (&I, &Control<C>)> {
        self.items.iter().filter_map(|item| match item {
            Item::Open(id, control, _) | Item::One(id, control) => Some((id, control)),
            _ => None,
        })
    }

    /// The controls that aren't in a list, without their commands.
    pub(crate) fn plain(&self) -> Vec<(I, Control<()>)> {
        let all = self.singles();
        all.map(|(id, control)| (id.clone(), control.plain()))
            .collect()
    }

    fn lists(&self) -> impl Iterator<Item = &dyn Many<I, C>> {
        self.items.iter().filter_map(|item| match item {
            Item::Many(_, many) => Some(&**many),
            _ => None,
        })
    }

    /// The control with this name, if there is one now.
    pub fn find(&self, id: &I) -> Option<Control<C>> {
        let single = self.singles().find(|(own, _)| *own == id);
        single.map(|(_, control)| control.clone()).or_else(|| {
            self.lists()
                .find_map(|many| Some(many.control(many.index(id)?)))
        })
    }

    /// The control an accessibility tool names.
    pub(crate) fn named(&self, node: NodeId) -> Option<I> {
        let single = self.singles().find(|(id, _)| node_id(*id) == node);
        single.map(|(id, _)| id.clone()).or_else(|| {
            self.lists().find_map(|many| {
                let mut ids = (0..many.count()).map(|index| many.id(index));
                ids.find(|id| node_id(id) == node)
            })
        })
    }

    /// How many stops there are for Tab.
    pub fn stops(&self) -> usize {
        self.items.iter().map(|item| self.stops_in(item)).sum()
    }

    fn stops_in(&self, item: &Item<'_, I, C>) -> usize {
        match item {
            Item::Open(_, control, _) | Item::One(_, control) => usize::from(control.stop),
            Item::Close => 0,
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
                return match item {
                    Item::Open(id, ..) | Item::One(id, _) => Some(id.clone()),
                    Item::Many(_, many) => Some(many.id(many.stop().unwrap_or(place))),
                    Item::Close => None,
                };
            }
            place -= stops;
        }
        None
    }

    /// Where a control stands among the stops. A row stands where its tree's one stop does.
    pub fn place(&self, id: &I) -> Option<usize> {
        let mut before = 0;
        for item in &self.items {
            match item {
                Item::Open(own, control, _) | Item::One(own, control) if own == id => {
                    return control.stop.then_some(before);
                }
                Item::Many(_, many) => {
                    if let Some(index) = many.index(id) {
                        return Some(before + if many.stop().is_some() { 0 } else { index });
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
        if let Some((_, to)) = detour {
            return Some(to.clone());
        }
        let count = self.stops();
        let place = self.place(from)?;
        let step = if back { count - 1 } else { 1 };
        self.stop((place + step) % count)
    }

    /// The regions around a control, itself included, and the lists that it's in or that are in it.
    pub(crate) fn reach(&self, id: &I) -> (Vec<I>, Vec<&'static str>) {
        let mut around: Vec<&I> = Vec::new();
        let mut lists = Vec::new();
        // How deep the control itself is, where it's a region.
        let mut own = None;
        for item in &self.items {
            match item {
                Item::Open(region, ..) => {
                    around.push(region);
                    if region == id {
                        own = Some(around.len());
                    }
                }
                Item::Close if own == Some(around.len()) => break,
                Item::Close => _ = around.pop(),
                Item::One(one, _) if one == id => {
                    around.push(one);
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
                Item::One(..) => {}
            }
        }
        (around.into_iter().cloned().collect(), lists)
    }

    /// What a press means to the regions around a control, from the innermost out.
    pub(crate) fn heard(&self, id: &I, press: &Press) -> Option<C> {
        let mut around: Vec<&[(Press, C)]> = vec![&self.keys];
        for item in &self.items {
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

/// The accessibility node that stands for a name.
pub fn node_id(id: &(impl Hash + ?Sized)) -> NodeId {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    NodeId(hasher.finish())
}
