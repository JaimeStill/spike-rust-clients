//! What an accessibility tool is told, and what it asks for: the page as a tree, of which only what has changed is sent.

use super::fields::Fields;
use super::focus::Focus;
use super::places::{Part, Places};
use super::select::Select;
use crate::Used;
use native_interface::aria::{Action, Bounds, Node, NodeId, ROOT, Role};
use native_interface::{Control, Entry, Kind, Stop, focus_node, node_id, option_id};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// What the lists of one frame tell of what is in them, which the page doesn't say.
///
/// It owns that, derives nothing, and is a part of the [frame as it was shown](crate::scene::Scene).
#[derive(Default)]
pub struct Described {
    nodes: Vec<(NodeId, Node)>,
    lists: HashSet<&'static str>,
}

impl Described {
    /// Adds what is in a list.
    pub fn add(&mut self, list: &'static str, nodes: Vec<(NodeId, Node)>) {
        self.lists.insert(list);
        self.nodes.extend(nodes);
    }
}

/// What an accessibility tool knows.
///
/// It owns what the tool was last sent of each node, which controls it knows of by that, and what it asked of nodes that aren't
/// controls. It derives the tree from the [page](Used) as each frame was shown, with [where things stand](Shown).
#[derive(Default)]
pub struct Telling {
    /// How often a tool had asked for everything by the last frame, where it was told of that.
    knows: Option<u64>,
    /// Whether a tool listens in this frame and knows nothing, or `None` where none listens.
    is_new: Option<bool>,
    /// What the tool was last sent of each node.
    sent: HashMap<NodeId, Node>,
    /// The page's controls that it was last told of, but for those in lists: a field among them, of which a backend tells
    /// it.
    controls: HashSet<NodeId>,
    /// What the tool asked of nodes that aren't controls.
    asked: Vec<(Action, NodeId)>,
    /// The node with the focus, as it was last told.
    focused: Option<NodeId>,
}

/// How a frame was shown, which the page doesn't say: where the focus is, what is open, and where all of it stands.
pub struct Shown<'a, I> {
    pub focus: &'a Focus<I>,
    pub select: &'a Select<I>,
    pub places: &'a Places<I>,
    pub fields: &'a Fields<I>,
    /// The slider that the person has just moved.
    pub moved: Option<I>,
}

/// The frame in which a list last told of its rows, which the list keeps and only hands back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToldIn(u64);

impl Telling {
    /// Forgets what the tool asked for by the last frame, and finds whether one listens now, by how often one has asked for
    /// everything. Until it is [told](Self::tell) of this frame it counts as one that knows nothing, so that a frame dropped before
    /// that costs no more than telling everything again.
    pub fn start_frame(&mut self, listener: Option<u64>) {
        self.asked.clear();
        let known = self.knows.take();
        self.is_new = listener.map(|_| listener != known);
    }

    /// Takes in what the tool asks of a node that isn't a control.
    pub fn ask(&mut self, action: Action, node: NodeId) {
        self.asked.push((action, node));
    }

    /// Whether the tool was told of a node, by the last frame that told it anything: of a control, or of an option of one. Not
    /// of a list's row, nor of what else a component describes.
    pub fn knows(&self, node: NodeId) -> bool {
        self.controls.contains(&node) || self.sent.contains_key(&node)
    }

    /// The node that the tool asks to have in view.
    pub fn wanted(&self) -> Option<NodeId> {
        let mut asked = self.asked.iter();
        let wanted = asked.rfind(|(action, _)| *action == Action::ScrollIntoView);
        wanted.map(|(_, node)| *node)
    }

    /// Whether a list is to tell of all its rows anew in this frame, or only of what has changed since it last told of them:
    /// a tool that has just come knows nothing of them, and neither does one that wasn't told of the list in the frame
    /// before. Notes in `last` that the list tells now. `None` where no tool listens.
    pub fn tells_anew(&self, last: &mut Option<ToldIn>, frame: u64) -> Option<bool> {
        let is_new = self.is_new?;
        let before = last.replace(ToldIn(frame));
        Some(is_new || before.is_none_or(|it| it.0 + 1 != frame))
    }

