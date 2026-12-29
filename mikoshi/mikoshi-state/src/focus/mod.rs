//! Every control there is, what it is to a person, and what using it sends.
//!
//! A [`Focus`] names a region and the control in it. The UI draws [`State::control`] for each, and reports
//! which one has the focus. Whether it can be used now is two facts: what it offers itself, and whether something
//! [covers](State::covers) it. A click and a key both go through [`State::place`], which joins them, so they can't
//! differ.

mod chat;
mod chats;
mod dialog;
mod files;
mod rows;
mod view;

use mikoshi_domain::contexts::Path;
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::id::{ContextId, ItemId, RuleId, SessionId};
use mikoshi_domain::occurrence::Occurrence;

use crate::area::Area;
use crate::chat::Chat;
use crate::command::{Command, Field, NoticeKey, Refusal, Task};
use crate::details::Tab;
use crate::dialog::Subject;
use crate::drafts::UnsentId;
use crate::handed::ListedId;
use crate::kit::controls::{Key, Kind, Modifiers, Place, Press, Shortcut, node_id};
use crate::kit::load::Load;
use crate::location::{Location, Terms};
use crate::numbers::CallNumber;
use crate::removal::NAMED;
use crate::state::{Live, State};
use crate::tree::{RowKey, Tree, TreeId};
use crate::uploads::UploadId;
use crate::view::{Lead, View};

pub(crate) use chat::cited;
pub use chat::{ADD_NOTE, APPROVE, DENY, KEPT, NOTE, SENDS_ALL};
pub use chats::{FIND_CHAT, Listed};
use chats::{Named, OfChats};
pub use files::{STOP_READING, show_all};

/// What the button says that reads again what couldn't be read, where why stands beside it.
pub const AGAIN: &str = "Try again";
/// The same over a conversation, far from what says why, so that it says itself what it tries.
pub const SESSION_AGAIN: &str = "Read the session again";
/// What the button says that has the service process a file again, which reads nothing again and changes something there.
pub const PROCESS_AGAIN: &str = "Process again";
/// What either says while that is under way.
pub const TRYING: &str = "Trying again\u{2026}";
/// What is told of it then.
pub const BEING_READ: &str = "It is being read again.";

/// What the app's name in the header is called.
const HOME_NAME: &str = "Mikoshi, home";
/// What the details of an item are called, by their button and by their tabs.
pub const DETAILS: &str = "Details";
/// What closes them says.
pub const CLOSE_DETAILS: &str = "Close the details";

/// Whether all of those that failed are tried again, or `None` where none failed.
pub(crate) fn all_try(each: [Option<bool>; 2]) -> Option<bool> {
    each.into_iter().flatten().reduce(|one, two| one && two)
}

/// A command that can be run now, or why there is none.
pub type Offer = Result<Command, Refusal>;

/// A region and the control in it.
#[derive(Debug, Clone, PartialEq)]
pub enum Focus {
    /// Something this client has no name for, or nothing.
    Elsewhere,
    /// In the header.
    Header(InHeader),
    /// The way to an area, where the layout has one that always stands there.
    Area(Area),
    /// In the side pane.
    Pane(InPane),
    /// In the main pane.
    View(InView),
    /// In the details of an item.
    Details(InDetails),
    /// In the chats beside the main pane, where the layout has both. They are those that they have as the main pane.
    Chat(InView),
    /// In the list of notices.
    Notices(InNotices),
    /// In the open dialog.
    Dialog(InDialog),
}

/// A part of the page, one for each kind of [`Focus`] that names a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The header.
    Header,
    /// The list of notices, while it is open.
    Notices,
    /// The ways to the areas, where the layout has them.
    Areas,
    /// The side pane, while it shows.
    Pane,
    /// The main pane.
    View,
    /// The details of the item that shows, while they are open.
    Details,
    /// The chats beside it, where the layout has both.
    Chat,
    /// The open dialog.
    Dialog,
}

impl Part {
    /// Every part, in reading order: the one list that says which parts there are and which comes first. What
    /// declares the page and what Tab follows both go through it.
    pub const ALL: [Self; 8] = [
        Self::Header,
        Self::Notices,
        Self::Areas,
        Self::Pane,
        Self::View,
        Self::Details,
        Self::Chat,
        Self::Dialog,
    ];
}

/// A control of the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InHeader {
    /// The button that shows the side pane.
    Contexts,
    /// The button back to where the client was before, which a browser has for the web client.
    Back,
    /// The button forward to where it was before going back.
    Forward,
    /// The app's name, which leads home: to the root context.
    Home,
    /// The search field.
    Search,
    /// The button that shows the notices.
    Notices,
    /// The link to the signal flow.
    Signals,
    /// The button that shows the keys.
    Help,
    /// The button that shows the uploads.
    Upload,
    /// The button that shows what can be chosen about the client.
    Settings,
}

