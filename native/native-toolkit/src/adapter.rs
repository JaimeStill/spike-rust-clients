//! The toolkit's one module that names AccessKit: it turns the toolkit's WAI-ARIA vocabulary
//! ([`aria`](crate::controls::aria)) into the accessibility tree update that every backend hands to the system, and
//! reads one back.
//!
//! AccessKit counts places in a set, rows, and columns from 0, where ARIA counts them from 1; its adapters add the
//! 1 again. This module alone knows that.

use crate::controls::aria::{Action, Bounds, Live, Node, NodeId, Role};
use accesskit as ak;
use std::ops::Deref;

/// An accessibility tree update: the nodes that have changed, and the one with the focus. A backend hands it to the
/// system as AccessKit's.
#[derive(Clone, Debug)]
pub struct Update {
    nodes: Vec<(ak::NodeId, ak::Node)>,
    focus: ak::NodeId,
    root: ak::NodeId,
}

impl Update {
    /// The update for these nodes, with the focus on one of them.
    #[must_use]
    pub fn new(nodes: Vec<(NodeId, Node)>, focus: NodeId) -> Self {
        Self {
            nodes: nodes
                .into_iter()
                .map(|(id, node)| (accesskit_id(id), accesskit_node(node)))
                .collect(),
            focus: accesskit_id(focus),
            root: accesskit_id(crate::ROOT),
        }
    }

    /// The same, as AccessKit's nodes and focus, for a backend to hand to the system.
    #[must_use]
    pub fn into_accesskit(self) -> (Vec<(ak::NodeId, ak::Node)>, ak::NodeId) {
        (self.nodes, self.focus)
    }

    /// What a backend's framework hands to the system, which may hold its own nodes beside the toolkit's, for a test
    /// to read. The `root` is the node that all others are in, which is the framework's own until the toolkit has said
    /// anything.
    #[must_use]
    pub fn from_accesskit(
        nodes: Vec<(ak::NodeId, ak::Node)>,
        focus: ak::NodeId,
        root: ak::NodeId,
    ) -> Self {
        Self { nodes, focus, root }
    }

    /// Its nodes, as they were handed over, each to be read in ARIA's terms.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, HeardNode)> + '_ {
        let hear = |(id, node): &(ak::NodeId, ak::Node)| (aria_id(*id), HeardNode::new(node));
        self.nodes.iter().map(hear)
    }

    /// The node with the focus.
    #[must_use]
    pub fn focus(&self) -> NodeId {
        NodeId(self.focus.0)
    }
}

/// A node as a backend handed it over. It is AccessKit's own, untranslated, for [`read`] to give to AccessKit's
/// consumer, and derefs to what ARIA's terms say of it, which is derived from it once and can't be changed.
#[derive(Clone, Debug, PartialEq)]
pub struct HeardNode {
    theirs: ak::Node,
    aria: Node,
}

impl HeardNode {
    fn new(theirs: &ak::Node) -> Self {
        Self {
            theirs: theirs.clone(),
            aria: aria_node(theirs),
        }
    }
}

impl Deref for HeardNode {
    type Target = Node;

    fn deref(&self) -> &Node {
        &self.aria
    }
}

/// AccessKit's name for a node.
#[must_use]
pub fn accesskit_id(id: NodeId) -> ak::NodeId {
    ak::NodeId(id.0)
}

/// A node's name, from AccessKit's.
#[must_use]
pub fn aria_id(id: ak::NodeId) -> NodeId {
    NodeId(id.0)
}

/// What a tool asks, from AccessKit's action, where the toolkit answers it.
#[must_use]
pub fn aria_action(action: ak::Action) -> Option<Action> {
    Some(match action {
        ak::Action::Focus => Action::Focus,
        ak::Action::Click => Action::Click,
        ak::Action::Expand => Action::Expand,
        ak::Action::Collapse => Action::Collapse,
        ak::Action::ScrollIntoView => Action::ScrollIntoView,
        _ => return None,
    })
}

/// AccessKit's action for what a tool asks.
#[must_use]
pub fn accesskit_action(action: Action) -> ak::Action {
    match action {
        Action::Focus => ak::Action::Focus,
        Action::Click => ak::Action::Click,
        Action::Expand => ak::Action::Expand,
        Action::Collapse => ak::Action::Collapse,
        Action::ScrollIntoView => ak::Action::ScrollIntoView,
    }
}

