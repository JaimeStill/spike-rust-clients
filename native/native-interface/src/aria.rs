//! What an accessibility tool reads, in WAI-ARIA's names: a node's role, and its states and properties.
//!
//! A node is plain data. Places in a set, levels, rows and columns are counted from 1, as ARIA counts them; the
//! window's side turns a node into what the system's accessibility interface takes, and is the one place that
//! knows how that counts.

use crate::Text;

/// A node's name in the accessibility tree, unique in its window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u64);

/// The window's node, which all others are in.
pub const ROOT: NodeId = NodeId(0);

/// What a node is: WAI-ARIA's role, by its own name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// Something whose role isn't known, which a tool still tells of as an object. ARIA names none; its own `none`
    /// is another thing, an element a tool passes over, which this vocabulary doesn't have.
    #[default]
    Unknown,
    /// The window itself, the tree's root, which the platforms call a frame. ARIA, inside a page, names none.
    Window,
    /// `generic`: a container with no meaning of its own.
    Generic,
    /// `group`: controls that belong together.
    Group,
    /// HTML's `section` element without a name: a part of a document, such as a run of a message's blocks.
    Section,
    /// `region`: a named part of the page a person may want to reach.
    Region,
    /// `banner`: the page's header.
    Banner,
    /// `main`: the page's main content.
    Main,
    /// `navigation`: links or controls that move around the page or the app.
    Navigation,
    /// `dialog`; with [`Node::modal`], what is outside it can't be reached.
    Dialog,
    /// `article`: one whole piece, such as a message.
    Article,
    /// `log`: a region whose new parts are added at its end, such as a conversation.
    Log,
    /// `status`: advice that waits until a person is free (implicit `aria-live="polite"`).
    Status,
    /// `alert`: what is said at once (implicit `aria-live="assertive"`).
    Alert,
    /// `heading`, with [`Node::level`].
    Heading,
    /// `paragraph`.
    Paragraph,
    /// `blockquote`.
    Blockquote,
    /// `listitem`.
    ListItem,
    /// `code`.
    Code,
    /// `img`, named by its text alternative.
    Image,
    /// `separator`, one that can't be moved.
    Separator,
    /// `table`.
    Table,
    /// `rowgroup`: some of the rows of a table.
    RowGroup,
    /// `row`, of a table.
    Row,
    /// `columnheader`.
    ColumnHeader,
    /// `cell`.
    Cell,
    /// Text to read, whose words are its [`Node::value`]: the platforms' static text, which ARIA leaves to the
    /// host language.
    Text,
    /// `button`.
    Button,
    /// `link`.
    Link,
    /// `checkbox`, with [`Node::checked`].
    Checkbox,
    /// `textbox`; with [`Node::multiline`], `aria-multiline="true"`.
    Textbox,
    /// `radiogroup`.
    RadioGroup,
    /// `radio`.
    Radio,
    /// `tablist`, on a [choice](crate::Kind::Choice) of what a [panel](Self::TabPanel) after it shows.
    TabList,
    /// `tab`, with [`Node::position`] and [`Node::selected`].
    Tab,
    /// `tabpanel`, named as its tab.
    TabPanel,
    /// `combobox`, one that only selects, whose [`Node::value`] is what is chosen and which opens a list.
    Combobox,
    /// `listbox`.
    Listbox,
    /// `option`, with [`Node::position`] and [`Node::selected`].
    Option,
    /// `menu`.
    Menu,
    /// `menuitem`, with [`Node::position`].
    MenuItem,
    /// `slider`, with [`Node::range`], and its value in words as [`Node::value`].
    Slider,
    /// `tree`.
    Tree,
    /// `treeitem`, with [`Node::level`], [`Node::position`], and, where it opens, [`Node::expanded`].
    TreeItem,
}

/// `aria-live`: when a tool tells of a change to a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Live {
    /// `polite`: once a person is free.
    Polite,
    /// `assertive`: at once.
    Assertive,
}

impl Role {
    /// The `aria-live` that this role implies, by ARIA: a status when a person is free, an alert at once. The
    /// window's side applies it to every node, so nothing that builds one does. ARIA gives [`Role::Log`] one too,
    /// which isn't implied here. A tool tells one when it comes and when its name changes, so a lasting one is told once.
    #[must_use]
    pub fn live(self) -> Option<Live> {
        match self {
            Self::Status => Some(Live::Polite),
            Self::Alert => Some(Live::Assertive),
            _ => None,
        }
    }
}