/// What a key of the page does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// What a control of the header does.
    Header(InHeader),
    /// Goes to the chats of every context, by a way that stands elsewhere in each layout.
    Chats,
    /// Shows or hides the details of an item, as [`InView::Details`] does, and only where an item shows.
    Details,
    /// Takes the last rename or move back, as [`InView::Undo`] does, and only while that shows.
    Undo,
}

/// The keys of the page that do from anywhere what one control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    /// The character, as [`Shortcut::character`] writes it, or none where the system's own key alone does it.
    pub character: Option<char>,
    /// The system's own key for it, as its browsers and programs have it, where it has one. It can't be turned off, and is
    /// heard in a field too.
    pub own: Option<Press>,
    /// What they do.
    pub does: Bound,
}

/// Every key of the page, those of the header in its order: the one list that the page hears, the header shows
/// beside each control, and the help lists. Which keys go home, back and forward is to be confirmed (A48), and is said here
/// alone, but for the system's own back and forward, which a window hears by itself.
pub const BINDINGS: [Binding; 13] = {
    const fn on(character: char, control: InHeader) -> Binding {
        Binding {
            character: Some(character),
            own: None,
            does: Bound::Header(control),
        }
    }
    const fn way(character: char, own: Press, control: InHeader) -> Binding {
        Binding {
            own: Some(own),
            ..on(character, control)
        }
    }
    const MAC: bool = cfg!(target_os = "macos");
    const fn with(control: bool, key: Key) -> Press {
        Press {
            key,
            modifiers: Modifiers {
                control,
                alt: !control,
                ..Modifiers::NONE
            },
            repeated: false,
            composed: false,
        }
    }
    let back = if MAC { Key::Char('[') } else { Key::Left };
    let forward = if MAC { Key::Char(']') } else { Key::Right };
    [
        on('c', InHeader::Contexts),
        Binding {
            character: Some('t'),
            own: None,
            does: Bound::Chats,
        },
        way('H', with(MAC, back), InHeader::Back),
        way('L', with(MAC, forward), InHeader::Forward),
        way('~', with(false, Key::Home), InHeader::Home),
        on('/', InHeader::Search),
        on('u', InHeader::Upload),
        on('n', InHeader::Notices),
        on('f', InHeader::Signals),
        on('?', InHeader::Help),
        on('s', InHeader::Settings),
        Binding {
            character: Some('i'),
            own: None,
            does: Bound::Details,
        },
        Binding {
            character: None,
            own: Some(with(true, Key::Char('z'))),
            does: Bound::Undo,
        },
    ]
};

/// One key of the page, as a keyboard names it, which is what a person looks for there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyName {
    /// What it is called.
    pub name: String,
    /// Whether it is a character, which the settings can turn off.
    pub is_character: bool,
}

impl Binding {
    /// Each of its keys, the character first.
    pub fn keys(self) -> impl Iterator<Item = KeyName> {
        let character = self.character.map(|it| {
            // A sign is named as it is typed, whatever is held for it.
            let shift = if it.is_uppercase() { "Shift+" } else { "" };
            KeyName {
                name: format!("{shift}{}", it.to_uppercase()),
                is_character: true,
            }
        });
        let own = self.own.map(|it| KeyName {
            name: chord(&it),
            is_character: false,
        });
        character.into_iter().chain(own)
    }

    /// Its keys that work now, as a hint has them, or nothing where none does.
    pub fn working(self, has_shortcuts: bool) -> Option<String> {
        let keys = self.keys().filter(|it| has_shortcuts || !it.is_character);
        let names: Vec<_> = keys.map(|it| it.name).collect();
        (!names.is_empty()).then(|| names.join(" or "))
    }

    /// The key that is drawn beside its control: its character, where that is all there is. More has room in the hint alone.
    pub fn mark(self) -> Option<String> {
        let mut keys = self.keys();
        let only = keys.next().filter(|it| it.is_character)?;
        keys.next().is_none().then_some(only.name)
    }
}

/// What a key that is held with others is called on this system.
fn chord(press: &Press) -> String {
    let is_mac = cfg!(target_os = "macos");
    let held = match (press.modifiers.control, is_mac) {
        (true, true) => "\u{2318}",
        (true, false) => "Ctrl",
        (false, true) => "\u{2325}",
        (false, false) => "Alt",
    };
    let key = match press.key {
        Key::Left => "\u{2190}".to_owned(),
        Key::Right => "\u{2192}".to_owned(),
        Key::Char(it) => it.to_uppercase().to_string(),
        key => format!("{key:?}"),
    };
    format!("{held}+{key}")
}

impl Bound {
    /// The keys that do it, where it has some.
    pub fn binding(self) -> Option<Binding> {
        BINDINGS.into_iter().find(|it| it.does == self)
    }

