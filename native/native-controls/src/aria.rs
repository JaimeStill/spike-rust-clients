//! What an accessibility tool reads, in WAI-ARIA's names: a node's role, and its states and properties.
//!
//! A node is plain data. Places in a set, levels, rows and columns are counted from 1, as ARIA counts them; the
//! toolkit's adapter turns a node into what the system's accessibility interface takes, and is the one place that
//! knows how that counts.

/// A node's name in the accessibility tree, unique in its window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u64);

/// What a node is: WAI-ARIA's role, by its own name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// `none`: nothing to a tool but what is in it.
    #[default]
    None,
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
    /// `tree`.
    Tree,
    /// `treeitem`, with [`Node::level`], [`Node::position`], [`Node::size`], and, where it opens,
    /// [`Node::expanded`].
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
    /// The `aria-live` that this role implies, as ARIA's live region roles have one: a status when a person is free,
    /// an alert at once. A tool tells one when it comes and when its name changes, so a lasting one is told once.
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
    pub label: Option<String>,
    /// Its value, such as the words of [`Role::Text`].
    pub value: Option<String>,
    /// `aria-description`: what is read after its name.
    pub description: Option<String>,
    /// `aria-level`, from 1.
    pub level: Option<usize>,
    /// `aria-posinset`, from 1.
    pub position: Option<usize>,
    /// `aria-setsize`.
    pub size: Option<usize>,
    /// `aria-expanded`, where it opens.
    pub expanded: Option<bool>,
    /// `aria-selected`, where it can be.
    pub selected: Option<bool>,
    /// `aria-checked`, where it can be.
    pub checked: Option<bool>,
    /// `aria-disabled`.
    pub disabled: bool,
    /// `aria-modal`.
    pub modal: bool,
    /// `aria-hidden`: not read, nor anything in it.
    pub hidden: bool,
    /// `aria-multiline`.
    pub multiline: bool,
    /// `aria-live`, where it differs from what its role implies.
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
    /// The nodes in it, in order: `aria-owns`, as the toolkit tells the tree.
    pub children: Vec<NodeId>,
    /// Where it stands.
    pub bounds: Option<Bounds>,
    /// How far what is in it, and its own bounds, are moved from its parent's corner.
    pub offset: Option<(f64, f64)>,
}

impl Node {
    /// A node of this role, with nothing else said.
    #[must_use]
    pub fn new(role: Role) -> Self {
        Self {
            role,
            ..Self::default()
        }
    }
}
