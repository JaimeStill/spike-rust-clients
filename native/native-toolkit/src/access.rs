//! A list's rows as accessibility tools read them, in view or not.
//!
//! Only what changed is told. Rows stand in parts, and where most of them moved, a few are told of their
//! new place in each frame, those in view first.

use crate::list::Row;
use crate::{List, Many, Rect, Ui, node_id};
use native_controls::aria::{Bounds, Node, NodeId, Role};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// How many rows stand in one node. AccessKit compares every child of a node that changed with every other,
/// which takes milliseconds for thousands of them.
const TOGETHER: usize = 32;
/// How many groups, and parts of them, a frame tells the new places of.
const SPANS: usize = 1;
/// How many rows that are controls a frame tells anew, beside those in view.
const CONTROLS: usize = 32;

/// Where a row was when a tool was last told of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    top: f64,
    height: f32,
    width: f32,
    /// How many rows are joined to it, and how far from its top the last of them ends.
    run: (u32, f32),
    /// Whether it was told where the row's parts are.
    pub has_parts: bool,
    /// Whether the row may say another thing now.
    pub is_stale: bool,
}

/// How the rows of a list are grouped, such as the blocks of a message.
pub struct Groups<'a> {
    /// The first row of each group.
    pub starts: &'a [usize],
    /// What a tool is told of a group.
    pub node: &'a dyn Fn(usize) -> Node,
    /// What each run of rows in a group is to a tool.
    pub part: Role,
    /// How many rows a frame tells the new places of, beside those in view.
    pub moving: usize,
}

/// What has been told of a list.
#[derive(Default)]
pub(crate) struct Teller {
    /// The frame it was last told in.
    last: Option<u64>,
    /// Of each group, where it and each part of it are.
    groups: Vec<Vec<Span>>,
    content: Option<(f32, f64, usize)>,
    /// Whether this frame leaves new places for the next, since laying out took its time. Only a change of
    /// look does so twice in a row, which ends by itself.
    is_waiting: bool,
    draw: u64,
    /// The first row that has come, gone, or been named anew since.
    pub changed: Option<usize>,
    /// What a tree's rows were when they were last told whole, as a hash of their version and width.
    tree: Option<u64>,
    /// Where a tree's content node was last told to stand, and the rows at its top.
    placed: Option<(u32, u64)>,
    top: Vec<NodeId>,
}

/// How many nodes stand in one, and where it starts and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    count: usize,
    top: f64,
    bottom: f64,
}

/// The node that a list's rows are in.
pub(crate) fn content_id(list: &str) -> NodeId {
    node_id(&(list, "content"))
}

