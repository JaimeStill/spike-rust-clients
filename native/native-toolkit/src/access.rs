//! A list's rows as accessibility tools read them, in view or not.
//!
//! Only what changed is told. A frame tells the rows in view, then a share of the others, from the view outwards, until all
//! are told: where some aren't yet, a node says so, so that no tool meets an end that isn't one. Rows stand in parts, and
//! parts in larger ones, so that no node has many children. Where most rows moved, a few are told of their new place in
//! each frame.

use crate::list::Row;
use crate::{Lines, List, Many, Rect, Ui, node_id};
use native_controls::aria::{Bounds, Node, NodeId, Role};
use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

/// How many rows, or parts of them, stand in one node. AccessKit compares every child of a node that changed with every
/// other, which takes milliseconds for thousands of them.
const TOGETHER: usize = 32;
/// How many groups, and parts of them, a frame tells the new places of.
const SPANS: usize = 8;
/// How many rows that are controls a frame tells anew, beside those in view.
const CONTROLS: usize = 32;
/// How many nodes a frame tells of rows out of view before it leaves the others to the next.
const NODES: usize = 512;
/// How many rows out of view a frame looks at.
const LOOKS: usize = 4096;
/// What stands for the rows that a tool isn't told of yet.
const MORE: &str = "More of it follows in a moment.";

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
    /// What each part of a group is to a tool.
    pub part: Role,
    /// What each part of the rows is that are joined to this one, where they are many. A tool's library sees through a plain
    /// node and compares all that is in those of one, so it is another.
    pub run: &'a dyn Fn(usize) -> Role,
    /// How many rows a frame tells the new places of, beside those in view.
    pub moving: usize,
}

/// What has been told of a list.
#[derive(Default)]
pub(crate) struct Teller {
    /// The frame it was last told in.
    last: Option<u64>,
    /// The parts of each group, and those of the rows that are joined to one, by its number.
    groups: Vec<Parts>,
    runs: HashMap<usize, Parts>,
    content: Option<(f32, f64, usize, usize)>,
    /// The rows that this pass has looked at, while one goes on, and the first that it has to.
    pass: Option<(Range<usize>, usize)>,
    /// The first row that may stand elsewhere than it did when it was looked at, so that another pass has to come over it
    /// and those after it. No row before it can: an answer that streams at the end of a long list costs no walk over it.
    due: Option<usize>,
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

/// What stands in one node, and where it starts and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    /// How many nodes are in it, and whether some that belong there aren't told yet.
    count: usize,
    is_partial: bool,
    top: f64,
    bottom: f64,
    width: f64,
}

impl Teller {
    /// Has the rows from this one on looked at again.
    pub fn look_again(&mut self, from: usize) {
        self.due = Some(self.due.map_or(from, |due| due.min(from)));
    }
}

impl Span {
    /// Whether the same nodes are in it as in another, wherever they are.
    fn holds_as(&self, other: &Self) -> bool {
        (self.count, self.is_partial) == (other.count, other.is_partial)
    }
}

/// The parts that rows stand in, each with [`TOGETHER`] of them, then the parts of those, until few are left: what was told
/// of each, if any.
#[derive(Default)]
struct Parts {
    levels: Vec<Vec<Option<Span>>>,
    whole: Option<Span>,
}

impl Parts {
    /// Makes room for the parts of this many rows, with one level at least where `is_nested`.
    fn fit(&mut self, rows: usize, is_nested: bool) {
        let mut count = rows;
        let mut level = 0;
        while count > TOGETHER || is_nested && level == 0 {
            count = count.div_ceil(TOGETHER);
            if self.levels.len() == level {
                self.levels.push(Vec::new());
            }
            self.levels[level].resize(count, None);
            level += 1;
        }
        self.levels.truncate(level);
    }

    /// Forgets every part that has a row from this one on, and has each looked at.
    fn forget(&mut self, from: usize, owner: usize, dirty: &mut BTreeSet<(usize, usize, usize)>) {
        let mut first = from;
        for (level, parts) in self.levels.iter_mut().enumerate() {
            first /= TOGETHER;
            for (part, told) in parts.iter_mut().enumerate().skip(first) {
                *told = None;
                dirty.insert((level, owner, part));
            }
        }
        self.whole = None;
    }

