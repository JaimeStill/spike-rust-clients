//! What a screen reader hears of a node, read as AccessKit's own adapters read what they are told, and not from the
//! raw values: a place in a set counted from 1, a set's size taken from its container, and a node left out where the
//! adapters leave it out.

use super::Heard;
use crate::ROOT;
use accesskit::{NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use accesskit_consumer::{FilterResult, Tree, common_filter};

/// What a tool hears of one node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// What it is.
    pub role: Role,
    /// Its name.
    pub name: String,
    /// Its place in its set and the set's size, as AT-SPI's `posinset` and `setsize` say them, where it has both.
    pub place: Option<(usize, usize)>,
    /// How deep it is in a tree, from 1. UI Automation and macOS read it; AccessKit's AT-SPI adapter doesn't yet
    /// (AccessKit issue 824).
    pub level: Option<usize>,
    /// Whether it is open, where it opens. UI Automation and macOS read it; AccessKit's AT-SPI adapter doesn't yet
    /// (AccessKit issue 824, pull request 665).
    pub expanded: Option<bool>,
    /// Whether it is the selected one, where it can be.
    pub selected: Option<bool>,
    /// Whether a tool is shown it at all: not where it, or what it is in, is hidden.
    pub is_shown: bool,
    /// Whether it says it is modal, as a dialog does that hides the rest.
    pub is_modal: bool,
}

impl Heard {
    /// What a tool hears of a node, read through AccessKit's consumer as its adapters read it, or `None` where the
    /// node isn't in the tree.
    pub fn read(&self, id: NodeId) -> Option<Reading> {
        let update = TreeUpdate {
            nodes: self
                .nodes
                .iter()
                .map(|(id, node)| (*id, node.clone()))
                .collect(),
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: self
                .focus
                .filter(|it| self.nodes.contains_key(it))
                .unwrap_or(ROOT),
        };
        let tree = Tree::new(update, true);
        let node = tree.state().node_by_tree_local_id(id, TreeId::ROOT)?;
        let position = node.position_in_set().map(|it| it + 1);
        let size = node.size_of_set_from_container(&common_filter);
        let data = node.data();
        Some(Reading {
            role: node.role(),
            name: data.label().unwrap_or_default().to_owned(),
            place: position.zip(size),
            level: node.level(),
            expanded: data.is_expanded(),
            selected: node.is_selected(),
            is_shown: common_filter(&node) != FilterResult::ExcludeSubtree,
            is_modal: node.is_modal(),
        })
    }
}