/// AccessKit's role for one of the vocabulary's. It names every role, so that a new one doesn't compile until it has
/// its translation; `aria_role` is its inverse.
fn accesskit_role(role: Role, multiline: bool) -> ak::Role {
    match role {
        Role::Unknown => ak::Role::Unknown,
        Role::Window => ak::Role::Window,
        Role::Generic => ak::Role::GenericContainer,
        Role::Group => ak::Role::Group,
        Role::Section => ak::Role::Section,
        Role::Region => ak::Role::Region,
        Role::Banner => ak::Role::Header,
        Role::Main => ak::Role::Main,
        Role::Navigation => ak::Role::Navigation,
        Role::Dialog => ak::Role::Dialog,
        Role::Article => ak::Role::Article,
        Role::Log => ak::Role::Log,
        Role::Status => ak::Role::Status,
        Role::Alert => ak::Role::Alert,
        Role::Heading => ak::Role::Heading,
        Role::Paragraph => ak::Role::Paragraph,
        Role::Blockquote => ak::Role::Blockquote,
        Role::ListItem => ak::Role::ListItem,
        Role::Code => ak::Role::Code,
        Role::Image => ak::Role::Image,
        Role::Separator => ak::Role::Splitter,
        Role::Table => ak::Role::Table,
        Role::RowGroup => ak::Role::RowGroup,
        Role::Row => ak::Role::Row,
        Role::ColumnHeader => ak::Role::ColumnHeader,
        Role::Cell => ak::Role::Cell,
        Role::Text => ak::Role::Label,
        Role::Button => ak::Role::Button,
        Role::Link => ak::Role::Link,
        Role::Checkbox => ak::Role::CheckBox,
        Role::Textbox if multiline => ak::Role::MultilineTextInput,
        Role::Textbox => ak::Role::TextInput,
        Role::RadioGroup => ak::Role::RadioGroup,
        Role::Radio => ak::Role::RadioButton,
        Role::Combobox => ak::Role::ComboBox,
        Role::Listbox => ak::Role::ListBox,
        Role::Option => ak::Role::ListBoxOption,
        Role::Tree => ak::Role::Tree,
        Role::TreeItem => ak::Role::TreeItem,
    }
}

/// A role from AccessKit's; one the vocabulary doesn't have is unknown.
fn aria_role(role: ak::Role) -> Role {
    match role {
        ak::Role::Window => Role::Window,
        ak::Role::GenericContainer => Role::Generic,
        ak::Role::Group => Role::Group,
        ak::Role::Section => Role::Section,
        ak::Role::Region => Role::Region,
        ak::Role::Header => Role::Banner,
        ak::Role::Main => Role::Main,
        ak::Role::Navigation => Role::Navigation,
        ak::Role::Dialog => Role::Dialog,
        ak::Role::Article => Role::Article,
        ak::Role::Log => Role::Log,
        ak::Role::Status => Role::Status,
        ak::Role::Alert => Role::Alert,
        ak::Role::Heading => Role::Heading,
        ak::Role::Paragraph => Role::Paragraph,
        ak::Role::Blockquote => Role::Blockquote,
        ak::Role::ListItem => Role::ListItem,
        ak::Role::Code => Role::Code,
        ak::Role::Image => Role::Image,
        ak::Role::Splitter => Role::Separator,
        ak::Role::Table => Role::Table,
        ak::Role::RowGroup => Role::RowGroup,
        ak::Role::Row => Role::Row,
        ak::Role::ColumnHeader => Role::ColumnHeader,
        ak::Role::Cell => Role::Cell,
        ak::Role::Label => Role::Text,
        ak::Role::Button => Role::Button,
        ak::Role::Link => Role::Link,
        ak::Role::CheckBox => Role::Checkbox,
        ak::Role::TextInput | ak::Role::MultilineTextInput => Role::Textbox,
        ak::Role::RadioGroup => Role::RadioGroup,
        ak::Role::RadioButton => Role::Radio,
        ak::Role::ComboBox => Role::Combobox,
        ak::Role::ListBox => Role::Listbox,
        ak::Role::ListBoxOption => Role::Option,
        ak::Role::Tree => Role::Tree,
        ak::Role::TreeItem => Role::TreeItem,
        _ => Role::Unknown,
    }
}