    /// The control of the header that does the same.
    pub fn in_header(self) -> Option<InHeader> {
        match self {
            Self::Header(control) => Some(control),
            Self::Chats | Self::Details | Self::Undo => None,
        }
    }

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Header(control) => control.name(),
            Self::Chats => "Chats",
            Self::Details => "Details of a file",
            Self::Undo => "Undo a rename or a move",
        }
    }

    fn does(self) -> Command {
        match self {
            Self::Header(control) => control.opens(),
            Self::Chats => Command::Open(Location::Chats),
            Self::Details => Command::ToggleDetails,
            Self::Undo => Command::Undo,
        }
    }
}

impl InHeader {
    /// What it is called, whatever it counts.
    pub fn name(self) -> &'static str {
        match self {
            Self::Contexts => "Contexts",
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::Home => "Home",
            Self::Search => "Search",
            Self::Notices => "Notices",
            Self::Signals => "Signals",
            Self::Help => "Help",
            Self::Upload => "Upload",
            Self::Settings => "Settings",
        }
    }

    /// What it opens, or where it goes: what its key does.
    fn opens(self) -> Command {
        match self {
            Self::Contexts => Command::ToggleContexts,
            Self::Back => Command::Back,
            Self::Forward => Command::Forward,
            Self::Home => Command::Open(Location::HOME),
            Self::Search => Command::EditSearch,
            Self::Notices => Command::ToggleNotices,
            Self::Signals => Command::Open(Location::Signals),
            Self::Help => Command::ShowHelp,
            Self::Upload => Command::Begin(Task::Upload),
            Self::Settings => Command::ShowSettings,
        }
    }
}

/// A control of the side pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InPane {
    /// The field over the list of the chats, by which a person finds one.
    FindChat,
    /// Empties it.
    ClearChats,
    /// The link to where a new chat begins, beside it.
    NewChat,
    /// The button that says in which context the chats are, and has another chosen.
    ChatsWithin,
    /// The button that shows those of all contexts again.
    ChatsOfAll,
    /// One of these.
    Chat(SessionId),
    /// The button that reads more of them, or tries that again.
    MoreChats,
    /// The same button as [`ChatsOfAll`](Self::ChatsOfAll), where nothing was found in the context that was chosen.
    LookInAll,
    /// A row of the tree.
    Row(RowKey),
    /// The button that closes the drawer.
    Close,
}

/// A control of the details of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InDetails {
    /// Which tab of them shows.
    Tabs,
    /// The button that closes them.
    Close,
}

/// A control of the main pane.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InView {
    /// The view's heading, where a view opens.
    Top,
    /// The button that takes the last rename or move back, in the line that says what that was.
    Undo,
    /// The field over the list of every chat, by which a person finds one.
    FindChat,
    /// Empties it.
    ClearChats,
    /// The link to where a new chat begins, in the list of every chat.
    NewChat,
    /// The button that says in which context the chats are, and has another chosen.
    ChatsWithin,
    /// The button that shows those of all contexts again.
    ChatsOfAll,
    /// The same, where nothing was found in the context that was chosen.
    LookInAll,
    /// The link from the chats of one context to those of every one, where the layout has no other way there.
    Chats,
    /// The button that starts a task on the context that shows.
    Begin(Task),
    /// The link to the context's items.
    Context,
    /// The button that reads again what couldn't be read.
    Reload,
    /// An item in the list.
    Item(ItemId),
    /// The button to the page before.
    PreviousPage,
    /// The number of the page that shows, to type another in.
    PageNumber,
    /// The button to the page after.
    NextPage,
    /// How many items a page has.
    PageSize,
    /// The button that leads to why the item's ingest failed.
    Why,
    /// The button that retries the item's ingest.
    Retry,
    /// The button that starts giving the chat another name.
    Rename,
    /// The button that starts deleting the item, or the chat.
    Delete,
    /// A link of an analysis's origin.
    Origin(Lead),
    /// The button that shows the system prompt an analysis was made with, or hides it.
    Prompt,
    /// The button that opens the search's filters.
    Filters,
    /// A match, by its text and item.
    Match(Sha256, ItemId),
    /// The link home from where nothing lives.
    Home,
    /// The link to the context's chat sessions.
    Chat,
    /// A session in the list.
    Session(SessionId),
    /// The button that reads more sessions.
    Older,
    /// Whose side of the session shows.
    Agent,
    /// The link to the analysis that the sub-agent which shows saved last.
    Analysis,
    /// Whether an approval of a call that waits is for always.
    Always(CallNumber),
    /// The button that has room made for a note.
    AddNote(CallNumber),
    /// What the agent is told when the call may not run.
    Note(CallNumber),
    /// The button that lets it run. The last to be decided sends all of them.
    Approve(CallNumber),
    /// The button that doesn't.
    Deny(CallNumber),
    /// The link to another side of the session with a call that nothing was chosen on yet.
    Undecided,
    /// A button of a message that wasn't sent, which stands over the one being written.
    Unsent(UnsentId, Act),
    /// The message being written, whose keys send it, or while an answer streams queue it, or interrupt with it.
    Message,
    /// The button that sends it, in whose place Stop stands while an answer streams.
    Send,
    /// The button that stops the answer.
    Stop,
    /// The button that shows the answers to save.
    Answers,
    /// The button that shows every place this side cites.
    Citations,
    /// The button that reads the item's content again, or at all.
    Fetch,
    /// The same button for the rest of a text, where its beginning ends and a reader comes to it.
    FetchBelow,
    /// The button that writes the item's content to the disk, or stops that.
    Save,
    /// The button that opens a copy of the item's file in another program, or stops that.
    OpenCopy,
    /// The button that plays a recording, which has it fetched first, or stops that. Once it is here, a player has its place.
    Play,
    /// The button that draws the page again that is read, where that failed.
    TryPage,
    /// The button that shows and hides the details of the item.
    Details,
    /// The button that shows every event that the signal-flow view read.
    Events,
    /// Whose lanes it shows.
    Job,
}