    /// Has `hand` tell an accessibility tool, where one listens, of every control, drawn or not, and of the nodes the components
    /// described, where they have changed since it was last told: these nodes, and which of them has the focus. Then it
    /// knows them, whoever listens by this number. Says whether there is more to tell in the next frame.
    ///
    /// A tool tells of a live region as that comes or changes, and of nothing that is in the first tree it is given. So, as
    /// ARIA has a page do it, the first tree has each live region empty, and the frame after it what is said there.
    pub fn tell<I: Clone + PartialEq + Hash, C: Clone>(
        &mut self,
        page: &Used<'_, I, C>,
        described: Described,
        shown: &Shown<'_, I>,
        listener: Option<u64>,
        hand: impl FnOnce(Vec<(NodeId, Node)>, NodeId),
    ) -> bool {
        let &Shown {
            focus,
            select,
            places,
            fields,
            ref moved,
        } = shown;
        let Described { mut nodes, lists } = described;
        let Some(is_new) = self.is_new else {
            return false;
        };
        if is_new {
            self.sent.clear();
        }
        // What the tool knows of each slider.
        let read = self.focused.take();
        let sent = self.sent.iter().filter(|it| it.1.role == Role::Slider);
        let sliders: Vec<_> = sent
            .map(|(id, it)| (*id, it.value.clone(), it.range))
            .collect();
        // A tool's library ends the program over a node in two places, and names may come from a service.
        let mut seen = HashSet::from([ROOT]);
        let mut window = Node::new(Role::Window);
        if !page.title.is_empty() {
            window.label = Some(page.title.as_str().into());
        }
        let mut open = vec![(ROOT, window, Vec::new(), true)];
        // Whether each open node, or one around it, is hidden: only the outermost is marked.
        let mut hiding = vec![false];
        let mut there = HashSet::new();
        let mut has_more = false;
        let mut add = |id, mut node: Node| {
            there.insert(id);
            if is_new && node.role.live().is_some() && node.label.take().is_some() {
                has_more = true;
            }
            if self.sent.get(&id) != Some(&node) {
                self.sent.insert(id, node.clone());
                nodes.push((id, node));
            }
        };
        // Ends the region that began last: it is told with what is in it, where it was first told here; otherwise
        // what is in it goes to the region around it.
        let shut = |open: &mut Vec<(NodeId, Node, Vec<NodeId>, bool)>,
                    add: &mut dyn FnMut(NodeId, Node)| {
            let Some((id, mut node, children, is_first)) = open.pop() else {
                return;
            };
            // The backend tells of a field itself, with the text in it, even where the field is a region.
            if is_first && !fields.has(id) {
                node.children = children;
                add(id, node);
            } else if let Some((_, _, around, _)) = open.last_mut() {
                around.extend(children);
            }
        };
        let mut root = None;
        for (entry, _) in page.entries() {
            let Some((_, _, around, _)) = open.last_mut() else {
                break;
            };
            let is_hidden = hiding.last().copied().unwrap_or_default();
            match entry {
                Entry::Open(id, control) => {
                    let is_first = seen.insert(node_id(id));
                    if is_first {
                        around.push(node_id(id));
                    }
                    let mut node = node_of(places, id, control);
                    beneath(page, id, &mut node, is_hidden);
                    hiding.push(is_hidden || node.hidden);
                    open.push((node_id(id), node, Vec::new(), is_first));
                }
                Entry::One(id, _) if !seen.insert(node_id(id)) => {}
                Entry::One(id, control) => {
                    around.push(node_id(id));
                    let mut node = node_of(places, id, control);
                    beneath(page, id, &mut node, is_hidden);
                    if let Kind::Slider(slider) = &control.kind
                        && slider.runs
                        && moved.as_ref() != Some(id)
                        && let Some((_, value, range)) =
                            sliders.iter().find(|it| it.0 == node_id(id))
                    {
                        // A tool says each change of what has the focus, and this one is by nobody.
                        let is_read = read == Some(node_id(id)) && focus.id() == Some(id);
                        // Its number alone tells no more than the words do.
                        if is_read || *value == node.value {
                            (node.value, node.range) = (value.clone(), *range);
                        }
                    }
                    let mut inside = Vec::new();
                    for (option, node) in options(places, id, control) {
                        inside.push(option);
                        add(option, node);
                    }
                    let is_open = select.is_open_on(focus, id);
                    if is_open {
                        node.expanded = Some(true);
                        node.actions.retain(|it| *it != Action::Expand);
                        node.actions.push(Action::Collapse);
                    }
                    let list = select.told(focus, id, control);
                    inside.extend(list.first().map(|(list, _)| *list));
                    for (part, node) in list {
                        add(part, node);
                    }
                    // A control alone is a region with only its options in it, so that one place tells it.
                    open.push((node_id(id), node, inside, true));
                    shut(&mut open, &mut add);
                }
                Entry::List(list, many) => {
                    if lists.contains(list) {
                        around.push(content_id(list));
                        // The rows at a tree's top are a set too, whose size a tool reads from the tree.
                        let top =
                            (many.nests() && many.count() > 0).then(|| many.control(0).branch);
                        if let Some((_, node, ..)) = open.last_mut()
                            && node.role == Role::Tree
                            && let Some(Some(first)) = top
                        {
                            node.size = Some(first.siblings);
                        }
                    } else if focus.id().is_some_and(|id| many.index(id).is_some()) {
                        // It isn't there to be read.
                        root = Some(ROOT);
                    }
                }
                Entry::Scrolls(_) | Entry::Part(..) => {}
                Entry::Close => {
                    if open.len() > 1 {
                        hiding.pop();
                        shut(&mut open, &mut add);
                    }
                }
            }
        }
        while !open.is_empty() {
            shut(&mut open, &mut add);
        }
        // What is gone is told anew if it comes back, since a tool has forgotten it.
        self.sent.retain(|id, _| there.contains(id));
        self.controls = seen;
        // Where the window alone put it, nothing shows that, and a tool hears that it is on the window, as a browser's is on the page.
        // So it hears of the control as the ring comes to that. Told before, it would be told nothing then.
        let focused = focus.id().filter(|_| !focus.is_put());
        let focused = focused.map(|id| focus_node(id, page.find(id).as_ref()));
        let active = select.active(focus);
        let focused = active.map_or(focused, |(id, active)| Some(option_id(id, active)));
        let told = root.or(focused).unwrap_or(ROOT);
        self.focused = Some(told);
        hand(nodes, told);
        self.knows = listener;
        has_more
    }
}