    /// What stands in a part of this level, over the lowest, or in all of it, at the level over the last.
    fn slots(
        &self,
        level: usize,
        part: usize,
        id: impl Fn(usize, usize) -> NodeId,
    ) -> impl Iterator<Item = Slot> {
        let below = level.checked_sub(1);
        let parts = below.and_then(|below| self.levels.get(below));
        let parts = parts.map_or(&[][..], Vec::as_slice);
        let first = part * TOGETHER;
        let parts = parts.iter().enumerate().skip(first).take(TOGETHER);
        parts.map(move |(part, told)| match told {
            Some(told) if told.count == 0 => Slot::Empty,
            Some(_) => Slot::Told(id(level - 1, part)),
            None => Slot::Untold,
        })
    }
}

/// What stands in a part: a node that was told, one that wasn't yet, or none.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Told(NodeId),
    Untold,
    Empty,
}

/// How many nodes were told of these, and whether others weren't yet.
fn told_of(slots: &[Slot]) -> (usize, bool) {
    let told = slots.iter().filter(|it| matches!(it, Slot::Told(_)));
    (told.count(), slots.contains(&Slot::Untold))
}

/// The nodes that stand in one, with another in place of each stretch that isn't told yet, which is added.
fn children(of: NodeId, slots: &[Slot], nodes: &mut Vec<(NodeId, Node)>) -> Vec<NodeId> {
    let mut all = Vec::new();
    let mut before = Slot::Empty;
    for (index, slot) in slots.iter().enumerate() {
        match slot {
            Slot::Told(id) => all.push(*id),
            Slot::Untold if before != Slot::Untold => {
                let id = node_id(&(of.0, "more", index));
                let mut node = Node::new(Role::Text);
                node.value = Some(MORE.to_owned());
                nodes.push((id, node));
                all.push(id);
            }
            Slot::Untold | Slot::Empty => {}
        }
        if *slot != Slot::Empty {
            before = *slot;
        }
    }
    all
}

/// The node that a list's rows are in.
pub(crate) fn content_id(list: &str) -> NodeId {
    node_id(&(list, "content"))
}

/// The part of a run, which is told in the node of its first row.
fn run_id(head: NodeId, level: usize, part: usize) -> NodeId {
    node_id(&(head.0, "run", level, part))
}

/// What a frame has still to tell of once its rows are.
#[derive(Default)]
struct Dirty {
    /// Parts, by their level, their group or the first row of their run, and their number.
    groups: BTreeSet<(usize, usize, usize)>,
    runs: BTreeSet<(usize, usize, usize)>,
    /// The first rows of runs, which are told with what is told of the run.
    heads: BTreeSet<usize>,
}

/// What tells of a row, and names it.
type Describe<'a, K, T> =
    &'a mut dyn FnMut(&K, Option<&T>, &mut Vec<(NodeId, Node)>) -> (Node, (f32, f32));