/// What can be done with a message that wasn't sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Act {
    /// Send it once more, as it is.
    Again,
    /// Put it into the draft.
    Edit,
    /// Send it as a new session, where its own is gone.
    Anew,
    /// Put its text on the clipboard.
    Copy,
    /// Give it up.
    Discard,
    /// Take that back.
    PutBack,
}

/// A control of the list of notices.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InNotices {
    /// The link to what a notice is about.
    Follow(NoticeKey),
    /// The button that takes it away.
    Dismiss(NoticeKey),
}

/// A place that is cited, named by what it is, so that it stays the same one when more is cited beside it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CitedPlace {
    /// The handle that cites it.
    pub handle: String,
    /// The place.
    pub at: Occurrence,
}

/// A control of the open dialog.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InDialog {
    /// The heading.
    Top,
    /// The button that closes it. Closing is all that Cancel does too.
    Close,
    /// The name's field.
    Name,
    /// The new context's kind.
    Kind,
    /// A row of its tree.
    Row(RowKey),
    /// A control of its conditions.
    Filter(InFilter),
    /// The button that goes ahead.
    Confirm,
    /// The button that reads again what couldn't be read.
    Reload,
    /// The tool of the rule being written.
    Tool,
    /// What becomes of its calls.
    Effect,
    /// The button that removes a rule.
    RemoveRule(RuleId),
    /// The colors.
    Palette,
    /// Light or dark.
    Scheme,
    /// How much room there is.
    Space,
    /// The kind of letters.
    Letters,
    /// How large running text is.
    TextSize,
    /// What becomes of long lines of code.
    CodeLines,
    /// The choice of layout.
    Layout,
    /// Whether a character alone is a shortcut.
    Shortcuts,
    /// Where the chosen palette fails the check, which the client words; a stop, so that the keyboard reaches it.
    Warnings,
    /// The button that asks for files to upload.
    Choose,
    /// The button that takes a listed file off the list.
    LeaveOut(ListedId),
    /// The button that takes every listed file off the list.
    LeaveAllOut,
    /// The button that puts away what is said of files that weren't taken.
    ClearRefused,
    /// The button that shows more of the listed files.
    MoreFiles,
    /// The button that shows more of the uploads.
    MoreUploads,
    /// The button that stops an upload for now, or goes on with it.
    Pause(UploadId),
    /// The button that gives an upload up, or takes a finished one off the list.
    Cancel(UploadId),
    /// The link to the item an upload became.
    Uploaded(UploadId),
    /// A place that is cited.
    Occurrence(Box<CitedPlace>),
    /// The name to save the answer of a turn under.
    AnswerName(u32),
    /// The link to what the answer of a turn was saved as.
    SavedAs(u32),
    /// The button that saves the answer of a turn.
    Answer(u32),
}

/// A control of the conditions being edited, each by its condition's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InFilter {
    /// The condition's field.
    Field(usize),
    /// How it compares.
    Op(usize),
    /// What it compares with.
    Value(usize),
    /// One word of its list.
    Word(usize, &'static str),
    /// The button that removes it.
    Remove(usize),
    /// The button that adds one.
    Add,
}

impl Focus {
    /// A row of a tree.
    pub fn row(tree: TreeId, key: RowKey) -> Self {
        match tree {
            TreeId::Side => Self::Pane(InPane::Row(key)),
            TreeId::Target => Self::Dialog(InDialog::Row(key)),
        }
    }
}

