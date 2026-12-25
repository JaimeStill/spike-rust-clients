//! What an accessibility tool is told, and what it asks for: the page as a tree, of which only what has changed is sent.

use super::fields::Fields;
use super::focus::Focus;
use super::places::{Part, Places};
use super::select::Select;
use crate::{Control, ROOT, Stop, Used, node_id};
use native_interface::aria::{Action, Bounds, Node, NodeId, Role};
use native_interface::{Entry, Kind, focus_node, option_id};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// What the lists of one frame tell of what is in them, which the page doesn't say.
///
/// It owns that, derives nothing, and is a part of the [frame as it was shown](crate::interaction::scene::Scene).
#[derive(Default)]
pub(crate) struct Described {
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
/// It owns what the tool was last sent of each node, whether that came to it, and what it asked of nodes that aren't
/// controls. It derives the tree from the [page](Used) as each frame was shown, with [where things stand](Shown).
#[derive(Default)]
pub(crate) struct Telling {
    /// How often a tool had asked for everything by the last frame, where a [receipt](Receipt) says that it was told all of
    /// that frame.
    knows: Option<u64>,
    /// Whether a tool listens in this frame and knows nothing, or `None` where none listens.
    is_new: Option<bool>,
    /// What the tool was last sent of each node.
    sent: HashMap<NodeId, Node>,
    /// What the tool asked of nodes that aren't controls.
    asked: Vec<(Action, NodeId)>,
}

/// How a frame was shown, which the page doesn't say: where the focus is, what is open, and where all of it stands.
pub(crate) struct Shown<'a, I> {
    pub focus: &'a Focus<I>,
    pub select: &'a Select<I>,
    pub places: &'a Places<I>,
    pub fields: &'a Fields<I>,
}

/// What a tool is to be told: the nodes that have changed since it was told last, and the one with the focus.
#[must_use = "a tool that isn't told of it is told everything again in the next frame"]
pub(crate) struct Tree {
    /// The nodes that are new or others than before.
    nodes: Vec<(NodeId, Node)>,
    /// The one that has the focus.
    focus: NodeId,
    /// Whether there is more to tell in the next frame.
    pub(super) has_more: bool,
    /// The frame that it tells of.
    pub(super) frame: u64,
}

impl Tree {
    /// Has `hand` hand it to the tool, the nodes and the one with the focus, and gives the receipt for that.
    pub fn hand(self, hand: impl FnOnce(Vec<(NodeId, Node)>, NodeId)) -> Receipt {
        hand(self.nodes, self.focus);
        Receipt(self.frame)
    }
}

/// Says that the [`Tree`] of a frame was handed on, as an acknowledgment does. The frame's [end](crate::interaction::Round::end)
/// takes it, and without it the tool counts as one that knows nothing.
#[must_use = "without it a tool is told everything again in the next frame"]
pub(crate) struct Receipt(u64);

impl Receipt {
    /// Whether it is for the tree of this frame.
    pub(super) fn is_for(&self, frame: u64) -> bool {
        self.0 == frame
    }
}

/// The frame in which a list last told of its rows, which the list keeps and only hands back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ToldIn(u64);

impl Telling {
    /// Forgets what the tool asked for by the last frame, and finds whether one listens now, by how often one has asked for
    /// everything. Until this frame [ends](Self::end) nothing counts as known, so that one that is dropped on its way costs
    /// no more than telling everything again.
    pub fn start_frame(&mut self, listener: Option<u64>) {
        self.asked.clear();
        let known = self.knows.take();
        self.is_new = listener.map(|_| listener != known);
    }

    /// Takes in that the tool was told all of this frame.
    pub fn end(&mut self, listener: Option<u64>) {
        self.knows = listener;
    }

    /// Takes in what the tool asks of a node that isn't a control.
    pub fn ask(&mut self, action: Action, node: NodeId) {
        self.asked.push((action, node));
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

    /// What an accessibility tool is to be told, where one listens: every control, drawn or not, and the nodes the components
    /// described, where they have changed since it was last told.
    ///
    /// A tool tells of a live region as that comes or changes, and of nothing that is in the first tree it is given. So, as
    /// ARIA has a page do it, the first tree has each live region empty, and the frame after it what is said there.
    pub fn tell<I: Clone + PartialEq + Hash, C: Clone>(
        &mut self,
        page: &Used<'_, I, C>,
        described: Described,
        shown: &Shown<'_, I>,
        frame: u64,
    ) -> Option<Tree> {
        let &Shown {
            focus,
            select,
            places,
            fields,
        } = shown;
        let Described { mut nodes, lists } = described;
        let is_new = self.is_new?;
        if is_new {
            self.sent.clear();
        }
        // A tool's library ends the program over a node in two places, and names may come from a service.
        let mut seen = HashSet::from([ROOT]);
        let mut window = Node::new(Role::Window);
        if !page.title.is_empty() {
            window.label = Some(page.title.clone());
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
                Entry::Scrolls(_) => {}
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
        let focused = focus.id();
        let focused = focused.map(|id| focus_node(id, page.find(id).as_ref()));
        let active = select.active(focus);
        let focused = active.map_or(focused, |(id, active)| Some(option_id(id, active)));
        let told = root.or(focused).unwrap_or(ROOT);
        Some(Tree {
            nodes,
            focus: told,
            has_more,
            frame,
        })
    }
}

/// The node that a list's rows are in.
pub(crate) fn content_id(list: &str) -> NodeId {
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
    let options = options.iter().enumerate().map(|(index, (name, _))| {
        let mut node = Node::new(Role::Radio);
        node.label = Some(name.clone());
        node.checked = Some(*chosen == Some(index));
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