impl<K: Clone + PartialEq + Hash, T: Default> List<K, T> {
    /// Describes every row to accessibility tools. `describe` gives a row's node and how far it's set in at each side, and
    /// adds the nodes inside it, with places from the row's corner where it is given what was laid out.
    /// Rows start at `left`.
    pub fn describe<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        left: f32,
        groups: &Groups<'_>,
        id: impl Fn(&K) -> NodeId,
        mut describe: impl FnMut(&K, Option<&T>, &mut Vec<(NodeId, Node)>) -> (Node, (f32, f32)),
    ) {
        let (frame, listener) = ui.listener();
        let Some(is_new) = listener else {
            return;
        };
        let teller = &mut self.teller;
        // A tool that has just come knows nothing, and neither does one for which the list was gone.
        if is_new || teller.last.is_none_or(|last| last + 1 != frame) {
            *teller = Teller::default();
            for row in &mut self.rows {
                row.placed = None;
            }
        }
        teller.last = Some(frame);
        let is_changed = std::mem::replace(&mut teller.draw, self.draw) != self.draw;
        let is_busy = !ui.budget().0.is_left();
        teller.is_waiting = is_changed || is_busy && !teller.is_waiting;

        let mut nodes = Vec::new();
        let origin = f64::from(self.on_screen(0.0));
        let content = Some((left, origin, groups.starts.len()));
        if self.teller.content != content {
            self.teller.content = content;
            let mut node = Node::new(groups.part);
            node.offset = Some((f64::from(left), origin));
            let ids = (0..groups.starts.len()).map(|group| self.group_id(group));
            node.children = ids.collect::<Vec<_>>();
            nodes.push((content_id(self.name), node));
        }
        let are_left = self.describe_rows(groups.moving, &id, &mut describe, &mut nodes);
        if self.describe_groups(groups, &id, &mut nodes) || are_left {
            ui.backend.wake();
        }
        ui.add_nodes(self.name, nodes);
    }

    /// Returns whether some have moved and weren't told of.
    fn describe_rows(
        &mut self,
        moving: usize,
        id: &impl Fn(&K) -> NodeId,
        describe: &mut impl FnMut(&K, Option<&T>, &mut Vec<(NodeId, Node)>) -> (Node, (f32, f32)),
        nodes: &mut Vec<(NodeId, Node)>,
    ) -> bool {
        let width = self.width().unwrap_or(0.0);
        let shown = self.shown.clone();
        let is_waiting = self.teller.is_waiting;
        let mut others = if is_waiting { 0 } else { moving };
        let mut are_left = false;
        let rest = (0..self.rows.len()).filter(|index| !shown.contains(index));
        // While heights are still measured, the end of a long run moves each frame: it is told once that is done.
        let is_at_rest = !self.unmeasured;
        let joined =
            |rows: &[Row<K, T>], index: usize| rows.get(index).is_some_and(|row| row.joins);
        // The first row of the run that the row before was in.
        let mut last = (usize::MAX, 0);
        for index in shown.clone().chain(rest) {
            let is_seen = shown.contains(&index);
            let rows = &self.rows;
            let is_joined = joined(rows, index);
            let head = if !is_joined {
                index
            } else if last.0.wrapping_add(1) == index {
                last.1
            } else {
                let mut above = (0..index).rev();
                above.find(|row| !joined(rows, *row)).unwrap_or(index)
            };
            last = (index, head);
            let (count, run_end) = if is_joined || !joined(rows, index + 1) {
                (0, rows[index].height)
            } else {
                let count = (index + 1..).take_while(|row| joined(rows, *row)).count();
                let end = &rows[index + count];
                (count, (end.top - rows[index].top) as f32 + end.height)
            };
            let told_count = u32::try_from(count).unwrap_or(u32::MAX);
            // A joined row stands in the first one's node, and is told from there.
            let top = rows[index].top - if is_joined { rows[head].top } else { 0.0 };
            let row = &mut self.rows[index];
            // Whether what is in it stands where it did, which is told from the row's own corner.
            let is_same = row.placed.is_some_and(|placed| {
                !placed.is_stale
                    && placed.height.to_bits() == row.height.to_bits()
                    && placed.width.to_bits() == width.to_bits()
                    && (placed.has_parts || !is_seen)
            });
            let has_ended = |placed: Placed| placed.run.1.to_bits() == run_end.to_bits();
            let is_there = |placed: Placed| {
                placed.top.to_bits() == top.to_bits() && placed.run.0 == told_count
            };
            if is_same && row.placed.is_some_and(is_there) {
                if row.placed.is_some_and(has_ended) {
                    continue;
                }
                if !is_at_rest {
                    are_left = true;
                    continue;
                }
            }
            if let Some(placed) = row.placed {
                // What it says can't wait while it's in view, and what came to its run is told with it.
                let can_wait = !is_seen || is_waiting && !placed.is_stale;
                let can_wait = can_wait && placed.run.0 == told_count;
                if others == 0 && can_wait {
                    are_left = true;
                    continue;
                }
                others = others.saturating_sub(1);
            }
            let laid = is_seen.then_some(&row.laid);
            let before = nodes.len();
            let (mut node, (inset, beside)) = describe(&row.key, laid, nodes);
            if is_same {
                nodes.truncate(before);
            }
            // The node that a joined row is in is set in already.
            let across = if is_joined { 0.0 } else { f64::from(inset) };
            node.offset = Some((across, top));
            let size = (f64::from(width - inset - beside), f64::from(run_end));
            let run = &self.rows[index + 1..=index + count];
            node.children.extend(run.iter().map(|row| id(&row.key)));
            let row = &mut self.rows[index];
            node.bounds = Some(Bounds {
                left: 0.0,
                top: 0.0,
                right: size.0,
                bottom: size.1,
            });
            nodes.push((id(&row.key), node));
            row.placed = Some(Placed {
                top,
                height: row.height,
                width,
                run: (told_count, run_end),
                has_parts: is_seen || is_same && row.placed.is_some_and(|placed| placed.has_parts),
                is_stale: false,
            });
        }
        are_left
    }

    /// Returns whether some have moved and weren't told of.
    fn describe_groups(
        &mut self,
        groups: &Groups<'_>,
        id: &impl Fn(&K) -> NodeId,
        nodes: &mut Vec<(NodeId, Node)>,
    ) -> bool {
        let width = f64::from(self.width().unwrap_or(0.0));
        let changed = self.teller.changed.take().unwrap_or(usize::MAX);
        let mut others = if self.teller.is_waiting { 0 } else { SPANS };
        let mut are_left = false;
        let mut all = std::mem::take(&mut self.teller.groups);
        all.resize(groups.starts.len(), Vec::new());
        for (group, known) in all.iter_mut().enumerate() {
            let start = groups.starts[group];
            let end = groups.starts.get(group + 1).copied();
            let own = start..end.unwrap_or(self.rows.len());
            let parts = own.len().div_ceil(TOGETHER);
            let part_of = |part: usize| {
                let first = own.start + part * TOGETHER;
                first..own.end.min(first + TOGETHER)
            };
            let own_rows = |part: usize| {
                let rows = self.rows[part_of(part)].iter();
                rows.filter(|row| !row.joins)
            };
            let has_rows = |part: &usize| own_rows(*part).next().is_some();
            // Its name may be another now where a row of it is, or where another group came before it.
            let is_changed = own.end > changed;
            // How many are in it is another number only then, and isn't counted in each frame.
            let told_of = |known: &[Span], number: usize, is_changed: bool| {
                let told = known.get(number).filter(|_| !is_changed);
                told.map(|told| told.count)
            };
            let count = told_of(known, 0, is_changed);
            let count = count.unwrap_or_else(|| (0..parts).filter(has_rows).count());
            let whole = span(count, &self.rows[own.clone()]);
            let mut tell = |known: &mut Vec<Span>,
                            number: usize,
                            now: Span,
                            is_changed: bool,
                            node: &dyn Fn() -> _| {
                let told = known.get(number).copied();
                if told == Some(now) && !is_changed {
                    return;
                }
                if now.count == 0 && number > 0 {
                    // No row is in it, so it is in no group.
                    match known.get_mut(number) {
                        Some(known) => *known = now,
                        None => known.push(now),
                    }
                    return;
                }
                if told.is_some_and(|told| told.count == now.count) && !is_changed {
                    if others == 0 {
                        are_left = true;
                        return;
                    }
                    others -= 1;
                }
                match known.get_mut(number) {
                    Some(known) => *known = now,
                    None => known.push(now),
                }
                let (id, mut node): (NodeId, Node) = node();
                node.bounds = Some(Bounds {
                    left: 0.0,
                    top: now.top,
                    right: width,
                    bottom: now.bottom,
                });
                nodes.push((id, node));
            };
            tell(known, 0, whole, is_changed, &|| {
                let mut node = (groups.node)(group);
                let ids = (0..parts)
                    .filter(has_rows)
                    .map(|part| self.part_id(group, part));
                node.children = ids.collect::<Vec<_>>();
                (self.group_id(group), node)
            });
            for part in 0..parts {
                let range = part_of(part);
                let rows = &self.rows[range.clone()];
                let is_changed = range.end > changed;
                let count = told_of(known, part + 1, is_changed);
                let count = count.unwrap_or_else(|| own_rows(part).count());
                tell(known, part + 1, span(count, rows), is_changed, &|| {
                    let mut node = Node::new(groups.part);
                    let ids = own_rows(part).map(|row| id(&row.key));
                    node.children = ids.collect::<Vec<_>>();
                    (self.part_id(group, part), node)
                });
            }
            known.truncate(parts + 1);
        }
        self.teller.groups = all;
        are_left
    }

    fn group_id(&self, group: usize) -> NodeId {
        node_id(&(self.name, "group", group))
    }

    fn part_id(&self, group: usize, part: usize) -> NodeId {
        node_id(&(self.name, "part", group, part))
    }
}