/// A control as it is now: its name, for its text, its hint, and a screen reader, and what it does. A button
/// whose offer is a [`Refusal`] is drawn disabled, with the reason as its description. A field whose offer is one isn't:
/// it can be typed in while [`check_typing`](State::check_typing) says so, and the reason is its button's.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// Its name.
    pub label: String,
    /// What it is, and the command each way of using it sends.
    pub kind: Kind<Offer>,
}

impl State {
    /// What a person means by a press on a control that sends this command, as a number, or none where it only says what is
    /// lacking: what the command does, and to what, where the control names that by its place alone.
    pub fn meaning(&self, focus: &Focus, command: &Command) -> Option<u64> {
        Some(node_id(&(command.meaning()?, self.said_at(focus))).0)
    }

    /// What a control is on, or what a person agrees to by it, in words that its command lacks. Where that isn't known the command
    /// alone says what a press means.
    fn said_at(&self, focus: &Focus) -> Option<String> {
        match focus {
            // It takes away what is said.
            Focus::Notices(InNotices::Dismiss(key)) => {
                self.notices().get(key).map(|it| it.text.clone())
            }
            Focus::Dialog(InDialog::Filter(InFilter::Remove(index))) => {
                let draft = self.dialog()?.filter()?.drafts().get(*index);
                draft.map(|it| format!("{} {} {}", it.field().name, it.op().as_str(), it.text()))
            }
            // It is all that a person agrees to: that a context is called something else is other words for one rule, and yet
            // they haven't read them.
            // Which calls wait, which of the person's choices were lost or asked again, and whether it sends them all, also where it
            // came to that by their own choice on another: a press that was on its way meant what it said before.
            Focus::View(InView::Approve(call) | InView::Deny(call))
            | Focus::Chat(InView::Approve(call) | InView::Deny(call)) => {
                let chat = self.shown_chat()?;
                let waiting = chat.waiting_calls().into_iter();
                let waiting: Vec<_> = waiting.map(|ask| chat.number(ask)).collect();
                let sends = chat.numbered(*call).is_some_and(|ask| chat.sends_all(ask));
                Some(format!("{waiting:?} {} {sends}", chat.choices.turned()))
            }
            Focus::View(InView::Always(call)) | Focus::Chat(InView::Always(call)) => {
                let ask = self.shown_chat()?.numbered(*call)?;
                Some(format!(
                    "{} {}",
                    self.always_label(ask),
                    self.allows(*call)?
                ))
            }
            _ => None,
        }
    }

    /// The control `focus` names, or `None` when there is none now. It offers what it would with nothing open
    /// over it, so that it's drawn the same under a dialog or the drawer. Whether one [covers](Self::covers) it
    /// is another question, and [`place`](Self::place) answers both.
    pub fn control(&self, focus: &Focus) -> Option<Control> {
        match focus {
            Focus::Elsewhere => None,
            // In its place stands that nothing updates.
            Focus::Header(InHeader::Home) if self.unreachable().is_some() => None,
            Focus::Header(control) => Some(self.header_control(*control)),
            Focus::Area(area) => self.has_areas().then(|| self.area_control(*area)),
            Focus::Pane(control) if self.shows_contexts() => self.pane_control(*control),
            Focus::Pane(_) => None,
            Focus::View(control) => self.view_control(control),
            Focus::Details(control) if self.shows_details() => Some(self.details_control(*control)),
            Focus::Details(_) => None,
            Focus::Chat(control) => self.beside_control(control),
            Focus::Notices(control) if self.shows_notices() => self.notice_control(control),
            Focus::Notices(_) => None,
            Focus::Dialog(control) => self.dialog_control(self.dialog()?, control.clone()),
        }
    }

    /// Every control there is now, the ones under a dialog included, in reading order. Tab follows this order,
    /// with one stop for each tree.
    pub fn controls(&self) -> Vec<Focus> {
        let parts = Part::ALL.into_iter();
        let controls = parts.flat_map(|part| self.controls_in(part, |tree| self.row_focuses(tree)));
        controls.collect()
    }

    /// Where Tab stops, in order: every control, but no heading, and of each tree only the row a person was last on.
    pub fn stops(&self) -> Vec<Focus> {
        let mut stops = self.order();
        stops.retain(|focus| !self.is_heading(focus));
        stops
    }

    /// Whether `focus` is a heading. The state moves the focus there where something opens, and no key does.
    pub fn is_heading(&self, focus: &Focus) -> bool {
        matches!(
            focus,
            Focus::View(InView::Top) | Focus::Chat(InView::Top) | Focus::Dialog(InDialog::Top)
        )
    }

    /// Every [control](Self::controls), but of each tree only the row a person was last on. It costs the same
    /// however many rows there are.
    pub fn order(&self) -> Vec<Focus> {
        let parts = Part::ALL.into_iter();
        parts.flat_map(|part| self.order_in(part)).collect()
    }