/// What AccessKit is told of a node.
fn accesskit_node(node: Node) -> ak::Node {
    let mut it = ak::Node::default();
    describe(&mut it, &node);
    if let Some(value) = node.value {
        it.set_value(value);
    }
    if let Some(level) = node.level {
        it.set_level(level);
    }
    if let Some(position) = node.position {
        it.set_position_in_set(position.saturating_sub(1));
    }
    if let Some(size) = node.size {
        it.set_size_of_set(size);
    }
    if let Some(expanded) = node.expanded {
        it.set_expanded(expanded);
    }
    if let Some(selected) = node.selected {
        it.set_selected(selected);
    }
    if let Some(checked) = node.checked {
        it.set_toggled(checked.into());
    }
    if node.modal {
        it.set_modal();
    }
    if node.hidden {
        it.set_hidden();
    }
    // A role's own politeness is applied here alone, for every node, whoever built it.
    if let Some(live) = node.live.or(node.role.live()) {
        it.set_live(match live {
            Live::Polite => ak::Live::Polite,
            Live::Assertive => ak::Live::Assertive,
        });
    }
    if let Some(count) = node.row_count {
        it.set_row_count(count);
    }
    if let Some(count) = node.column_count {
        it.set_column_count(count);
    }
    if let Some(row) = node.row {
        it.set_row_index(row.saturating_sub(1));
    }
    if let Some(column) = node.column {
        it.set_column_index(column.saturating_sub(1));
    }
    if let Some(url) = node.url {
        it.set_url(url);
    }
    if !node.children.is_empty() {
        it.set_children(
            node.children
                .into_iter()
                .map(accesskit_id)
                .collect::<Vec<_>>(),
        );
    }
    if let Some(Bounds {
        left,
        top,
        right,
        bottom,
    }) = node.bounds
    {
        it.set_bounds(ak::Rect::new(left, top, right, bottom));
    }
    if let Some(offset) = node.offset {
        it.set_transform(ak::Affine::translate(offset));
    }
    it
}

/// Says of a node what its control does: what it is, its name, how it stands, and what can be asked of it. A field's
/// backend builds its node with the letters in it, and says all else by this.
pub fn describe(it: &mut ak::Node, node: &Node) {
    it.set_role(accesskit_role(node.role, node.multiline));
    if let Some(label) = &node.label {
        it.set_label(label.as_str());
    }
    if let Some(description) = &node.description {
        it.set_description(description.as_str());
    }
    if node.current {
        it.set_aria_current(ak::AriaCurrent::Page);
    }
    if node.disabled {
        it.set_disabled();
    } else {
        it.clear_disabled();
    }
    if node.invalid {
        it.set_invalid(ak::Invalid::True);
    }
    for action in &node.actions {
        it.add_action(accesskit_action(*action));
    }
}

/// A node read back from AccessKit's, as far as ARIA's terms reach.
fn aria_node(node: &ak::Node) -> Node {
    let actions = [
        Action::Focus,
        Action::Click,
        Action::Expand,
        Action::Collapse,
        Action::ScrollIntoView,
    ];
    let has = |action: &Action| node.supports_action(accesskit_action(*action));
    Node {
        role: aria_role(node.role()),
        label: node.label().map(str::to_owned),
        value: node.value().map(str::to_owned),
        description: node.description().map(str::to_owned),
        level: node.level(),
        position: node.position_in_set().map(|it| it + 1),
        size: node.size_of_set(),
        expanded: node.is_expanded(),
        selected: node.is_selected(),
        checked: node.toggled().map(|it| it == ak::Toggled::True),
        current: node.aria_current() == Some(ak::AriaCurrent::Page),
        disabled: node.is_disabled(),
        invalid: node.invalid().is_some(),
        modal: node.is_modal(),
        hidden: node.is_hidden(),
        multiline: node.role() == ak::Role::MultilineTextInput,
        live: node.live().and_then(|live| match live {
            ak::Live::Polite => Some(Live::Polite),
            ak::Live::Assertive => Some(Live::Assertive),
            ak::Live::Off => None,
        }),
        row_count: node.row_count(),
        column_count: node.column_count(),
        row: node.row_index().map(|it| it + 1),
        column: node.column_index().map(|it| it + 1),
        url: node.url().map(str::to_owned),
        actions: actions.into_iter().filter(has).collect(),
        children: node.children().iter().copied().map(aria_id).collect(),
        bounds: node.bounds().map(|it| Bounds {
            left: it.x0,
            top: it.y0,
            right: it.x1,
            bottom: it.y1,
        }),
        offset: node.transform().map(|it| {
            let [.., x, y] = it.as_coeffs();
            (x, y)
        }),
    }
}

