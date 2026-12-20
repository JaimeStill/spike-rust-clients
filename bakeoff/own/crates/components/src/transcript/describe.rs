//! The conversation as accessibility tools read it: a node to each block, and to each cell of a table.

use super::Speaker;
use super::messages::{Message, Messages};
use own_markdown::{Block, Kind, Text};
use own_tree::widget::{AccessAffine, AccessCtx, AccessRect, Node, NodeId, Point, Role};

/// The nodes handed out so far. Only those that changed are described again, since a long answer grows
/// many times a second.
#[derive(Default)]
pub struct Nodes {
    column: Option<NodeId>,
    messages: Vec<(NodeId, Vec<NodeId>)>,
    /// The first message and block to describe again.
    stale: Option<(usize, usize)>,
}

impl Nodes {
    /// Notes that everything from a block on has changed.
    pub fn changed(&mut self, message: usize, block: usize) {
        let at = (message, block);
        self.stale = Some(self.stale.map_or(at, |stale| stale.min(at)));
    }

    /// Adds what changed to the update, and returns the node that holds it all.
    pub fn describe(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        messages: &Messages,
        origin: Point,
    ) -> NodeId {
        let column = *self.column.get_or_insert_with(|| {
            // A tool that has just attached needs everything.
            self.stale = Some((0, 0));
            AccessCtx::next_node_id()
        });
        while self.messages.len() < messages.all.len() {
            let id = AccessCtx::next_node_id();
            self.messages.push((id, Vec::new()));
        }
        if let Some((first, block)) = self.stale.take() {
            for (index, message) in messages.all.iter().enumerate().skip(first) {
                let from = if index == first { block } else { 0 };
                let (id, blocks) = &mut self.messages[index];
                describe_message(ctx, message, messages.width, *id, blocks, from);
            }
        }
        let mut node = Node::new(Role::GenericContainer);
        node.set_transform(AccessAffine::translate((origin.x, origin.y)));
        node.set_children(self.messages.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        ctx.tree_update().nodes.push((column, node));
        column
    }
}

fn describe_message(
    ctx: &mut AccessCtx<'_>,
    message: &Message,
    width: f64,
    id: NodeId,
    blocks: &mut Vec<NodeId>,
    from: usize,
) {
    blocks.truncate(message.blocks.len());
    while blocks.len() < message.blocks.len() {
        blocks.push(AccessCtx::next_node_id());
    }
    for (index, block) in message.document.blocks().iter().enumerate().skip(from) {
        let shaped = &message.blocks[index];
        let origin = message.origin(index);
        let mut node = describe_block(ctx, block);
        node.set_bounds(AccessRect::new(
            origin.x,
            origin.y,
            width,
            origin.y + shaped.height,
        ));
        if message.speaker == Speaker::Refusal {
            node.set_role(Role::Alert);
            node.clear_value();
            node.set_label(joined(block));
        }
        ctx.tree_update().nodes.push((blocks[index], node));
    }
    let mut node = Node::new(Role::Article);
    node.set_label(match message.speaker {
        Speaker::Person => "You",
        Speaker::Answer => "Answer",
        Speaker::Refusal => "Refusal",
    });
    node.set_transform(AccessAffine::translate((0.0, message.top)));
    node.set_bounds(AccessRect::new(0.0, 0.0, width, message.height));
    node.set_children(blocks.clone());
    ctx.tree_update().nodes.push((id, node));
}

fn describe_block(ctx: &mut AccessCtx<'_>, block: &Block) -> Node {
    let mut node = match &block.kind {
        Kind::Heading(level, text) => {
            let mut node = Node::new(Role::Heading);
            node.set_level(usize::from(*level));
            node.set_label(text.as_str());
            return node;
        }
        Kind::Table { rows, .. } => return describe_table(ctx, rows),
        Kind::Rule => return Node::new(Role::Splitter),
        Kind::Code { .. } => Node::new(Role::Code),
        Kind::Paragraph(_) if block.marker.is_some() => Node::new(Role::ListItem),
        Kind::Paragraph(_) if block.quotes > 0 => Node::new(Role::Blockquote),
        Kind::Paragraph(_) => Node::new(Role::Paragraph),
    };
    let mut label = Node::new(Role::Label);
    label.set_value(joined(block));
    let id = AccessCtx::next_node_id();
    ctx.tree_update().nodes.push((id, label));
    node.set_children([id]);
    node
}

fn describe_table(ctx: &mut AccessCtx<'_>, rows: &[Vec<Text>]) -> Node {
    let mut table = Node::new(Role::Table);
    table.set_row_count(rows.len());
    table.set_column_count(rows.first().map_or(0, Vec::len));
    for (index, cells) in rows.iter().enumerate() {
        let mut row = Node::new(Role::Row);
        for (column, text) in cells.iter().enumerate() {
            let mut cell = Node::new(if index == 0 {
                Role::ColumnHeader
            } else {
                Role::Cell
            });
            cell.set_label(text.as_str());
            cell.set_row_index(index);
            cell.set_column_index(column);
            let id = AccessCtx::next_node_id();
            ctx.tree_update().nodes.push((id, cell));
            row.push_child(id);
        }
        let id = AccessCtx::next_node_id();
        ctx.tree_update().nodes.push((id, row));
        table.push_child(id);
    }
    table
}

fn joined(block: &Block) -> String {
    let texts: Vec<&str> = block.texts().map(Text::as_str).collect();
    let code = matches!(block.kind, Kind::Code { .. });
    texts.join(if code { "\n" } else { " " })
}