    /// Those of [`order`](Self::order) that are in one part of the page.
    pub fn order_in(&self, part: Part) -> Vec<Focus> {
        self.controls_in(part, |tree| {
            let current = self.tree(tree).map(Tree::current);
            let current = current.map(|key| Focus::row(tree, key));
            current.into_iter().collect()
        })
    }

    /// The controls there are now in one part of the page, with these rows of the tree in it.
    fn controls_in(&self, part: Part, rows: impl Fn(TreeId) -> Vec<Focus>) -> Vec<Focus> {
        let mut controls: Vec<Focus> = match part {
            Part::Header => {
                let header = BINDINGS.iter().filter_map(|it| it.does.in_header());
                header.map(Focus::Header).collect()
            }
            Part::Notices => {
                let notices = self.notices().iter().flat_map(|(key, _)| {
                    [
                        InNotices::Follow(key.clone()),
                        InNotices::Dismiss(key.clone()),
                    ]
                });
                notices.map(Focus::Notices).collect()
            }
            Part::Areas => Area::ALL.map(Focus::Area).into(),
            Part::Pane if self.pane_has_chats() => {
                let chats = self.chats_controls(Named {
                    find: InPane::FindChat,
                    clear: InPane::ClearChats,
                    new: InPane::NewChat,
                    within: InPane::ChatsWithin,
                    in_all: InPane::ChatsOfAll,
                    one: InPane::Chat,
                    more: InPane::MoreChats,
                    instead: InPane::LookInAll,
                });
                chats.into_iter().map(Focus::Pane).collect()
            }
            Part::Pane => {
                let pane = std::iter::once(Focus::Pane(InPane::Close));
                pane.chain(rows(TreeId::Side)).collect()
            }
            Part::View => self.view_controls().into_iter().map(Focus::View).collect(),
            Part::Details => [InDetails::Tabs, InDetails::Close]
                .map(Focus::Details)
                .into(),
            Part::Chat => {
                let controls = self.beside_controls().into_iter();
                controls.map(Focus::Chat).collect()
            }
            Part::Dialog => self.dialog_controls(rows(TreeId::Target)),
        };
        controls.retain(|focus| self.has(focus));
        controls
    }

    /// Whether there is such a [`control`](Self::control) now.
    fn has(&self, focus: &Focus) -> bool {
        match focus {
            // It is there without a job too. Each of a thousand is an option of it, and this is asked at each frame.
            Focus::View(InView::Job) => self.signals().is_some(),
            _ => self.control(focus).is_some(),
        }
    }

    /// What keys and clicks do at `focus`: what its [`control`](Self::control) does, and what leaves it. Under
    /// an open dialog or drawer every command is [refused](Refusal::Covered), and Escape still closes that.
    pub fn place(&self, focus: &Focus) -> Place<Offer> {
        let control = self.control(focus);
        let role = control.map_or(Kind::Inert, |control| control.kind);
        Place {
            kind: if self.covers(focus) {
                role.map(|_| Err(Refusal::Covered))
            } else {
                role
            },
            leave: self.left_by(focus),
            hears_shortcuts: !self.has_modal(),
        }
    }

    /// What leaves `focus`, as its [`place`](Self::place) has it.
    pub fn left_by(&self, focus: &Focus) -> Option<Offer> {
        if self.has_modal() || self.shows_notices() {
            Some(Ok(Command::Close))
        } else if *focus == Focus::Header(InHeader::Search) {
            Some(Ok(Command::LeaveSearch))
        } else if matches!(
            focus,
            Focus::Pane(InPane::FindChat)
                | Focus::View(InView::FindChat)
                | Focus::Chat(InView::FindChat)
        ) && !self.chats_typed().is_empty()
        {
            Some(Ok(Command::Write(Field::Chats, String::new())))
        } else if self.beside().is_some() && !matches!(focus, Focus::Chat(_)) {
            // What a person leaves there isn't the chat, whose answer goes on beside it.
            None
        } else {
            self.stop_offer().filter(Result::is_ok)
        }
    }

    /// The page's shortcuts, with what each does. There are none while the person has them off.
    pub fn shortcuts(&self) -> Vec<Shortcut<Offer>> {
        if !self.settings().has_shortcuts {
            return Vec::new();
        }
        let shortcuts = BINDINGS.into_iter().filter_map(|binding| {
            let command = match binding.does {
                // As the way there that stands in the layout does.
                Bound::Chats if self.has_areas() => Command::Open(self.way_to(Area::Chats)),
                does => does.does(),
            };
            if binding.does == Bound::Details && self.check_details().is_err() {
                return None;
            }
            Some(Shortcut {
                character: binding.character?,
                command: self.check(&command).map(|()| command),
            })
        });
        shortcuts.collect()
    }

    /// What the empty search field says: the context it searches, once its path is read.
    pub fn search_prompt(&self) -> String {
        self.path_shown()
            .map_or("Search".to_owned(), |names| format!("Search {names}"))
    }

