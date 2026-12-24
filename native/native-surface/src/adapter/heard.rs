//! What an accessibility tool hears of a window, for a test to read: every update applied one over the other, as
//! AccessKit's own adapters do it.

use super::{HeardNode, ROOT, Update, accesskit_id, aria_role};
use accesskit as ak;
use native_interface::aria::{NodeId, Role};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// What an accessibility tool knows.
#[derive(Debug)]
pub struct Heard {
    /// The same, as the system's own library has it, unless a test measures memory.
    listener: Option<Listener>,
    /// Every node it was ever told of, as the backend handed it over last.
    pub nodes: HashMap<NodeId, HeardNode>,
    /// What has the focus.
    pub focus: Option<NodeId>,
    /// How many nodes it has been sent, over every update: what the system's adapter has had to read.
    pub sent: usize,
    /// How long taking all that over, and checking it, took: a test's own time, and no part of a frame that is measured.
    pub spent: Duration,
}

impl Default for Heard {
    fn default() -> Self {
        Self {
            listener: Some(Listener::default()),
            nodes: HashMap::new(),
            focus: None,
            sent: 0,
            spent: Duration::ZERO,
        }
    }
}

impl Heard {
    /// Keeps no tree of AccessKit's from here on, which takes more than what a test of memory measures.
    pub fn keep_no_tree(&mut self) {
        self.listener = None;
    }

    /// What the system's adapter has announced, in order: each live node's name as it came or changed, and nothing of the
    /// first tree it was given.
    pub fn announced(&self) -> &[String] {
        self.listener.as_ref().map_or(&[], Listener::announced)
    }

    /// Takes over what it's told, and forgets what is in the tree no more, as the system does.
    ///
    /// # Panics
    ///
    /// If it's told of a node that isn't in the tree, or not of one that is. The system ends the program for it.
    pub fn hear(&mut self, update: &Update) {
        let began = Instant::now();
        // What is wrong is said by name here, before AccessKit panics over it.
        self.take_over(update);
        if let Some(listener) = &mut self.listener {
            listener.hear(update);
        }
        self.spent += began.elapsed();
    }

    fn take_over(&mut self, update: &Update) {
        self.focus = Some(update.focus());
        if !self.nodes.contains_key(&ROOT) {
            // What was there before the toolkit had said anything is the backend's own.
            self.nodes.clear();
        }
        let mut told = Vec::new();
        let mut named = HashSet::new();
        let mut is_less = false;
        for (id, node) in update.nodes() {
            self.sent += 1;
            let old = self.nodes.get(&id);
            is_less |= old.is_some_and(|old| {
                let now: HashSet<_> = node.children.iter().collect();
                old.children.iter().any(|child| !now.contains(child))
            });
            named.extend(node.children.iter().copied());
            told.push((id, old.is_some()));
            self.nodes.insert(id, node);
        }
        if !self.nodes.contains_key(&ROOT) {
            return;
        }
        for &(id, was_there) in &told {
            let is_there = was_there || id == ROOT || named.contains(&id);
            assert!(
                is_there,
                "accessibility: {id:?} is told of, and isn't in the tree"
            );
        }
        for id in named {
            let is_there = self.nodes.contains_key(&id);
            assert!(
                is_there,
                "accessibility: {id:?} is in the tree, and isn't told of"
            );
        }
        // Looking through all of it takes long, and is needed only where something was taken out.
        if is_less {
            let reached = self.reached();
            let reached = reached.unwrap_or_else(|fault| panic!("accessibility: {fault}"));
            for (id, _) in told {
                // AccessKit forgets it with what it was in, or not, by the order of the update's nodes, and ends the program
                // over it then or at the next update.
                assert!(
                    reached.contains(&id),
                    "accessibility: {id:?}, a {:?}, is told of as what it was in goes",
                    self.nodes[&id].role
                );
            }
            self.nodes.retain(|id, _| reached.contains(id));
        }
    }

    /// Every node that can be reached from the window.
    ///
    /// # Errors
    ///
    /// The first that can't be, since a tool wasn't told of it, or that is in two places.
    pub fn reached(&self) -> Result<HashSet<NodeId>, String> {
        let mut reached = HashSet::new();
        let mut left = vec![ROOT];
        while let Some(id) = left.pop() {
            if !reached.insert(id) {
                return Err(format!("{id:?} is in two places"));
            }
            match self.nodes.get(&id) {
                Some(node) => left.extend(node.children.iter().copied()),
                None => return Err(format!("{id:?} is named as a child, and isn't told of")),
            }
        }
        Ok(reached)
    }
}

/// What a tool hears of a node, read as AccessKit's own adapters read what they are told: a place in a set counted
/// from 1, a set's size taken from its container, and a node left out where the adapters leave it out.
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