/// What a tool may ask of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Give it the focus.
    Focus,
    /// Press it.
    Click,
    /// Open it.
    Expand,
    /// Close it.
    Collapse,
    /// Bring it into view.
    ScrollIntoView,
    /// Have its value a step larger. A tool that names a value asks for that by an event of its own.
    Increment,
    /// Have it a step smaller.
    Decrement,
}

/// The value of a slider: `aria-valuenow`, `aria-valuemin` and `aria-valuemax`, and how far a step of it goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    /// Its value.
    pub now: f64,
    /// The least and the most.
    pub ends: (f64, f64),
    /// How far a step goes.
    pub step: f64,
    /// How far a larger one does.
    pub leap: f64,
}

/// A rectangle, in logical pixels, from its parent's corner after the parent's [`Node::offset`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    /// Its left edge.
    pub left: f64,
    /// Its top edge.
    pub top: f64,
    /// Its right edge.
    pub right: f64,
    /// Its bottom edge.
    pub bottom: f64,
}

/// One node of the accessibility tree: its role, and its states and properties.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    /// `role`.
    pub role: Role,
    /// `aria-label`: its name.
    pub label: Option<Text>,
    /// Its value, such as the words of [`Role::Text`].
    pub value: Option<Text>,
    /// Its value as a number, where it has one, as a slider does.
    pub range: Option<Range>,
    /// The texts that its value is made of, where the page has it in [several](crate::Page::text), instead of `value`. What a
    /// tool hears is all of them, each on a line of its own, and they are put together only as it is told of the node.
    pub texts: Vec<Text>,
    /// `aria-description`: what is read after its name.
    pub description: Option<String>,
    /// `aria-level`, from 1.
    pub level: Option<usize>,
    /// `aria-posinset`, from 1.
    pub position: Option<usize>,
    /// `aria-setsize`, which goes on the container (the tree, the group of a row's children, the radio group), and
    /// not on each item as ARIA has it: a tool is told an item's set size from what holds the set. A tree's row may
    /// carry it too, and it isn't read as the row's.
    pub size: Option<usize>,
    /// `aria-expanded`, where it opens.
    pub expanded: Option<bool>,
    /// `aria-haspopup="menu"`, on a button that opens a [`Role::Menu`].
    pub opens_menu: bool,
    /// `aria-selected`, where it can be.
    pub selected: Option<bool>,
    /// `aria-checked`, where it can be, and of a button `aria-pressed`.
    pub checked: Option<bool>,
    /// `aria-current="page"`, on the one that leads to what shows. AccessKit 0.24 passes it on in Windows alone.
    pub current: bool,
    /// `aria-disabled`.
    pub disabled: bool,
    /// `aria-invalid`: what is in it was refused. Why is its description.
    pub invalid: bool,
    /// `aria-modal`.
    pub modal: bool,
    /// `aria-hidden`: not read, nor anything in it.
    pub hidden: bool,
    /// `aria-multiline`.
    pub multiline: bool,
    /// `aria-live`, where it differs from what its role implies ([`Role::live`]). A node read back from the system
    /// has the one it was told with, its role's included.
    pub live: Option<Live>,
    /// `aria-rowcount`.
    pub row_count: Option<usize>,
    /// `aria-colcount`.
    pub column_count: Option<usize>,
    /// `aria-rowindex`, from 1.
    pub row: Option<usize>,
    /// `aria-colindex`, from 1.
    pub column: Option<usize>,
    /// Where a link leads.
    pub url: Option<String>,
    /// What a tool may ask of it.
    pub actions: Vec<Action>,
    /// The nodes in it, in order: `aria-owns`, as the page has them.
    pub children: Vec<NodeId>,
    /// Where it stands.
    pub bounds: Option<Bounds>,
    /// How far what is in it, and its own bounds, are moved from its parent's corner.
    pub offset: Option<(f64, f64)>,
}

impl Node {
    /// Its value as a tool hears it: `value`, or its texts, each on a line of its own. This copies them.
    pub fn whole_value(&self) -> Option<String> {
        if self.texts.is_empty() {
            return self.value.as_ref().map(String::from);
        }
        let texts: Vec<_> = self.texts.iter().map(Text::as_str).collect();
        Some(texts.join("\n"))
    }

    /// A node of this role, with nothing else said.
    #[must_use]
    pub fn new(role: Role) -> Self {
        Self {
            role,
            ..Self::default()
        }
    }
}