    /// The path of the context that shows, once it is read.
    pub fn path_shown(&self) -> Option<String> {
        self.path().shown().map(path_label)
    }

    /// What stands for the context atop its views: its path, or where that can't be read what it was called last, or its id
    /// where nothing is known of it. The root has its name before anything was read.
    pub fn path_said(&self) -> Option<String> {
        let id = self.selected();
        let unnamed = || Subject {
            id,
            names: Vec::new(),
        };
        let last = || self.was_called().map(str::to_owned);
        let is_known = id == ContextId::ROOT || self.path().error().is_some();
        self.path_shown()
            .or_else(|| is_known.then(|| last().unwrap_or_else(|| unnamed().to_string())))
    }

    /// What the contexts are called that the item on view is placed in, the earliest first: each by its path, or by its id where
    /// that isn't known. Until any are read, only the chosen one is said. Of more than [`NAMED`], how many more there are. None for
    /// an item that only a filter puts where it is.
    pub fn places_said(&self) -> Vec<String> {
        let View::Item(view) = self.view() else {
            return Vec::new();
        };
        let called = |id: &ContextId| {
            if *id == self.selected() {
                return self.path_said();
            }
            view.names()?;
            Some(view::origin_label(view, &Location::Context(*id)))
        };
        let places = view.placements();
        let more = places.len().saturating_sub(NAMED);
        let more = (more > 0).then(|| format!("and {more} more"));
        let named = places.iter().take(NAMED).filter_map(called);
        named.chain(more).collect()
    }

    /// Whether a person can type in a field now, whatever covers it, or why not. It is what a write there is told, and
    /// another question than whether what Enter does there can be done, which an empty field's can't.
    pub fn check_typing(&self, field: Field) -> Result<(), Refusal> {
        self.check_uncovered(&Command::Write(field, String::new()))
    }

    /// What a control offers, whatever covers it.
    fn offer(&self, command: Command) -> Offer {
        self.check_uncovered(&command).map(|()| command)
    }

    fn button(&self, label: impl Into<String>, command: Command) -> Control {
        Control {
            label: label.into(),
            kind: Kind::Button(self.offer(command)),
        }
    }

    /// Whether all that failed of what shows is [tried again](crate::kit::load::Load::tries_again) already, or `None` where
    /// nothing failed: in the view, whatever covers it.
    pub(crate) fn view_tries_again(&self) -> Option<bool> {
        let own = match self.view() {
            View::Context(view) => view.covered().tries_again(),
            View::Item(view) => view.detail().tries_again(),
            View::Search(view) => view.asked().and_then(|asked| asked.found.tries_again()),
            View::Signals(view) => (*view.live() == Live::Ended).then_some(false),
            View::Session(_) => return self.chat_tries_again(),
            View::Chats | View::Sessions(_) | View::Unknown(_) => return None,
        };
        all_try([self.path().tries_again(), own])
    }

    /// The same of the session that shows, wherever it stands.
    pub(super) fn chat_tries_again(&self) -> Option<bool> {
        let chat = self.shown_chat();
        let side = chat.and_then(Chat::side).and_then(Load::tries_again);
        let thread = chat.and_then(|it| it.thread().tries_again());
        all_try([thread, side])
    }

    /// The same of one that stands beside the view.
    pub(crate) fn chat_beside_tries_again(&self) -> Option<bool> {
        self.beside().and_then(|_| self.chat_tries_again())
    }

    /// The button that reads again what couldn't be read, or `None` where nothing `tries`. While that is under way it says so
    /// where it stood, and nothing moves. A press then has what rests between two tries [go on at
    /// once](crate::command::Command::Reload), and does nothing to a request that is out.
    fn again(&self, name: &str, tries: Option<bool>) -> Option<Control> {
        let name = if tries? { TRYING } else { name };
        Some(self.button(name, Command::Reload))
    }

    fn link(&self, label: impl Into<String>, location: Location) -> Control {
        Control {
            label: label.into(),
            kind: Kind::Link(self.offer(Command::Open(location))),
        }
    }

    fn header_control(&self, control: InHeader) -> Control {
        let name = control.name();
        let counted = match control {
            InHeader::Search => {
                return Control {
                    label: name.to_owned(),
                    kind: Kind::Field {
                        submit: self.search(),
                    },
                };
            }
            InHeader::Signals => return self.link(name, Location::Signals),
            // Its name has what is drawn in it, which who speaks to the computer says.
            InHeader::Home => return self.link(HOME_NAME, Location::HOME),
            InHeader::Notices => match self.notices().len() {
                0 => None,
                count => Some(count.to_string()),
            },
            InHeader::Upload => match self.uploads_going() {
                0 => None,
                count => Some(format!("{count} under way")),
            },
            InHeader::Contexts
            | InHeader::Back
            | InHeader::Forward
            | InHeader::Help
            | InHeader::Settings => None,
        };
        let label = counted.map_or(name.to_owned(), |count| format!("{name}, {count}"));
        self.button(label, control.opens())
    }