impl<K: Clone + PartialEq + Hash, T> List<K, Option<Rc<T>>> {
    /// Tells of a list whose every row is a control.
    pub(crate) fn describe_controls<C>(
        &mut self,
        ui: &mut Ui<'_, K>,
        many: &dyn Many<K, C>,
        inset: f32,
    ) {
        if many.nests() {
            self.describe_tree(ui, many);
            return;
        }
        let groups = Groups {
            starts: &[0],
            node: &|_| Node::new(Role::Generic),
            part: Role::Generic,
            moving: CONTROLS,
        };
        let left = self.view.left;
        self.describe(ui, left, &groups, node_id, |key, _, _| {
            let index = many.index(key);
            let node = index.map(|index| many.control(index).node());
            (node.unwrap_or_default(), (inset, inset))
        });
    }
}

/// A row whose children are being told, and the group they are told in.
struct Parent {
    id: NodeId,
    node: Node,
    top: f64,
    children: Vec<NodeId>,
    /// How many there are in the set, as the first of them says.
    size: Option<usize>,
}

impl<K: Clone + PartialEq + Hash, T> List<K, Option<Rc<T>>> {
    /// Tells of the rows of a tree by WAI-ARIA's tree view: each row's children in a group inside it, which says how
    /// many they are, since AccessKit's adapters read the size of a set from its container and not from its
    /// members. The whole tree is told again when its rows change, or a row in view moves, or a row out of view has
    /// moved once the list is at rest, so that no row is ever told without the group it is in; scrolling tells the
    /// content node alone.
    fn describe_tree<C>(&mut self, ui: &mut Ui<'_, K>, many: &dyn Many<K, C>) {
        let (frame, listener) = ui.listener();
        let Some(is_new) = listener else {
            return;
        };
        let is_known = !is_new && self.teller.last.is_some_and(|last| last + 1 == frame);
        self.teller.last = Some(frame);
        let width = self.width().unwrap_or(0.0);
        let left = self.view.left;
        let origin = f64::from(self.on_screen(0.0));
        let placed = (left.to_bits(), origin.to_bits());
        let mut hasher = DefaultHasher::new();
        (many.version(), width.to_bits()).hash(&mut hasher);
        let shape = hasher.finish();
        // A row has moved since it was told where it stands.
        let has_moved = |row: &Row<K, Option<Rc<T>>>| {
            row.placed.is_none_or(|placed| {
                placed.top.to_bits() != row.top.to_bits()
                    || placed.height.to_bits() != row.height.to_bits()
            })
        };
        let rows = &self.rows;
        let is_seen_moved = self
            .shown
            .clone()
            .any(|index| rows.get(index).is_some_and(has_moved));
        // While the list lays out what is out of view, the rows there move each frame: they are told where they
        // stand once it is done, and the tree isn't told whole for each, which costs every row each time.
        let is_at_rest = !self.unmeasured && !self.moved;
        let is_whole = !is_known
            || self.teller.tree != Some(shape)
            || is_seen_moved
            || is_at_rest && rows.iter().any(has_moved);
        if !is_whole {
            // Scrolling moves the content node alone, which carries where the rows are.
            let mut nodes = Vec::new();
            if self.teller.placed != Some(placed) {
                self.teller.placed = Some(placed);
                let mut content = Node::new(Role::Generic);
                content.offset = Some((f64::from(left), origin));
                content.children = self.teller.top.clone();
                nodes.push((content_id(self.name), content));
            }
            ui.add_nodes(self.name, nodes);
            return;
        }
        self.teller.tree = Some(shape);
        self.teller.placed = Some(placed);
        for row in &mut self.rows {
            row.placed = Some(Placed {
                top: row.top,
                height: row.height,
                width,
                run: (0, row.height),
                has_parts: true,
                is_stale: false,
            });
        }
        let mut nodes = Vec::new();
        let mut top = Vec::new();
        let mut open: Vec<Parent> = Vec::new();
        let name = self.name;
        let finish = |parent: Parent, nodes: &mut Vec<(NodeId, Node)>| {
            let Parent {
                id,
                mut node,
                top,
                children,
                size,
            } = parent;
            if !children.is_empty() {
                let group = node_id(&(name, "children", id.0));
                let mut inside = Node::new(Role::Group);
                // The group stands where the list does, so that its rows are placed as all the others are.
                inside.offset = Some((0.0, -top));
                inside.children = children;
                if let Some(size) = size {
                    inside.size = Some(size);
                }
                node.children.push(group);
                nodes.push((group, inside));
            }
            nodes.push((id, node));
        };
        for row in &self.rows {
            // A row is told as its own key's control, whatever its place in the list.
            let Some(index) = many.index(&row.key) else {
                continue;
            };
            let control = many.control(index);
            let branch = control.branch.unwrap_or_default();
            while open.len() >= branch.level.max(1) {
                if let Some(parent) = open.pop() {
                    finish(parent, &mut nodes);
                }
            }
            let id = node_id(&row.key);
            match open.last_mut() {
                Some(parent) => {
                    parent.children.push(id);
                    parent.size = parent.size.or(Some(branch.siblings));
                }
                None => top.push(id),
            }
            let mut node = control.node();
            node.offset = Some((0.0, row.top));
            let size = (f64::from(width), f64::from(row.height));
            node.bounds = Some(Bounds {
                left: 0.0,
                top: 0.0,
                right: size.0,
                bottom: size.1,
            });
            open.push(Parent {
                id,
                node,
                top: row.top,
                children: Vec::new(),
                size: None,
            });
        }
        while let Some(parent) = open.pop() {
            finish(parent, &mut nodes);
        }
        let mut content = Node::new(Role::Generic);
        content.offset = Some((f64::from(left), origin));
        content.children = top.clone();
        self.teller.top = top;
        nodes.push((content_id(self.name), content));
        ui.add_nodes(self.name, nodes);
    }
}

fn span<K, T>(count: usize, rows: &[Row<K, T>]) -> Span {
    let bottom = |row: &Row<K, T>| row.top + f64::from(row.height);
    Span {
        count,
        top: rows.first().map_or(0.0, |row| row.top),
        bottom: rows.last().map_or(0.0, bottom),
    }
}

impl From<Rect> for Bounds {
    fn from(rect: Rect) -> Self {
        Self {
            left: f64::from(rect.left),
            top: f64::from(rect.top),
            right: f64::from(rect.right),
            bottom: f64::from(rect.bottom),
        }
    }
}
