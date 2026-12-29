//! The one module that names AccessKit: it turns nodes in WAI-ARIA's words ([`aria`](native_interface::aria)) into the
//! accessibility tree update that every backend hands to the system, and reads one back.
//!
//! AccessKit counts places in a set, rows, and columns from 0, where ARIA counts them from 1; its adapters add the
//! 1 again. This module alone knows that.

use accesskit as ak;
use native_interface::aria::{Action, Bounds, Live, Node, NodeId, ROOT, Range, Role};
use std::ops::Deref;

#[cfg(feature = "heard")]
mod heard;
#[cfg(feature = "heard")]
pub use heard::{Heard, Reading, read};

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
            root: accesskit_id(ROOT),
        }
    }

    /// The same, as AccessKit's nodes and focus, for a backend to hand to the system.
    #[must_use]
    pub fn into_accesskit(self) -> (Vec<(ak::NodeId, ak::Node)>, ak::NodeId) {
        (self.nodes, self.focus)
    }

    /// What a backend's framework hands to the system, which may hold its own nodes beside ours, for a test
    /// to read. The `root` is the node that all others are in, which is the framework's own until anything of ours was
    /// told.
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

    /// The node that all others are in.
    #[must_use]
    pub fn root(&self) -> NodeId {
        NodeId(self.root.0)
    }
}

/// A node as a backend handed it over. It is AccessKit's own, untranslated, for `read` to give to AccessKit's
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