/// The node that a list's rows are in.
pub fn content_id(list: &str) -> NodeId {
    node_id(&(list, "content"))
}

/// Hides from a tool what a modal dialog or drawer covers, as HTML's `inert` does beneath a modal dialog, so that a tool
/// reads the dialog alone, as nothing beneath it can be reached by Tab, a key, or a click. What is in it is hidden with
/// it, so only the outermost is marked, whatever is around it: a node marked anew is told anew, and a dialog that opens
/// tells of the few regions it covers, and not of everything in them.
fn beneath<I: Clone + PartialEq + Hash, C: Clone>(
    page: &Used<'_, I, C>,
    id: &I,
    node: &mut Node,
    is_around_hidden: bool,
) {
    if !is_around_hidden && page.covers(id) {
        node.hidden = true;
    }
}

/// The options of a choice, as an accessibility tool reads them.
fn options<I: PartialEq + Hash, C>(
    places: &Places<I>,
    id: &I,
    control: &Control<C>,
) -> Vec<(NodeId, Node)> {
    let Kind::Choice {
        chosen, options, ..
    } = &control.kind
    else {
        return Vec::new();
    };
    let is_of_tabs = control.aria_role() == Role::TabList;
    let options = options.iter().enumerate().map(|(index, (name, _))| {
        let is_chosen = Some(*chosen == Some(index));
        let mut node = Node::new(if is_of_tabs { Role::Tab } else { Role::Radio });
        node.label = Some(name.as_str().into());
        if is_of_tabs {
            node.selected = is_chosen;
        } else {
            node.checked = is_chosen;
        }
        // Counted from 1, as ARIA counts. The size is the group's.
        node.position = Some(index + 1);
        if control.refused.is_some() {
            node.disabled = true;
        } else {
            node.actions.push(Action::Click);
            if control.stop != Stop::Never {
                node.actions.push(Action::Focus);
            }
        }
        node.bounds = places.of(id, Part::Option(index)).map(Bounds::from);
        (option_id(id, index), node)
    });
    options.collect()
}

fn node_of<I: PartialEq, C>(places: &Places<I>, id: &I, control: &Control<C>) -> Node {
    let mut node = control.node();
    if let Some(own) = places.of(id, Part::Whole) {
        node.bounds = Some(Bounds::from(own));
    }
    node
}
