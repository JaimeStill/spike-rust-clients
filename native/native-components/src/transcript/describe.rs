//! A block as an accessibility tool reads it.

use super::shaped::Shaped;
use native_markdown::{Block, Kind, Text};
use native_toolkit::accesskit::{Action, Node, NodeId, Role};
use native_toolkit::{Rect, node_id};
use std::ops::Range;

/// A block to describe.
pub struct Describing<'a> {
    /// The block's node.
    pub id: NodeId,
    /// The node of the link that stands at a place in the source.
    pub link: &'a dyn Fn(usize) -> NodeId,
    pub block: &'a Block,
    /// What it is laid out as, where it's in view.
    pub shaped: Option<&'a Shaped>,
    /// Gets the nodes inside it.
    pub nodes: &'a mut Vec<(NodeId, Node)>,
}

impl Describing<'_> {
    pub fn block(mut self) -> Node {
        let block = self.block;
        let marked = usize::from(block.marker.is_some());
        match &block.kind {
            Kind::Heading(level, text) => {
                let mut node = Node::new(Role::Heading);
                node.set_level(usize::from(*level));
                node.set_label(text.as_str());
                node.set_children(self.links(marked, text));
                node
            }
            Kind::Table { rows, .. } => self.table(marked, rows),
            Kind::Rule => Node::new(Role::Splitter),
            Kind::Image { words, .. } => {
                let mut node = Node::new(Role::Image);
                node.set_label(words.as_str());
                node.set_children(self.links(marked, words));
                node
            }
            Kind::Code { lines, .. } => {
                let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
                let mut node = Node::new(Role::Code);
                node.set_children([self.label(0, &lines.join("\n"))]);
                node
            }
            Kind::Paragraph(text) => {
                let mut node = Node::new(if marked > 0 {
                    Role::ListItem
                } else if block.quotes > 0 {
                    Role::Blockquote
                } else {
                    Role::Paragraph
                });
                node.set_children(self.pieces(marked, text));
                node
            }
        }
    }

    fn label(&mut self, number: usize, text: &str) -> NodeId {
        let id = node_id(&(self.id.0, "part", number));
        let mut node = Node::new(Role::Label);
        node.set_value(text);
        self.nodes.push((id, node));
        id
    }

    /// The text around its links, and the links.
    fn pieces(&mut self, index: usize, text: &Text) -> Vec<NodeId> {
        let marker = self.block.marker.as_ref().filter(|_| index > 0);
        let mut before = marker.map_or_else(String::new, |marker| marker.as_str().to_owned() + " ");
        let mut children = Vec::new();
        let mut at = 0;
        for (range, target, source) in links(text) {
            before += &text.as_str()[at..range.start];
            at = range.end;
            if !before.is_empty() {
                children.push(self.label(children.len(), &std::mem::take(&mut before)));
            }
            children.push(self.link(index, text, range, target, source));
        }
        before += &text.as_str()[at..];
        if !before.is_empty() {
            children.push(self.label(children.len(), &before));
        }
        children
    }

    fn links(&mut self, index: usize, text: &Text) -> Vec<NodeId> {
        links(text)
            .into_iter()
            .map(|(range, target, source)| self.link(index, text, range, target, source))
            .collect()
    }

    fn link(
        &mut self,
        index: usize,
        text: &Text,
        range: Range<usize>,
        target: &str,
        source: usize,
    ) -> NodeId {
        let id = (self.link)(source);
        let mut node = Node::new(Role::Link);
        node.set_label(&text.as_str()[range.clone()]);
        node.set_url(target);
        node.add_action(Action::Click);
        node.add_action(Action::Focus);
        if let Some(shaped) = self.shaped {
            let rects = shaped.rects(index, &range);
            if let Some(whole) = rects.into_iter().reduce(Rect::join) {
                node.set_bounds(whole.into());
            }
        }
        self.nodes.push((id, node));
        id
    }

    fn table(&mut self, marked: usize, rows: &[Vec<Text>]) -> Node {
        let columns = rows.first().map_or(0, Vec::len);
        let mut table = Node::new(Role::Table);
        table.set_row_count(rows.len());
        table.set_column_count(columns);
        for (index, cells) in rows.iter().enumerate() {
            let mut row = Node::new(Role::Row);
            row.set_row_index(index);
            for (column, text) in cells.iter().enumerate() {
                let number = marked + index * columns + column;
                let mut cell = Node::new(if index == 0 {
                    Role::ColumnHeader
                } else {
                    Role::Cell
                });
                cell.set_label(text.as_str());
                cell.set_row_index(index);
                cell.set_column_index(column);
                cell.set_children(self.links(number, text));
                if let Some(area) = self.shaped.and_then(|shaped| shaped.area(number)) {
                    cell.set_bounds(area.into());
                }
                let id = node_id(&(self.id.0, "cell", number));
                self.nodes.push((id, cell));
                row.push_child(id);
            }
            let id = node_id(&(self.id.0, "row", index));
            self.nodes.push((id, row));
            table.push_child(id);
        }
        table
    }
}

/// The links in a text: where each is, what it leads to, and where it stands in the source.
fn links(text: &Text) -> Vec<(Range<usize>, &str, usize)> {
    let mut links: Vec<(Range<usize>, &str, usize)> = Vec::new();
    for (range, look) in text.spans() {
        let Some(link) = &look.link else {
            continue;
        };
        match links.last_mut() {
            Some((whole, _, source)) if *source == link.source => whole.end = range.end,
            _ => links.push((range.clone(), &link.target, link.source)),
        }
    }
    links
}