/// What a tool hears of node `id`, of all it has been told, read through AccessKit's consumer as its adapters read
/// it, from the nodes the backend handed over and not from a translation of them, or `None` where the node isn't in the tree.
#[must_use]
pub fn read(heard: &Heard, id: NodeId) -> Option<Reading> {
    use accesskit_consumer::{FilterResult, Tree, common_filter};
    let nodes = heard.nodes.iter();
    let update = ak::TreeUpdate {
        nodes: nodes
            .map(|(id, node)| (accesskit_id(*id), node.theirs.clone()))
            .collect(),
        tree: Some(ak::TreeInfo::new(accesskit_id(ROOT))),
        tree_id: ak::TreeId::ROOT,
        focus: accesskit_id(
            heard
                .focus
                .filter(|it| heard.nodes.contains_key(it))
                .unwrap_or(ROOT),
        ),
    };
    let tree = Tree::new(update, true);
    let node = tree
        .state()
        .node_by_tree_local_id(accesskit_id(id), ak::TreeId::ROOT)?;
    let position = node.position_in_set().map(|it| it + 1);
    let size = node.size_of_set_from_container(&common_filter);
    let data = node.data();
    Some(Reading {
        role: aria_role(node.role()),
        name: data.label().unwrap_or_default().to_owned(),
        place: position.zip(size),
        level: node.level(),
        expanded: data.is_expanded(),
        selected: node.is_selected(),
        is_shown: common_filter(&node) != FilterResult::ExcludeSubtree,
        is_modal: node.is_modal(),
    })
}

/// What the system's adapter keeps of the updates that a window sends it: AccessKit's own tree, which each is applied to over
/// the one before, as in the program that a person uses.
#[derive(Debug, Default)]
struct Listener {
    tree: Option<accesskit_consumer::Tree>,
    /// What it has announced, in order: each live node's name as it came or changed.
    announced: Vec<String>,
}

impl Listener {
    /// What it has announced, in order, as AccessKit's adapters do: of the first tree nothing.
    #[must_use]
    pub fn announced(&self) -> &[String] {
        &self.announced
    }

    /// Applies an update, and reads what changed as the adapters do.
    ///
    /// # Panics
    ///
    /// Where AccessKit does, or where a node that another one names now is still in the one that had it, which AccessKit
    /// lets pass until one of the two goes.
    pub fn hear(&mut self, update: &Update) {
        use accesskit_consumer::{Tree, TreeState};
        use ak::TreeId;
        let theirs = ak::TreeUpdate {
            nodes: update.nodes.clone(),
            tree: Some(ak::TreeInfo::new(update.root)),
            tree_id: TreeId::ROOT,
            focus: update.focus,
        };
        let Some(tree) = &mut self.tree else {
            self.tree = Some(Tree::new(theirs, true));
            return;
        };
        fn find(state: &TreeState, id: ak::NodeId) -> Option<accesskit_consumer::NodeRef<'_>> {
            state.node_by_tree_local_id(id, TreeId::ROOT)
        }
        let mut moved = Vec::new();
        for (parent, node) in &update.nodes {
            for child in node.children() {
                let former = find(tree.state(), *child).and_then(|it| it.parent_id());
                let former = former.and_then(|it| tree.state().locate_node(it));
                moved.extend(former.filter(|it| it.0 != *parent).map(|it| (*child, it.0)));
            }
        }
        tree.update_and_process_changes(theirs, &mut Reads(&mut self.announced));
        for (child, former) in moved {
            let former = find(tree.state(), former);
            let is_in_two = former.is_some_and(|it| it.data().children().contains(&child));
            assert!(!is_in_two, "accessibility: {child:?} is in two places");
        }
    }
}

/// Reads of each node that changed what the adapters read: what it is in, and a text and what is selected in it. It keeps what
/// they announce.
struct Reads<'a>(&'a mut Vec<String>);

impl Reads<'_> {
    /// Announces a live node by its name, where that isn't what it was `before`.
    fn announce(&mut self, node: &accesskit_consumer::NodeRef<'_>, before: Option<String>) {
        let name = node.label().filter(|name| !name.is_empty());
        let is_live = node.live() != ak::Live::Off;
        self.0
            .extend(name.filter(|name| is_live && before.as_ref() != Some(name)));
    }

    fn read(node: &accesskit_consumer::NodeRef<'_>) {
        let mut around = node.parent();
        while let Some(it) = around {
            around = it.parent();
        }
        if node.supports_text_ranges() {
            node.document_range().text();
            node.text_selection();
        }
    }
}

impl accesskit_consumer::TreeChangeHandler for Reads<'_> {
    fn node_added(&mut self, node: &accesskit_consumer::NodeRef<'_>) {
        Self::read(node);
        self.announce(node, None);
    }

    fn node_updated(
        &mut self,
        old: &accesskit_consumer::NodeRef<'_>,
        new: &accesskit_consumer::NodeRef<'_>,
    ) {
        Self::read(old);
        Self::read(new);
        self.announce(new, old.label());
    }

    fn focus_moved(
        &mut self,
        old: Option<&accesskit_consumer::NodeRef<'_>>,
        new: Option<&accesskit_consumer::NodeRef<'_>>,
    ) {
        old.into_iter().chain(new).for_each(Self::read);
    }

    fn node_removed(&mut self, node: &accesskit_consumer::NodeRef<'_>) {
        Self::read(node);
    }
}