    /// Searches the selected context, under the conditions that already narrow the search that shows.
    fn search(&self) -> Offer {
        let conditions = match self.view() {
            View::Search(view) => view.conditions().clone(),
            _ => Default::default(),
        };
        let terms = Terms::new(self.query(), conditions);
        let terms = terms.map_err(|error| Refusal::Unfinished(error.to_string()))?;
        self.offer(Command::Open(Location::Search {
            context: self.selected(),
            terms,
        }))
    }

    fn pane_control(&self, control: InPane) -> Option<Control> {
        let of_chats = match control {
            InPane::FindChat => Some(OfChats::Find),
            InPane::ClearChats => Some(OfChats::Clear),
            InPane::ChatsWithin => Some(OfChats::Within),
            InPane::ChatsOfAll => Some(OfChats::InAll),
            InPane::LookInAll => Some(OfChats::Instead),
            InPane::NewChat => Some(OfChats::New),
            InPane::Chat(id) => Some(OfChats::One(id)),
            InPane::MoreChats => Some(OfChats::More),
            InPane::Row(_) | InPane::Close => None,
        };
        if of_chats.is_some() != self.pane_has_chats() {
            return None;
        }
        if let Some(of_chats) = of_chats {
            return self.chats_control(of_chats);
        }
        Some(match control {
            InPane::FindChat
            | InPane::ClearChats
            | InPane::NewChat
            | InPane::ChatsWithin
            | InPane::ChatsOfAll
            | InPane::Chat(_)
            | InPane::MoreChats
            | InPane::LookInAll => return None,
            InPane::Close if self.has_drawer() => self.button("Close", Command::Close),
            InPane::Close => return None,
            InPane::Row(key) => self.keyed_row(TreeId::Side, key)?,
        })
    }

    fn details_control(&self, control: InDetails) -> Control {
        match control {
            InDetails::Tabs => {
                let shown = self.details_tab();
                let tabs =
                    Tab::ALL.map(|tab| (tab.name().to_owned(), self.offer(Command::ShowTab(tab))));
                Control {
                    label: DETAILS.to_owned(),
                    kind: Kind::Choice {
                        chosen: Tab::ALL.iter().position(|tab| *tab == shown),
                        options: tabs.into(),
                        // They stand side by side, so Up and Down are for what is under them.
                        keys: vec![(Key::Up, None), (Key::Down, None)],
                    },
                }
            }
            InDetails::Close => self.button(CLOSE_DETAILS, Command::ToggleDetails),
        }
    }

    fn notice_control(&self, control: &InNotices) -> Option<Control> {
        let (InNotices::Follow(key) | InNotices::Dismiss(key)) = control;
        let notice = self.notices().get(key)?;
        Some(match control {
            // What is wrong with the look is told in the settings, where its sets are chosen.
            InNotices::Follow(NoticeKey::Look) => Control {
                label: notice.text.clone(),
                kind: Kind::Link(self.offer(Command::ShowSettings)),
            },
            // Each of them says there why, and is tried again.
            InNotices::Follow(NoticeKey::Uploads) => Control {
                label: notice.text.clone(),
                kind: Kind::Link(self.offer(Command::Begin(Task::Upload))),
            },
            InNotices::Follow(_) => self.link(&notice.text, notice.to.clone()),
            InNotices::Dismiss(_) => self.button("Dismiss", Command::Dismiss(key.clone())),
        })
    }
}

/// A path as a person writes it.
pub(crate) fn path_label(path: &Path) -> String {
    let names: Vec<&str> = path.names().map(|name| name.as_str()).collect();
    if names.is_empty() {
        "root".to_owned()
    } else {
        names.join("/")
    }
}

/// What can be done with a context, in order. The root has them too, and says why some can't be done with it.
pub const CONTEXT_TASKS: [Task; 5] = [
    Task::CreateContext,
    Task::RenameContext,
    Task::MoveContext,
    Task::EditRules,
    Task::DeleteContext,
];

/// What one of those is called.
fn context_label(task: Task) -> Option<&'static str> {
    Some(match task {
        Task::CreateContext => "New context",
        Task::EditRules => "Tool rules",
        Task::RenameContext => "Rename",
        Task::MoveContext => "Move",
        Task::DeleteContext => "Delete",
        Task::DeleteItem
        | Task::RenameChat(..)
        | Task::DeleteChat(..)
        | Task::FilterSearch
        | Task::LookWithin
        | Task::Upload
        | Task::Citations
        | Task::Answers
        | Task::Events => return None,
    })
}