/// What a tool hears of a node, read as AccessKit's own adapters read what they are told: a place in a set counted
/// from 1, a set's size taken from its container, and a node left out where the adapters leave it out.
#[cfg(feature = "contract")]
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
#[cfg(feature = "contract")]
#[must_use]
pub fn read(heard: &crate::contract::Heard, id: NodeId) -> Option<Reading> {
    use accesskit_consumer::{FilterResult, Tree, common_filter};
    let nodes = heard.nodes.iter();
    let update = ak::TreeUpdate {
        nodes: nodes
            .map(|(id, node)| (accesskit_id(*id), node.theirs.clone()))
            .collect(),
        tree: Some(ak::TreeInfo::new(accesskit_id(crate::ROOT))),
        tree_id: ak::TreeId::ROOT,
        focus: accesskit_id(
            heard
                .focus
                .filter(|it| heard.nodes.contains_key(it))
                .unwrap_or(crate::ROOT),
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
#[cfg(feature = "contract")]
#[derive(Debug, Default)]
pub struct Listener {
    tree: Option<accesskit_consumer::Tree>,
    /// What it has announced, in order: each live node's name as it came or changed.
    announced: Vec<String>,
}

#[cfg(feature = "contract")]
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
#[cfg(feature = "contract")]
struct Reads<'a>(&'a mut Vec<String>);

#[cfg(feature = "contract")]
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

#[cfg(feature = "contract")]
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Lists roles beside AccessKit's, by their names. A role that the list leaves out doesn't compile.
    macro_rules! roles {
        ($($role:ident => $theirs:ident,)*) => {
            const ROLES: &[(Role, ak::Role)] = &[$((Role::$role, ak::Role::$theirs)),*];
            const fn is_listed(role: Role) -> bool {
                match role {
                    $(Role::$role => true,)*
                }
            }
        };
    }

    // What each was told as before there was a vocabulary, written out and not derived from the adapter.
    roles! {
        Unknown => Unknown,
        Window => Window,
        Generic => GenericContainer,
        Group => Group,
        Section => Section,
        Region => Region,
        Banner => Header,
        Main => Main,
        Navigation => Navigation,
        Dialog => Dialog,
        Article => Article,
        Log => Log,
        Status => Status,
        Alert => Alert,
        Heading => Heading,
        Paragraph => Paragraph,
        Blockquote => Blockquote,
        ListItem => ListItem,
        Code => Code,
        Image => Image,
        Separator => Splitter,
        Table => Table,
        RowGroup => RowGroup,
        Row => Row,
        ColumnHeader => ColumnHeader,
        Cell => Cell,
        Text => Label,
        Button => Button,
        Link => Link,
        Checkbox => CheckBox,
        Textbox => TextInput,
        RadioGroup => RadioGroup,
        Radio => RadioButton,
        Combobox => ComboBox,
        Listbox => ListBox,
        Option => ListBoxOption,
        Tree => Tree,
        TreeItem => TreeItem,
    }

    /// Every role is told as the AccessKit role written beside it, and read back as itself.
    #[test]
    fn each_role_is_told_as_accesskit_s_own() {
        let told = |node| Update::new(vec![(NodeId(1), node)], NodeId(1));
        for (role, theirs) in ROLES {
            assert!(is_listed(*role));
            let update = told(Node::new(*role));
            assert_eq!(update.nodes[0].1.role(), *theirs, "{role:?}");
            assert!(update.nodes().all(|(_, it)| it.role == *role), "{role:?}");
        }
        let area = Node {
            multiline: true,
            ..Node::new(Role::Textbox)
        };
        let update = told(area.clone());
        assert_eq!(update.nodes[0].1.role(), ak::Role::MultilineTextInput);
        assert!(update.nodes().all(|(_, it)| *it == area));
        assert_eq!(aria_role(ak::Role::Slider), Role::Unknown);
    }

    /// A status and an alert are told with their role's politeness, however they are built, and nothing else is told
    /// as live unless it says so; what a node says of itself comes first.
    #[test]
    fn a_role_s_politeness_is_told_by_the_adapter() {
        for (role, _) in ROLES {
            let expected = match role {
                Role::Status => Some(ak::Live::Polite),
                Role::Alert => Some(ak::Live::Assertive),
                _ => None,
            };
            assert_eq!(
                accesskit_node(Node::new(*role)).live(),
                expected,
                "{role:?}"
            );
        }
        let calm = Node {
            live: Some(Live::Polite),
            ..Node::new(Role::Alert)
        };
        assert_eq!(accesskit_node(calm).live(), Some(ak::Live::Polite));
    }

    /// A node that can be used isn't told as disabled, and one that can't is.
    #[test]
    fn only_a_disabled_node_is_told_as_disabled() {
        for disabled in [false, true] {
            let node = Node {
                disabled,
                ..Node::new(Role::Button)
            };
            assert_eq!(accesskit_node(node).is_disabled(), disabled);
        }
    }

    /// The reader gives AccessKit's consumer the nodes as they were handed over, with what ARIA's terms don't hold: a
    /// parent that clips what is in it, outside which nothing is shown.
    #[cfg(feature = "contract")]
    #[test]
    fn a_tool_reads_the_nodes_as_they_were_handed_over() {
        let at = |role, top: f64| {
            let mut node = ak::Node::new(role);
            node.set_bounds(ak::Rect::new(0.0, top, 10.0, top + 10.0));
            node
        };
        for clips in [false, true] {
            let mut window = at(ak::Role::Window, 0.0);
            window.set_children([1, 2, 3].map(ak::NodeId));
            if clips {
                window.set_clips_children();
            }
            let nodes = vec![
                (accesskit_id(crate::ROOT), window),
                (ak::NodeId(1), at(ak::Role::Button, 0.0)),
                (ak::NodeId(2), at(ak::Role::Button, 100.0)),
                (ak::NodeId(3), at(ak::Role::Button, 200.0)),
            ];
            let mut heard = crate::contract::Heard::default();
            heard.hear(&Update::from_accesskit(
                nodes,
                ak::NodeId(1),
                accesskit_id(crate::ROOT),
            ));
            let is_shown = |id| read(&heard, NodeId(id)).map(|it| it.is_shown);
            assert_eq!(is_shown(1), Some(true));
            assert_eq!(is_shown(3), Some(!clips));
        }
    }

    /// What a test's window hears is refused where it doesn't make a whole tree over what was heard before: a field told of as
    /// the dialog around it goes, wherever in the update it stands, and a node that two others name, also where the update
    /// says nothing of the first. Where the dialog's goes with it, it is taken.
    #[cfg(feature = "contract")]
    #[test]
    fn an_update_that_leaves_no_whole_tree_is_refused() {
        let node = |role, inside: &[u64]| Node {
            children: inside.iter().copied().map(NodeId).collect(),
            ..Node::new(role)
        };
        let window = |inside: &[u64]| (crate::ROOT, node(Role::Window, inside));
        let field = |value: &str| {
            let value = Some(value.to_owned());
            let field = Node::new(Role::Textbox);
            (NodeId(2), Node { value, ..field })
        };
        let group = |id, inside: &[u64]| (NodeId(id), node(Role::Group, inside));
        let whole = [window(&[1, 3]), group(1, &[2]), field(""), group(3, &[])];
        let cases = [
            (
                vec![field("a"), window(&[3])],
                "is told of as what it was in goes",
            ),
            (
                vec![window(&[3]), field("a")],
                "is told of as what it was in goes",
            ),
            (vec![group(3, &[2])], "is in two places"),
            (vec![window(&[3])], ""),
            (vec![group(3, &[2]), group(1, &[])], ""),
        ];
        for (nodes, due) in cases {
            let case = format!("{nodes:?}");
            let mut heard = crate::contract::Heard::default();
            heard.hear(&Update::new(whole.to_vec(), crate::ROOT));
            let hears = || heard.hear(&Update::new(nodes, crate::ROOT));
            let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(hears));
            let said = refused.err().map(|it| it.downcast_ref::<String>().cloned());
            let said = said.map(Option::unwrap_or_default);
            assert_eq!(said.is_some(), !due.is_empty(), "{case}: {said:?}");
            assert!(said.unwrap_or_default().contains(due), "{case}");
        }
    }

    /// Each action a tool may ask goes to AccessKit's and comes back the same; one the toolkit doesn't answer is none.
    #[test]
    fn each_action_is_told_and_read_back_as_itself() {
        let all = [
            Action::Focus,
            Action::Click,
            Action::Expand,
            Action::Collapse,
            Action::ScrollIntoView,
        ];
        for action in all {
            assert_eq!(aria_action(accesskit_action(action)), Some(action));
        }
        assert_eq!(aria_action(ak::Action::Decrement), None);
    }

    /// An update hands on its nodes and its focus as they were given, and reads them back the same.
    #[test]
    fn an_update_reads_back_its_nodes_and_focus() {
        let node = Node {
            label: Some("Docs".to_owned()),
            ..Node::new(Role::Button)
        };
        let update = Update::new(vec![(NodeId(4), node.clone())], NodeId(4));
        assert_eq!(update.focus(), NodeId(4));
        let heard: Vec<_> = update.nodes().map(|(id, it)| (id, (*it).clone())).collect();
        assert_eq!(heard, [(NodeId(4), node)]);
        let (nodes, focus) = update.into_accesskit();
        assert_eq!((nodes.len(), focus), (1, ak::NodeId(4)));
    }

    /// A tool reads a row's place from 1 and its set's size from the group it is in, and doesn't read what is hidden.
    #[cfg(feature = "contract")]
    #[test]
    fn a_tool_reads_a_row_s_place_from_its_group_and_skips_what_is_hidden() {
        let row = |position| Node {
            label: Some(format!("row {position}")),
            level: Some(1),
            position: Some(position),
            ..Node::new(Role::TreeItem)
        };
        let window = Node {
            children: vec![NodeId(1), NodeId(4)],
            ..Node::new(Role::Window)
        };
        let tree = Node {
            children: vec![NodeId(2), NodeId(3)],
            size: Some(2),
            ..Node::new(Role::Tree)
        };
        let hidden = Node {
            hidden: true,
            modal: true,
            ..Node::new(Role::Dialog)
        };
        let nodes = vec![
            (crate::ROOT, window),
            (NodeId(1), tree),
            (NodeId(2), row(1)),
            (NodeId(3), row(2)),
            (NodeId(4), hidden),
        ];
        let mut heard = crate::contract::Heard::default();
        heard.hear(&Update::new(nodes, NodeId(3)));
        let second = read(&heard, NodeId(3)).unwrap_or_else(|| panic!("the row isn't read"));
        assert_eq!(second.role, Role::TreeItem);
        assert_eq!(second.name, "row 2");
        assert_eq!(second.place, Some((2, 2)));
        assert_eq!(second.level, Some(1));
        assert!(second.is_shown);
        let dialog = read(&heard, NodeId(4)).unwrap_or_else(|| panic!("the dialog isn't there"));
        assert!(!dialog.is_shown);
        assert!(dialog.is_modal);
        assert_eq!(read(&heard, NodeId(9)), None);
    }

    /// ARIA counts a place in a set, a row, and a column from 1, and AccessKit from 0; a node comes back as it went.
    #[test]
    fn places_are_counted_from_1_and_told_from_0() {
        let node = Node {
            role: Role::TreeItem,
            label: Some("Docs".to_owned()),
            value: Some("v".to_owned()),
            description: Some("d".to_owned()),
            level: Some(2),
            position: Some(3),
            size: Some(4),
            expanded: Some(false),
            selected: Some(true),
            checked: Some(true),
            current: true,
            disabled: true,
            invalid: true,
            modal: true,
            hidden: true,
            multiline: false,
            live: Some(Live::Assertive),
            row_count: Some(5),
            column_count: Some(6),
            row: Some(1),
            column: Some(2),
            url: Some("u".to_owned()),
            actions: vec![Action::Focus, Action::Expand],
            children: vec![NodeId(7)],
            bounds: Some(Bounds {
                left: 1.0,
                top: 2.0,
                right: 3.0,
                bottom: 4.0,
            }),
            offset: Some((5.0, 6.0)),
        };
        let theirs = accesskit_node(node.clone());
        assert_eq!(theirs.position_in_set(), Some(2));
        assert_eq!(theirs.row_index(), Some(0));
        assert_eq!(theirs.column_index(), Some(1));
        assert_eq!(theirs.level(), Some(2));
        assert_eq!(theirs.is_expanded(), Some(false));
        assert_eq!(theirs.live(), Some(ak::Live::Assertive));
        assert!(theirs.is_disabled());
        assert_eq!(theirs.aria_current(), Some(ak::AriaCurrent::Page));
        let bounds = ak::Rect {
            x0: 1.0,
            y0: 2.0,
            x1: 3.0,
            y1: 4.0,
        };
        assert_eq!(theirs.bounds(), Some(bounds));
        assert_eq!(aria_node(&theirs), node);
    }
}