/// What a tool asks, from AccessKit's action, where it is one that we answer.
#[must_use]
pub fn aria_action(action: ak::Action) -> Option<Action> {
    Some(match action {
        ak::Action::Focus => Action::Focus,
        ak::Action::Click => Action::Click,
        ak::Action::Expand => Action::Expand,
        ak::Action::Collapse => Action::Collapse,
        ak::Action::ScrollIntoView => Action::ScrollIntoView,
        ak::Action::Increment => Action::Increment,
        ak::Action::Decrement => Action::Decrement,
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
        Action::Increment => ak::Action::Increment,
        Action::Decrement => ak::Action::Decrement,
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
        Role::TabList => ak::Role::TabList,
        Role::Tab => ak::Role::Tab,
        Role::TabPanel => ak::Role::TabPanel,
        Role::Combobox => ak::Role::ComboBox,
        Role::Listbox => ak::Role::ListBox,
        Role::Option => ak::Role::ListBoxOption,
        Role::Menu => ak::Role::Menu,
        Role::MenuItem => ak::Role::MenuItem,
        Role::Slider => ak::Role::Slider,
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
        ak::Role::TabList => Role::TabList,
        ak::Role::Tab => Role::Tab,
        ak::Role::TabPanel => Role::TabPanel,
        ak::Role::ComboBox => Role::Combobox,
        ak::Role::ListBox => Role::Listbox,
        ak::Role::ListBoxOption => Role::Option,
        ak::Role::Menu => Role::Menu,
        ak::Role::MenuItem => Role::MenuItem,
        ak::Role::Slider => Role::Slider,
        ak::Role::Tree => Role::Tree,
        ak::Role::TreeItem => Role::TreeItem,
        _ => Role::Unknown,
    }
}

/// What AccessKit is told of a node.
fn accesskit_node(node: Node) -> ak::Node {
    let mut it = ak::Node::default();
    describe(&mut it, &node);
    // AccessKit owns its words, so here, as a tool is told of a node, they are copied once.
    if let Some(value) = node.whole_value() {
        it.set_value(value);
    }
    if let Some(range) = node.range {
        it.set_numeric_value(range.now);
        it.set_min_numeric_value(range.ends.0);
        it.set_max_numeric_value(range.ends.1);
        it.set_numeric_value_step(range.step);
        it.set_numeric_value_jump(range.leap);
        // Whoever can have it a step larger can name a value.
        if node.actions.contains(&Action::Increment) {
            it.add_action(ak::Action::SetValue);
        }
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
    if node.opens_menu {
        it.set_has_popup(ak::HasPopup::Menu);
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
        it.set_label(&**label);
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
        Action::Increment,
        Action::Decrement,
    ];
    let has = |action: &Action| node.supports_action(accesskit_action(*action));
    Node {
        role: aria_role(node.role()),
        label: node.label().map(Into::into),
        value: node.value().map(Into::into),
        range: node.numeric_value().map(|now| Range {
            now,
            ends: (
                node.min_numeric_value().unwrap_or(now),
                node.max_numeric_value().unwrap_or(now),
            ),
            step: node.numeric_value_step().unwrap_or_default(),
            leap: node.numeric_value_jump().unwrap_or_default(),
        }),
        texts: Vec::new(),
        description: node.description().map(str::to_owned),
        level: node.level(),
        position: node.position_in_set().map(|it| it + 1),
        size: node.size_of_set(),
        expanded: node.is_expanded(),
        opens_menu: node.has_popup() == Some(ak::HasPopup::Menu),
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
        TabList => TabList,
        Tab => Tab,
        TabPanel => TabPanel,
        Combobox => ComboBox,
        Listbox => ListBox,
        Option => ListBoxOption,
        Menu => Menu,
        MenuItem => MenuItem,
        Slider => Slider,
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
        assert_eq!(aria_role(ak::Role::ProgressIndicator), Role::Unknown);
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
    #[cfg(feature = "heard")]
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
                (accesskit_id(ROOT), window),
                (ak::NodeId(1), at(ak::Role::Button, 0.0)),
                (ak::NodeId(2), at(ak::Role::Button, 100.0)),
                (ak::NodeId(3), at(ak::Role::Button, 200.0)),
            ];
            let mut heard = Heard::default();
            heard.hear(&Update::from_accesskit(
                nodes,
                ak::NodeId(1),
                accesskit_id(ROOT),
            ));
            let is_shown = |id| read(&heard, NodeId(id)).map(|it| it.is_shown);
            assert_eq!(is_shown(1), Some(true));
            assert_eq!(is_shown(3), Some(!clips));
        }
    }

    /// What a test's window hears is refused where it doesn't make a whole tree over what was heard before: a field told of as
    /// the dialog around it goes, wherever in the update it stands, and a node that two others name, also where the update
    /// says nothing of the first. Where the dialog's goes with it, it is taken.
    #[cfg(feature = "heard")]
    #[test]
    fn an_update_that_leaves_no_whole_tree_is_refused() {
        let node = |role, inside: &[u64]| Node {
            children: inside.iter().copied().map(NodeId).collect(),
            ..Node::new(role)
        };
        let window = |inside: &[u64]| (ROOT, node(Role::Window, inside));
        let field = |value: &str| {
            let value = Some(value.into());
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
            let mut heard = Heard::default();
            heard.hear(&Update::new(whole.to_vec(), ROOT));
            let hears = || heard.hear(&Update::new(nodes, ROOT));
            let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(hears));
            let said = refused.err().map(|it| it.downcast_ref::<String>().cloned());
            let said = said.map(Option::unwrap_or_default);
            assert_eq!(said.is_some(), !due.is_empty(), "{case}: {said:?}");
            assert!(said.unwrap_or_default().contains(due), "{case}");
        }
    }

    /// Each action a tool may ask goes to AccessKit's and comes back the same; one that we don't answer is none.
    #[test]
    fn each_action_is_told_and_read_back_as_itself() {
        let all = [
            Action::Focus,
            Action::Click,
            Action::Expand,
            Action::Collapse,
            Action::ScrollIntoView,
            Action::Increment,
            Action::Decrement,
        ];
        for action in all {
            assert_eq!(aria_action(accesskit_action(action)), Some(action));
        }
        assert_eq!(aria_action(ak::Action::Blur), None);
    }

    /// An update hands on its nodes and its focus as they were given, and reads them back the same.
    #[test]
    fn an_update_reads_back_its_nodes_and_focus() {
        let node = Node {
            label: Some("Docs".into()),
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
    #[cfg(feature = "heard")]
    #[test]
    fn a_tool_reads_a_row_s_place_from_its_group_and_skips_what_is_hidden() {
        let row = |position| Node {
            label: Some(format!("row {position}").into()),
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
            (ROOT, window),
            (NodeId(1), tree),
            (NodeId(2), row(1)),
            (NodeId(3), row(2)),
            (NodeId(4), hidden),
        ];
        let mut heard = Heard::default();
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
            label: Some("Docs".into()),
            value: Some("v".into()),
            range: Some(Range {
                now: 2.0,
                ends: (1.0, 9.0),
                step: 0.5,
                leap: 3.0,
            }),
            texts: Vec::new(),
            description: Some("d".to_owned()),
            level: Some(2),
            position: Some(3),
            size: Some(4),
            expanded: Some(false),
            opens_menu: true,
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
        assert_eq!(theirs.has_popup(), Some(ak::HasPopup::Menu));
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