impl<K: Clone + PartialEq + Hash, T: Lines> List<K, T> {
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
            *teller = Teller {
                changed: Some(0),
                ..Teller::default()
            };
            for row in &mut self.rows {
                row.placed = None;
            }
        }
        teller.last = Some(frame);
        let is_changed = std::mem::replace(&mut teller.draw, self.draw) != self.draw;
        let is_busy = !ui.budget().0.is_left();
        teller.is_waiting = is_changed || is_busy && !teller.is_waiting;

        let mut nodes = Vec::new();
        let mut dirty = self.forget_changed(groups);
        self.describe_rows(groups, &id, &mut describe, &mut nodes, &mut dirty);
        self.describe_runs(groups, &id, &mut nodes, &mut dirty);
        for head in std::mem::take(&mut dirty.heads) {
            self.describe_row(head, &id, &mut describe, &mut nodes);
            dirty.groups.insert(part_of(groups, head));
        }
        self.describe_groups(groups, &id, &mut nodes, dirty.groups);
        self.describe_content(left, groups.part, &mut nodes);
        if self.teller.pass.is_some() || self.teller.due.is_some() {
            ui.backend.wake();
        }
        ui.add_nodes(self.name, nodes);
    }

    /// Forgets the parts with rows that have come, gone, or been named anew, and those after them, and has them all told in
    /// this frame, so that no node is ever in two of them.
    fn forget_changed(&mut self, groups: &Groups<'_>) -> Dirty {
        let mut dirty = Dirty::default();
        let Some(changed) = self.teller.changed.take() else {
            return dirty;
        };
        // What a pass hadn't come to is still to come to.
        let from = self.teller.pass.take().map_or(changed, |(_, first)| first);
        // The first row of a run that changed is told below, with its run.
        self.teller.look_again(from.min(changed));
        let all = &mut self.teller.groups;
        all.resize_with(groups.starts.len(), Parts::default);
        for (group, parts) in all.iter_mut().enumerate() {
            let own = rows_of(groups, group, self.rows.len());
            if own.end >= changed {
                let levels = parts.levels.len();
                parts.fit(own.len(), true);
                let is_same = levels == parts.levels.len();
                let from = if is_same {
                    changed.saturating_sub(own.start)
                } else {
                    0
                };
                parts.forget(from, group, &mut dirty.groups);
                if own.is_empty() {
                    // No part of it leads to it, as of a message that has no words yet.
                    dirty.groups.insert((parts.levels.len(), group, 0));
                }
            }
        }
        self.teller.runs.retain(|head, _| *head < changed);
        let mut next = changed.saturating_sub(1);
        while let Some(row) = self.rows.get(next) {
            let head = next - row.back as usize;
            let own = &self.rows[head];
            let more = own.more as usize;
            next = head + more + 1;
            let run = &self.rows[head..next];
            if more == 0 {
                self.teller.runs.remove(&head);
            } else if run.iter().any(|row| row.placed.is_some()) {
                let parts = self.teller.runs.entry(head).or_default();
                parts.fit(more, false);
                parts.forget(0, head, &mut dirty.runs);
                dirty.heads.insert(head);
            }
            if own.placed.is_some_and(|placed| placed.run.0 != own.more) {
                dirty.heads.insert(head);
            }
        }
        dirty
    }

    /// Tells the rows in view, and as many of the others as a frame has room for, from the view outwards.
    fn describe_rows(
        &mut self,
        groups: &Groups<'_>,
        id: &impl Fn(&K) -> NodeId,
        describe: Describe<'_, K, T>,
        nodes: &mut Vec<(NodeId, Node)>,
        dirty: &mut Dirty,
    ) {
        let shown = self.shown.start..self.shown.end.min(self.rows.len());
        let mut others = if self.teller.is_waiting {
            0
        } else {
            groups.moving
        };
        for row in shown.clone() {
            dirty.groups.insert(part_of(groups, row));
            self.look_at(row, &mut others, id, describe, nodes, dirty);
        }
        let is_near = |pass: &Range<usize>| pass.start <= shown.start && shown.end <= pass.end;
        let (mut pass, first) = match self.teller.pass.take() {
            Some((pass, first)) if is_near(&pass) => (pass, first),
            Some((_, first)) => (shown, first),
            None => match self.teller.due.take() {
                Some(first) => (shown, first),
                None => return,
            },
        };
        let most = nodes.len() + NODES;
        let mut is_below = false;
        for _ in 0..LOOKS {
            is_below = pass.start <= first || pass.end < self.rows.len() && !is_below;
            if is_below && pass.end == self.rows.len() || nodes.len() >= most {
                break;
            }
            let row = if is_below {
                pass.end += 1;
                pass.end - 1
            } else {
                pass.start -= 1;
                pass.start
            };
            dirty.groups.insert(part_of(groups, row));
            self.look_at(row, &mut others, id, describe, nodes, dirty);
        }
        let is_over = pass.start <= first && pass.end == self.rows.len();
        self.teller.pass = (!is_over).then_some((pass, first));
    }

    /// Where a row is, from the one whose node it is in or from the top of everything, how far from its own top the last that
    /// is joined to it ends, and whether what is in it stands where a tool was told.
    fn stands(&self, index: usize) -> (f64, f32, bool) {
        let row = &self.rows[index];
        let head = &self.rows[index - row.back as usize];
        let top = row.top - if row.back > 0 { head.top } else { 0.0 };
        let end = &self.rows[index + row.more as usize];
        let run_end = if row.more == 0 {
            row.height
        } else {
            (end.top - row.top) as f32 + end.height
        };
        let is_seen = self.shown.contains(&index);
        let width = self.width().unwrap_or(0.0);
        let is_same = row.placed.is_some_and(|placed| {
            !placed.is_stale
                && placed.height.to_bits() == row.height.to_bits()
                && placed.width.to_bits() == width.to_bits()
                && (placed.has_parts || !is_seen)
        });
        (top, run_end, is_same)
    }

    /// Tells of a row where that is another thing than was told, or leaves it to another pass.
    fn look_at(
        &mut self,
        index: usize,
        others: &mut usize,
        id: &impl Fn(&K) -> NodeId,
        describe: Describe<'_, K, T>,
        nodes: &mut Vec<(NodeId, Node)>,
        dirty: &mut Dirty,
    ) {
        let (top, run_end, is_same) = self.stands(index);
        let row = &self.rows[index];
        let (back, more) = (row.back as usize, row.more);
        let count = self.rows[index - back].more as usize;
        if back > 0 && count > TOGETHER {
            dirty.runs.insert((0, index - back, (back - 1) / TOGETHER));
        }
        if let Some(placed) = row.placed {
            let is_seen = self.shown.contains(&index);
            if is_same && !is_seen && self.unmeasured && placed.run.0 == more {
                // It moves again as the heights before it are measured, and is told once they are.
                if placed.top.to_bits() != top.to_bits()
                    || placed.run.1.to_bits() != run_end.to_bits()
                {
                    self.teller.look_again(index);
                }
                return;
            }
            if is_same && placed.top.to_bits() == top.to_bits() && placed.run.0 == more {
                if placed.run.1.to_bits() == run_end.to_bits() {
                    return;
                }
                // While heights are still measured, the end of a long run moves each frame: it is told once that is done.
                if self.unmeasured {
                    self.teller.look_again(index);
                    return;
                }
            }
            // What it says can't wait while it's in view, and what came to its run is told with it.
            let can_wait = !is_seen || self.teller.is_waiting && !placed.is_stale;
            if *others == 0 && can_wait && placed.run.0 == more {
                self.teller.look_again(index);
                return;
            }
            *others = others.saturating_sub(1);
        } else if back > 0 {
            let head = index - back;
            if count <= TOGETHER || self.rows[head].placed.is_none() {
                dirty.heads.insert(head);
            }
        }
        if more > 0 {
            dirty.heads.insert(index);
        } else {
            self.describe_row(index, id, describe, nodes);
        }
    }

    fn describe_row(
        &mut self,
        index: usize,
        id: &impl Fn(&K) -> NodeId,
        describe: Describe<'_, K, T>,
        nodes: &mut Vec<(NodeId, Node)>,
    ) {
        let (top, run_end, is_same) = self.stands(index);
        let width = self.width().unwrap_or(0.0);
        let is_seen = self.shown.contains(&index);
        let row = &self.rows[index];
        let own = id(&row.key);
        let before = nodes.len();
        let (mut node, (inset, beside)) = describe(&row.key, is_seen.then_some(&row.laid), nodes);
        if is_same {
            nodes.truncate(before);
        }
        // The node that a joined row is in is set in already.
        let across = if row.back > 0 { 0.0 } else { f64::from(inset) };
        node.offset = Some((across, top));
        node.bounds = Some(Bounds {
            left: 0.0,
            top: 0.0,
            right: f64::from(width - inset - beside),
            bottom: f64::from(run_end),
        });
        if row.more > 0 {
            let parts = self.teller.runs.get(&index);
            let parts = parts.filter(|parts| !parts.levels.is_empty());
            let slots: Vec<_> = if let Some(parts) = parts {
                let name = |level, part| run_id(own, level, part);
                parts.slots(parts.levels.len(), 0, name).collect()
            } else if row.more as usize > TOGETHER {
                vec![Slot::Untold]
            } else {
                let run = index + 1..=index + row.more as usize;
                self.rows[run].iter().map(|row| slot_of(row, id)).collect()
            };
            node.children.extend(children(own, &slots, nodes));
        }
        nodes.push((own, node));
        let row = &mut self.rows[index];
        row.placed = Some(Placed {
            top,
            height: row.height,
            width,
            run: (row.more, run_end),
            has_parts: is_seen || is_same && row.placed.is_some_and(|placed| placed.has_parts),
            is_stale: false,
        });
    }

    /// Tells of the parts of long runs, in which their rows are told.
    fn describe_runs(
        &mut self,
        groups: &Groups<'_>,
        id: &impl Fn(&K) -> NodeId,
        nodes: &mut Vec<(NodeId, Node)>,
        dirty: &mut Dirty,
    ) {
        let mut others = if self.teller.is_waiting { 0 } else { SPANS };
        let width = f64::from(self.width().unwrap_or(0.0));
        while let Some((level, head, part)) = dirty.runs.pop_first() {
            let own = id(&self.rows[head].key);
            let count = self.rows[head].more as usize;
            let parts = self.teller.runs.entry(head).or_default();
            parts.fit(count, false);
            let size = size_of(level);
            let first = head + 1 + part * size;
            let rows = &self.rows[first..(first + size).min(head + 1 + count)];
            let slots: Vec<_> = if level == 0 {
                rows.iter().map(|row| slot_of(row, id)).collect()
            } else {
                let name = |level, part| run_id(own, level, part);
                parts.slots(level, part, name).collect()
            };
            if level + 1 < parts.levels.len() {
                dirty.runs.insert((level + 1, head, part / TOGETHER));
            }
            let (count, is_partial) = told_of(&slots);
            // From the first row of the run, as its rows are.
            let above = self.rows[head].top;
            let last = rows.last().map(|row| row.top + f64::from(row.height));
            let now = (count > 0).then_some(Span {
                count,
                is_partial,
                top: rows.first().map_or(0.0, |row| row.top) - above,
                bottom: last.unwrap_or(above) - above,
                width,
            });
            let before = parts.levels[level][part];
            let is_moved = before
                .zip(now)
                .is_some_and(|(before, now)| before != now && before.holds_as(&now));
            if is_moved && others == 0 {
                self.teller.look_again(first);
                continue;
            }
            others -= usize::from(is_moved);
            parts.levels[level][part] = now;
            if level + 1 == parts.levels.len() && before.is_some() != now.is_some() {
                dirty.heads.insert(head);
            }
            if let Some(now) = now.filter(|now| before != Some(*now)) {
                let own = run_id(own, level, part);
                let mut node = Node::new((groups.run)(head));
                node.bounds = Some(Bounds {
                    left: 0.0,
                    top: now.top,
                    right: now.width,
                    bottom: now.bottom,
                });
                node.children = children(own, &slots, nodes);
                nodes.push((own, node));
            }
        }
    }

    /// Tells of the groups, and of the parts in them.
    fn describe_groups(
        &mut self,
        groups: &Groups<'_>,
        id: &impl Fn(&K) -> NodeId,
        nodes: &mut Vec<(NodeId, Node)>,
        mut dirty: BTreeSet<(usize, usize, usize)>,
    ) {
        let mut others = if self.teller.is_waiting { 0 } else { SPANS };
        let mut all = std::mem::take(&mut self.teller.groups);
        while let Some((level, group, part)) = dirty.pop_first() {
            let own = rows_of(groups, group, self.rows.len());
            let parts = &mut all[group];
            let is_whole = level == parts.levels.len();
            let size = size_of(level);
            let first = (own.start + part * size).min(own.end);
            let rows = &self.rows[first..first.saturating_add(size).min(own.end)];
            let name = |level, part| self.part_id(group, level, part);
            let slots: Vec<_> = if level == 0 {
                let slot = |row: &Row<K, T>| match row.back {
                    0 => slot_of(row, id),
                    _ => Slot::Empty,
                };
                rows.iter().map(slot).collect()
            } else {
                parts.slots(level, part, name).collect()
            };
            let known = if is_whole {
                parts.whole
            } else {
                dirty.insert((level + 1, group, part / TOGETHER));
                parts.levels[level][part]
            };
            let (count, is_partial) = told_of(&slots);
            if count == 0 && is_partial {
                continue;
            }
            let now = Span {
                count,
                is_partial,
                top: rows.first().map_or(0.0, |row| row.top),
                bottom: rows
                    .last()
                    .map_or(0.0, |row| row.top + f64::from(row.height)),
                width: f64::from(self.width().unwrap_or(0.0)),
            };
            if known == Some(now) {
                continue;
            }
            if known.is_some_and(|known| known.holds_as(&now)) {
                if others == 0 {
                    self.teller.look_again(first);
                    continue;
                }
                others -= 1;
            }
            let (own, mut node) = if is_whole {
                parts.whole = Some(now);
                (self.group_id(group), (groups.node)(group))
            } else {
                parts.levels[level][part] = Some(now);
                (name(level, part), Node::new(groups.part))
            };
            if count == 0 && !is_whole {
                // No row is in it, so it is in no group.
                continue;
            }
            node.children = children(own, &slots, nodes);
            node.bounds = Some(Bounds {
                left: 0.0,
                top: now.top,
                right: now.width,
                bottom: now.bottom,
            });
            nodes.push((own, node));
        }
        self.teller.groups = all;
    }

    /// Tells of the node that all of it is in, which moves as the list is scrolled.
    fn describe_content(&mut self, left: f32, part: Role, nodes: &mut Vec<(NodeId, Node)>) {
        let groups = self.teller.groups.iter().enumerate();
        let slots = groups.map(|(group, parts)| match parts.whole {
            Some(_) => Slot::Told(self.group_id(group)),
            None => Slot::Untold,
        });
        let slots: Vec<_> = slots.collect();
        let origin = f64::from(self.on_screen(0.0));
        let now = Some((left, origin, slots.len(), told_of(&slots).0));
        if self.teller.content == now {
            return;
        }
        self.teller.content = now;
        let own = content_id(self.name);
        let mut node = Node::new(part);
        node.offset = Some((f64::from(left), origin));
        node.children = children(own, &slots, nodes);
        nodes.push((own, node));
    }

    fn group_id(&self, group: usize) -> NodeId {
        node_id(&(self.name, "group", group))
    }

    fn part_id(&self, group: usize, level: usize, part: usize) -> NodeId {
        node_id(&(self.name, "part", group, level, part))
    }
}

/// How many rows are in a part of this level.
fn size_of(level: usize) -> usize {
    (0..=level).fold(1, |size: usize, _| size.saturating_mul(TOGETHER))
}

fn slot_of<K, T>(row: &Row<K, T>, id: &impl Fn(&K) -> NodeId) -> Slot {
    match row.placed {
        Some(_) => Slot::Told(id(&row.key)),
        None => Slot::Untold,
    }
}

/// The rows of a group, of so many in all.
fn rows_of(groups: &Groups<'_>, group: usize, count: usize) -> Range<usize> {
    let end = groups.starts.get(group + 1).copied();
    groups.starts[group]..end.unwrap_or(count)
}

/// The part that a row is in, at the lowest level: that, its group, and its number.
fn part_of(groups: &Groups<'_>, row: usize) -> (usize, usize, usize) {
    let after = groups.starts.partition_point(|start| *start <= row);
    let group = after.saturating_sub(1);
    (0, group, (row - groups.starts[group]) / TOGETHER)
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
            run: &|_| Role::Generic,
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
