//! Everything the client shows, and what each command does to it.

use std::num::NonZeroU64;

use mikoshi_domain::contexts::{Contents, Context, Move, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use native_sdk::page::{At, PageRequest};

use crate::command::{Change, Command, Field, FilterEdit, Kind, NoticeKey, Refusal, Task};
use crate::dialog::{Dialog, Subject};
use crate::filter::{FilterDraft, Purpose};
use crate::focus::{Focus, InDialog, InFilter, InHeader, InPane, InView};
use crate::kit::history::History;
use crate::kit::load::Load;
use crate::kit::notices::{Notice, Notices};
use crate::location::Location;
use crate::request::{Answer, Outcome, Report, Request, is_unanswered, trouble};
use crate::tree::{Rest, RowKey, Tree, TreeId};
use crate::view::View;

/// How a client opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    /// Where.
    pub location: Location,
    /// The person's time zone.
    pub zone: Zone,
    /// Whether the window has room for the side pane beside the view.
    pub is_wide: bool,
    /// Whether the side pane shows where there is room, as it was left the last time.
    pub shows_contexts: bool,
}

impl Default for Start {
    /// A wide window at the root, with the side pane, in UTC.
    fn default() -> Self {
        Self {
            location: Location::HOME,
            zone: Zone::UTC,
            is_wide: true,
            shows_contexts: true,
        }
    }
}

/// Everything the client shows. Only commands and answers change it, so every state is one a person could
/// reach, and no two parts of it disagree.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    zone: Zone,
    history: History<Location>,
    selected: ContextId,
    path: Load<Path, Error>,
    view: View,
    tree: Tree,
    pane: Pane,
    shows_contexts: bool,
    query: String,
    overlay: Option<Overlay>,
    notices: Notices<NoticeKey, Location>,
    sending: Option<Sending>,
    undo: Vec<Change>,
    focus: Focus,
    asks_focus: bool,
}

/// How the side pane stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    /// Beside the view.
    Docked,
    /// A drawer over the view.
    Drawer {
        /// Whether it is open.
        is_open: bool,
    },
}

/// What is open on top of the page, one thing at a time.
#[derive(Debug, Clone, PartialEq)]
enum Overlay {
    Notices,
    Dialog(Box<Dialog>, Option<Error>),
}

#[derive(Debug, Clone, PartialEq)]
struct Sending {
    change: Change,
    from: Origin,
}

/// Who waits for a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// The open dialog, which shows what becomes of it.
    Dialog,
    /// A dialog that was closed since, so nobody does.
    ClosedDialog,
    /// No dialog.
    Command,
    /// [`Command::Undo`].
    Undo,
}

const UNDO_LIMIT: usize = 50;

impl Default for State {
    fn default() -> Self {
        Self::new(Start::default())
    }
}

/// What shows.
impl State {
    /// The state a client opens in, waiting for its first reads.
    pub fn new(start: Start) -> Self {
        let mut state = Self {
            zone: start.zone,
            history: History::default(),
            selected: ContextId::ROOT,
            path: Load::Reading(None),
            view: View::Signals,
            tree: Tree::new(),
            pane: if start.is_wide {
                Pane::Docked
            } else {
                Pane::Drawer { is_open: false }
            },
            shows_contexts: start.shows_contexts,
            query: String::new(),
            overlay: None,
            notices: Notices::default(),
            sending: None,
            undo: Vec::new(),
            focus: Focus::View(InView::Top),
            asks_focus: false,
        };
        state.show(start.location);
        state
    }

    /// Where the client is.
    pub fn location(&self) -> Location {
        self.view.location(self.selected)
    }

    /// The selected context, which is the one the location is in, or was in last when it spans every context.
    pub fn selected(&self) -> ContextId {
        self.selected
    }

    /// The way down to the selected context.
    pub fn path(&self) -> &Load<Path, Error> {
        &self.path
    }

    /// What the main pane shows.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// The side pane's tree, or the open dialog's, when it has one.
    pub fn tree(&self, tree: TreeId) -> Option<&Tree> {
        match tree {
            TreeId::Side => Some(&self.tree),
            TreeId::Target => self.dialog()?.tree(),
        }
    }

    /// The context a tree marks: the selected one, or the one chosen in the open dialog.
    pub fn marked(&self, tree: TreeId) -> Option<ContextId> {
        match (tree, self.dialog()) {
            (TreeId::Side, _) => Some(self.selected),
            (TreeId::Target, Some(Dialog::MoveContext { parent, .. })) => *parent,
            (TreeId::Target, _) => None,
        }
    }

    /// Whether the side pane shows, beside the view or as the open drawer.
    pub fn shows_contexts(&self) -> bool {
        match self.pane {
            Pane::Docked => self.shows_contexts,
            Pane::Drawer { is_open } => is_open,
        }
    }

    /// Whether the side pane is a drawer over the view, which is modal while it shows.
    pub fn has_drawer(&self) -> bool {
        matches!(self.pane, Pane::Drawer { .. })
    }

    /// The text in the search field.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The open dialog.
    pub fn dialog(&self) -> Option<&Dialog> {
        match &self.overlay {
            Some(Overlay::Dialog(dialog, _)) => Some(dialog),
            _ => None,
        }
    }

    /// Why what the open dialog last sent wasn't done, to show in it.
    pub fn trouble(&self) -> Option<String> {
        match &self.overlay {
            Some(Overlay::Dialog(_, error)) => error.as_ref().map(trouble),
            _ => None,
        }
    }

    /// Whether the list of notices is open.
    pub fn shows_notices(&self) -> bool {
        self.overlay == Some(Overlay::Notices)
    }

    /// The notices.
    pub fn notices(&self) -> &Notices<NoticeKey, Location> {
        &self.notices
    }

    /// The change being sent.
    pub fn sending(&self) -> Option<&Change> {
        self.sending.as_ref().map(|sending| &sending.change)
    }

    /// The zone times are shown and typed in.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    /// Where the focus is: where the UI last said, or where the state has just asked for it.
    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    fn is_frozen(&self) -> bool {
        let from = self.sending.as_ref().map(|sending| sending.from);
        from == Some(Origin::Dialog)
    }

    /// The context as the tree or the path has it.
    fn subject(&self, id: ContextId) -> Subject {
        let path = self.path.shown().filter(|_| id == self.selected);
        let path = path.map(|path| path.names().map(ToString::to_string).collect());
        let names = path.or_else(|| self.tree.names(id)).unwrap_or_default();
        Subject { id, names }
    }

    fn selected_context(&self) -> Result<&Context, Refusal> {
        let path = self.path.shown().ok_or(Refusal::NotRead)?;
        path.contexts().last().ok_or(Refusal::NotRead)
    }

    /// Everything the state waits for. Whoever runs it starts these, cancels what isn't among them any more,
    /// and hands what comes back to [`answer`](Self::answer).
    pub fn waits_for(&self) -> Vec<Request> {
        let path = self
            .path
            .is_reading()
            .then_some(Request::Path(self.selected));
        let view = self.view.waits_for(self.selected);
        let change = self.sending().cloned().map(Request::Change);
        let trees = [TreeId::Side, TreeId::Target].into_iter();
        let pages = trees.filter_map(|id| Some((id, self.tree(id)?)));
        let pages = pages.flat_map(|(tree, read)| {
            read.waits_for()
                .map(move |(parent, page)| Request::Children(tree, parent, page.clone()))
        });
        let first = [change, path, view].into_iter().flatten();
        first.chain(pages).collect()
    }
}

/// Commands.
impl State {
    /// Whether `command` can be run now, and why not. Every control and every way of giving a command asks
    /// here.
    pub fn check(&self, command: &Command) -> Result<(), Refusal> {
        let when = |is_so: bool, refusal: Refusal| is_so.then_some(()).ok_or(refusal);
        let uncovered = when(self.dialog().is_none(), Refusal::Covered);
        let thawed = when(!self.is_frozen(), Refusal::Busy);
        match command {
            Command::Open(_) | Command::Reload | Command::LeaveSearch => Ok(()),
            Command::Back => when(self.history.has_back(), Refusal::NowhereToGo),
            Command::Forward => when(self.history.has_forward(), Refusal::NowhereToGo),
            Command::ToggleContexts
            | Command::ToggleNotices
            | Command::ShowHelp
            | Command::EditSearch => uncovered,
            Command::Dismiss(key) => when(self.notices.get(key).is_some(), Refusal::NotThere),
            Command::Close => when(
                self.overlay.is_some() || self.pane == (Pane::Drawer { is_open: true }),
                Refusal::NotThere,
            ),
            Command::Expand(..)
            | Command::Collapse(..)
            | Command::ReadMore(..)
            | Command::GoToRow(..) => self.check_tree(command),
            Command::ShowPage(number) => {
                let View::Context(view) = &self.view else {
                    return Err(Refusal::NotThere);
                };
                let shown = view.covered.shown().ok_or(Refusal::NotThere)?;
                let known = number.get() <= shown.number().get() || shown.page.more;
                when(known && *number != shown.number(), Refusal::NotThere)
            }
            Command::ShowPageSize(_) => {
                when(matches!(self.view, View::Context(_)), Refusal::NotThere)
            }
            Command::Begin(task) => uncovered.and_then(|()| self.check_task(*task)),
            Command::Write(Field::Search, _) => Ok(()),
            Command::Write(field, _) => {
                let text = self.dialog().and_then(|dialog| dialog.text(*field));
                when(text.is_some(), Refusal::NotThere).and(thawed)
            }
            Command::ChooseKind(_) => {
                let creates = matches!(self.dialog(), Some(Dialog::CreateContext { .. }));
                when(creates, Refusal::NotThere).and(thawed)
            }
            Command::ChooseParent(parent) => {
                let tree = self.tree(TreeId::Target).ok_or(Refusal::NotThere)?;
                let is_there = tree.contents(*parent).is_some();
                when(is_there, Refusal::NotThere).and(thawed)
            }
            Command::EditFilter(edit) => {
                let filter = self.dialog().and_then(Dialog::filter);
                filter.ok_or(Refusal::NotThere)?.check(edit).and(thawed)
            }
            Command::Change(change) => self.check_change(change),
            Command::Undo => {
                when(self.sending.is_none(), Refusal::Busy)?;
                when(!self.undo.is_empty(), Refusal::NothingToUndo)
            }
        }
    }

    fn check_tree(&self, command: &Command) -> Result<(), Refusal> {
        let (Command::Expand(tree, id)
        | Command::Collapse(tree, id)
        | Command::ReadMore(tree, id)
        | Command::GoToRow(
            tree,
            RowKey::Context(id) | RowKey::More(id) | RowKey::Unreadable(id, _),
        )) = command
        else {
            return Err(Refusal::NotThere);
        };
        let tree = self.tree(*tree).ok_or(Refusal::NotThere)?;
        let is_so = match command {
            Command::Expand(..) => tree.is_open(*id) == Some(false),
            Command::Collapse(..) => tree.is_open(*id) == Some(true),
            Command::ReadMore(..) => {
                matches!(tree.rest(*id), Some(Rest::More(_) | Rest::Failed(..)))
            }
            Command::GoToRow(_, key) => tree.shows(*key),
            _ => false,
        };
        is_so.then_some(()).ok_or(Refusal::NotThere)
    }

    fn check_task(&self, task: Task) -> Result<(), Refusal> {
        match task {
            Task::CreateContext => match self.selected_context()?.contents() {
                Contents::Query(_) => Err(Refusal::HoldsNone),
                Contents::Explicit | Contents::Unknown(_) => Ok(()),
            },
            Task::RenameContext | Task::MoveContext | Task::DeleteContext => {
                if self.selected == ContextId::ROOT {
                    return Err(Refusal::Root);
                }
                self.selected_context().map(|_| ())
            }
            Task::DeleteItem => match &self.view {
                View::Item(view) if view.detail.shown().is_some() => Ok(()),
                _ => Err(Refusal::NotThere),
            },
            Task::FilterSearch => match &self.view {
                View::Search(_) => Ok(()),
                _ => Err(Refusal::NotThere),
            },
        }
    }

    fn check_change(&self, change: &Change) -> Result<(), Refusal> {
        if self.sending.is_some() {
            return Err(Refusal::Busy);
        }
        match change {
            Change::CreateContext(new) => match self.contents(new.parent) {
                Some(Contents::Query(_)) => Err(Refusal::HoldsNone),
                _ => Ok(()),
            },
            Change::RenameContext(ContextId::ROOT, _)
            | Change::MoveContext(ContextId::ROOT, _)
            | Change::DeleteContext {
                context: ContextId::ROOT,
                ..
            } => Err(Refusal::Root),
            Change::RetryIngest(item) => match &self.view {
                View::Item(view) if view.id == *item => {
                    let detail = view.detail.shown();
                    let ingest = detail.map(|detail| &detail.item.ingest);
                    match ingest {
                        Some(ingest) if !ingest.is_retryable() => Err(Refusal::NotRetryable),
                        _ => Ok(()),
                    }
                }
                _ => Ok(()),
            },
            Change::RenameContext(..)
            | Change::MoveContext(..)
            | Change::DeleteContext { .. }
            | Change::DeleteItem(_) => Ok(()),
        }
    }

    fn contents(&self, id: ContextId) -> Option<&Contents> {
        let path = self.path.shown().into_iter().flat_map(Path::contexts);
        let on_path = path.into_iter().find(|context| context.id() == id);
        on_path
            .map(Context::contents)
            .or_else(|| self.tree.contents(id))
    }

    /// Runs `command`, or says why not, and then nothing has changed. What has to be read or sent for it is
    /// in [`waits_for`](Self::waits_for) afterwards.
    pub fn run(&mut self, command: Command) -> Result<(), Refusal> {
        self.check(&command)?;
        self.apply(command)?;
        self.keep_focus();
        Ok(())
    }

    fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        match command {
            Command::Open(location) => self.open(location),
            Command::Back => {
                if let Some(to) = self.history.back(self.location()) {
                    self.show(to);
                }
            }
            Command::Forward => {
                if let Some(to) = self.history.forward(self.location()) {
                    self.show(to);
                }
            }
            Command::Reload => {
                self.path.again();
                self.tree.read_again();
                self.view.read_again();
            }
            Command::ToggleContexts => match self.pane {
                Pane::Docked => self.shows_contexts = !self.shows_contexts,
                Pane::Drawer { is_open: true } => self.close(),
                Pane::Drawer { is_open: false } => {
                    self.overlay = None;
                    self.pane = Pane::Drawer { is_open: true };
                    self.ask_focus(Focus::Pane(InPane::Row(self.tree.current())));
                }
            },
            Command::ToggleNotices if self.shows_notices() => self.close(),
            Command::ToggleNotices => self.overlay = Some(Overlay::Notices),
            Command::Dismiss(key) => self.notices.clear(&key),
            Command::ShowHelp => self.ask(Dialog::Help),
            Command::EditSearch => {
                self.overlay = None;
                self.close_drawer();
                self.ask_focus(Focus::Header(InHeader::Search));
            }
            Command::LeaveSearch => self.ask_focus(Focus::View(InView::Top)),
            Command::Expand(tree, id) => self.with_tree(tree, |tree| tree.open(id)),
            Command::Collapse(tree, id) => self.with_tree(tree, |tree| tree.close(id)),
            Command::ReadMore(tree, id) => self.with_tree(tree, |tree| tree.read_more(id)),
            Command::GoToRow(tree, key) => {
                self.with_tree(tree, |tree| tree.go_to(key));
                self.ask_focus(Focus::row(tree, key));
            }
            Command::ShowPage(number) => self.show_page(|page| page.at = At::Number(number)),
            Command::ShowPageSize(size) => self.show_page(|page| {
                *page = PageRequest {
                    at: At::Number(NonZeroU64::MIN),
                    size: Some(size),
                };
            }),
            Command::Begin(task) => self.begin(task)?,
            Command::Close => self.close(),
            Command::Write(field, text) => self.write(field, text),
            Command::ChooseKind(chosen) => {
                if let Some(Dialog::CreateContext { kind, .. }) = self.dialog_mut() {
                    *kind = chosen;
                }
            }
            Command::ChooseParent(chosen) => {
                if let Some(Dialog::MoveContext { parent, tree, .. }) = self.dialog_mut() {
                    *parent = Some(chosen);
                    tree.go_to(RowKey::Context(chosen));
                }
            }
            Command::EditFilter(edit) => self.edit_filter(edit),
            Command::Change(change) => {
                let is_dialogs = self.dialog().map(|dialog| dialog.command(&self.zone))
                    == Some(Ok(Command::Change(change.clone())));
                let from = if is_dialogs {
                    Origin::Dialog
                } else {
                    Origin::Command
                };
                self.send(change, from);
            }
            Command::Undo => {
                if let Some(change) = self.undo.last().cloned() {
                    self.send(change, Origin::Undo);
                }
            }
        }
        Ok(())
    }

    /// Goes to `location` as a new step of the history. Opening where the client already is reads it again.
    fn open(&mut self, location: Location) {
        let from = self.location();
        if from != location {
            self.history.leave(from);
        }
        self.show(location);
    }

    fn show(&mut self, location: Location) {
        if let Some(context) = location.context()
            && context != self.selected
        {
            self.selected = context;
            self.path = Load::Reading(None);
            self.tree.go_to(RowKey::Context(context));
        }
        self.view = View::at(location);
        self.query = match &self.view {
            View::Search(view) => {
                let asked = view.asked.as_ref();
                asked
                    .map(|asked| asked.query.as_str().to_owned())
                    .unwrap_or_default()
            }
            _ => String::new(),
        };
        let was_covered = self.close_drawer() || self.overlay.is_some();
        self.drop_overlay();
        if was_covered || matches!(self.focus, Focus::View(_) | Focus::Dialog(_)) {
            self.ask_focus(Focus::View(InView::Top));
        }
    }

    fn show_page(&mut self, change: impl FnOnce(&mut PageRequest)) {
        if let View::Context(view) = &mut self.view {
            change(&mut view.page);
            view.covered.again();
        }
    }

    fn with_tree(&mut self, tree: TreeId, change: impl FnOnce(&mut Tree)) {
        let tree = match tree {
            TreeId::Side => Some(&mut self.tree),
            TreeId::Target => self.dialog_mut().and_then(Dialog::tree_mut),
        };
        if let Some(tree) = tree {
            change(tree);
        }
    }

    fn begin(&mut self, task: Task) -> Result<(), Refusal> {
        let subject = self.subject(self.selected);
        let dialog = match task {
            Task::CreateContext => Dialog::CreateContext {
                parent: subject,
                name: String::new(),
                kind: Kind::Explicit,
                filter: FilterDraft::new(Purpose::Context),
            },
            Task::RenameContext => Dialog::RenameContext {
                context: subject,
                name: self.selected_context()?.name().to_string(),
            },
            Task::MoveContext => Dialog::MoveContext {
                context: subject,
                tree: Tree::new(),
                parent: None,
            },
            Task::DeleteContext => Dialog::DeleteContext {
                context: subject,
                descendants: 0,
            },
            Task::DeleteItem => {
                let View::Item(view) = &self.view else {
                    return Err(Refusal::NotThere);
                };
                let detail = view.detail.shown().ok_or(Refusal::NotThere)?;
                Dialog::DeleteItem {
                    item: view.id,
                    name: detail.item.name.clone(),
                    placements: detail.item.placements.len(),
                }
            }
            Task::FilterSearch => {
                let View::Search(view) = &self.view else {
                    return Err(Refusal::NotThere);
                };
                Dialog::FilterSearch {
                    context: self.selected,
                    query: view.terms().query,
                    filter: FilterDraft::of(&view.conditions, view.refused(), &self.zone),
                }
            }
        };
        self.ask(dialog);
        Ok(())
    }

    /// Opens `dialog` with the focus on its first control that edits or chooses, or else on its heading.
    fn ask(&mut self, dialog: Dialog) {
        let focus = match &dialog {
            Dialog::CreateContext { .. } | Dialog::RenameContext { .. } => InDialog::Name,
            Dialog::MoveContext { tree, .. } => InDialog::Row(tree.current()),
            Dialog::FilterSearch { filter, .. } if filter.drafts().is_empty() => {
                InDialog::Filter(InFilter::Add)
            }
            Dialog::FilterSearch { .. } => InDialog::Filter(InFilter::Field(0)),
            Dialog::Help | Dialog::DeleteContext { .. } | Dialog::DeleteItem { .. } => {
                InDialog::Top
            }
        };
        self.overlay = Some(Overlay::Dialog(Box::new(dialog), None));
        self.ask_focus(Focus::Dialog(focus));
    }

    /// Closes what is on top: a dialog, then the notices, then the drawer. The focus goes back to the control
    /// that opens it.
    fn close(&mut self) {
        let focus = match &self.overlay {
            Some(Overlay::Dialog(dialog, _)) => match **dialog {
                Dialog::Help => Focus::Header(InHeader::Help),
                Dialog::CreateContext { .. } => Focus::Pane(InPane::Begin(Task::CreateContext)),
                Dialog::RenameContext { .. } => Focus::Pane(InPane::Begin(Task::RenameContext)),
                Dialog::MoveContext { .. } => Focus::Pane(InPane::Begin(Task::MoveContext)),
                Dialog::DeleteContext { .. } => Focus::Pane(InPane::Begin(Task::DeleteContext)),
                Dialog::DeleteItem { .. } => Focus::View(InView::Delete),
                Dialog::FilterSearch { .. } => Focus::View(InView::Filters),
            },
            Some(Overlay::Notices) => Focus::Header(InHeader::Notices),
            None => {
                self.close_drawer();
                Focus::Header(InHeader::Contexts)
            }
        };
        self.drop_overlay();
        let is_hidden = matches!(focus, Focus::Pane(_)) && !self.shows_contexts();
        self.ask_focus(if is_hidden {
            Focus::View(InView::Top)
        } else {
            focus
        });
    }

    fn drop_overlay(&mut self) {
        self.overlay = None;
        if let Some(sending) = &mut self.sending
            && sending.from == Origin::Dialog
        {
            sending.from = Origin::ClosedDialog;
        }
    }

    fn close_drawer(&mut self) -> bool {
        let was_open = self.pane == (Pane::Drawer { is_open: true });
        if was_open {
            self.pane = Pane::Drawer { is_open: false };
        }
        was_open
    }

    fn dialog_mut(&mut self) -> Option<&mut Dialog> {
        match &mut self.overlay {
            Some(Overlay::Dialog(dialog, _)) => Some(dialog),
            _ => None,
        }
    }

    fn write(&mut self, field: Field, text: String) {
        match field {
            Field::Search => self.query = text,
            Field::Name => {
                if let Some(
                    Dialog::CreateContext { name, .. } | Dialog::RenameContext { name, .. },
                ) = self.dialog_mut()
                {
                    *name = text;
                }
            }
            Field::Condition(index) => {
                if let Some(filter) = self.dialog_mut().and_then(Dialog::filter_mut) {
                    filter.write(index, text);
                }
            }
        }
    }

    fn edit_filter(&mut self, edit: FilterEdit) {
        let (is_new, is_removal) = match edit {
            FilterEdit::Add => (true, false),
            FilterEdit::Remove(_) => (false, true),
            _ => (false, false),
        };
        let Some(filter) = self.dialog_mut().and_then(Dialog::filter_mut) else {
            return;
        };
        filter.edit(edit);
        let focus = match filter.drafts().len().checked_sub(1) {
            _ if is_removal => Some(InFilter::Add),
            Some(last) if is_new => Some(InFilter::Field(last)),
            _ => None,
        };
        if let Some(focus) = focus {
            self.ask_focus(Focus::Dialog(InDialog::Filter(focus)));
        }
    }

    fn send(&mut self, change: Change, from: Origin) {
        if let Some(Overlay::Dialog(_, error)) = &mut self.overlay
            && from == Origin::Dialog
        {
            *error = None;
        }
        self.sending = Some(Sending { change, from });
    }
}

/// What the UI reports.
impl State {
    /// Says whether the window has room for the side pane beside the view.
    pub fn set_wide(&mut self, is_wide: bool) {
        match (is_wide, self.pane) {
            (true, Pane::Drawer { .. }) => self.pane = Pane::Docked,
            (false, Pane::Docked) => self.pane = Pane::Drawer { is_open: false },
            _ => {}
        }
        self.keep_focus();
    }

    /// Says where the focus is. It counts for nothing while the state has asked for it elsewhere and the UI
    /// hasn't [taken](Self::take_focus) that yet.
    pub fn focus_is(&mut self, focus: Focus) {
        if !self.asks_focus {
            match focus {
                Focus::Pane(InPane::Row(key)) => self.tree.go_to(key),
                Focus::Dialog(InDialog::Row(key)) => {
                    self.with_tree(TreeId::Target, |tree| tree.go_to(key));
                }
                _ => {}
            }
            self.focus = focus;
        }
    }

    /// Where the UI has to move the focus, once for each time the state asks.
    pub fn take_focus(&mut self) -> Option<Focus> {
        std::mem::take(&mut self.asks_focus).then(|| self.focus.clone())
    }

    /// Moves the focus from what is gone to what is nearest, so that it is always on something that shows.
    fn keep_focus(&mut self) {
        let is_under_dialog =
            self.dialog().is_some() && !matches!(self.focus, Focus::Dialog(_) | Focus::Elsewhere);
        if self.focus == Focus::Elsewhere
            || (self.control(&self.focus).is_some() && !is_under_dialog)
        {
            return;
        }
        let row = |id: TreeId| Some(Focus::row(id, self.tree(id)?.current()));
        let nearest = match self.focus {
            Focus::Pane(InPane::Row(_)) if self.shows_contexts() => row(TreeId::Side),
            Focus::Dialog(InDialog::Row(_)) => row(TreeId::Target),
            _ => None,
        };
        let top = if self.dialog().is_some() {
            Focus::Dialog(InDialog::Top)
        } else {
            Focus::View(InView::Top)
        };
        self.ask_focus(nearest.filter(|_| !is_under_dialog).unwrap_or(top));
    }

    fn ask_focus(&mut self, focus: Focus) {
        self.focus = focus;
        self.asks_focus = true;
    }
}

/// What comes back.
impl State {
    /// Takes an answer. One that nothing waits for any more changes nothing. What became of a change comes
    /// back as a report.
    pub fn answer(&mut self, answer: Answer) -> Option<Report> {
        let report = self.take(answer);
        self.keep_focus();
        report
    }

    fn take(&mut self, answer: Answer) -> Option<Report> {
        match answer {
            Answer::Path(context, path) => {
                if context == self.selected && self.path.is_reading() {
                    self.path.settle(path);
                    if let Load::Ready(path) = &self.path {
                        self.tree.reveal(path);
                    }
                }
            }
            Answer::Children(tree, parent, page, children) => {
                let mut went_to = None;
                self.with_tree(tree, |tree| went_to = tree.answer(parent, &page, children));
                if let Some(key) = went_to
                    && self.focus == Focus::row(tree, RowKey::More(parent))
                {
                    self.ask_focus(Focus::row(tree, key));
                }
            }
            Answer::Covered(context, page, covered) => {
                if let View::Context(view) = &mut self.view
                    && (context, &page) == (self.selected, &view.page)
                {
                    view.covered.settle(covered);
                }
            }
            Answer::Item(item, detail) => {
                if let View::Item(view) = &mut self.view
                    && item == view.id
                    && view.detail.is_reading()
                {
                    view.names = None;
                    view.detail.settle(*detail);
                }
            }
            Answer::Names(item, names) => {
                if let View::Item(view) = &mut self.view
                    && item == view.id
                {
                    view.names = Some(names);
                }
            }
            Answer::Search(search, found) => {
                if self.view.waits_for(self.selected) == Some(Request::Search(search))
                    && let View::Search(view) = &mut self.view
                    && let Some(asked) = &mut view.asked
                {
                    asked.found.settle(found);
                }
            }
            Answer::Change(change, result) => {
                let sending = self.sending.take_if(|sending| sending.change == change)?;
                match &result {
                    Ok(outcome) => self.done(&sending, outcome),
                    Err(error) => self.failed(&sending, error),
                }
                return Some(Report { change, result });
            }
        }
        None
    }

    fn done(&mut self, sending: &Sending, outcome: &Outcome) {
        self.notices
            .clear(&NoticeKey::Failed(sending.change.clone()));
        if sending.from == Origin::Dialog {
            self.close();
        }
        match (&sending.change, outcome) {
            (_, Outcome::Created(context)) => {
                self.tree.put(context);
                if sending.from == Origin::ClosedDialog {
                    self.view.read_again();
                } else {
                    self.open(Location::Context(context.id()));
                }
            }
            (_, Outcome::Altered { before, after }) => {
                match sending.from {
                    Origin::Undo => _ = self.undo.pop(),
                    _ => self.keep_undo(before, after),
                }
                self.tree.put(after);
                self.path.again();
                self.view.read_again();
            }
            (Change::DeleteContext { context, .. }, _) => self.deleted(*context),
            (Change::DeleteItem(item), _) => match &self.view {
                View::Item(view) if view.id == *item => self.show(Location::Context(self.selected)),
                _ => self.view.read_again(),
            },
            (Change::RetryIngest(item), Outcome::Retried(state)) => {
                if let View::Item(view) = &mut self.view
                    && view.id == *item
                    && let Load::Ready(detail) | Load::Reading(Some(detail)) = &mut view.detail
                {
                    detail.item.ingest = state.clone();
                }
            }
            _ => {}
        }
    }

    /// Opens the deleted context's parent in its place, when what shows was in it.
    fn deleted(&mut self, context: ContextId) {
        let path = self.path.shown().map_or(&[][..], Path::contexts);
        let on_path = path
            .iter()
            .find(|it| it.id() == context)
            .map(Context::parent);
        let parent = on_path.unwrap_or_else(|| self.tree.parent(context));
        let is_inside = on_path.is_some()
            || context == self.selected
            || self.tree.is_below(self.selected, context);
        self.tree.remove(context);
        if is_inside {
            self.show(Location::Context(parent.unwrap_or(ContextId::ROOT)));
        } else {
            self.view.read_again();
        }
    }

    fn keep_undo(&mut self, before: &Context, after: &Context) {
        let id = before.id();
        let renamed = before.name() != after.name();
        self.undo.extend(match before.parent() {
            Some(parent) if after.parent() != Some(parent) => {
                let name = renamed.then(|| before.name().clone());
                Some(Change::MoveContext(id, Move { parent, name }))
            }
            _ if renamed => Some(Change::RenameContext(id, before.name().clone())),
            _ => None,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    /// Shows why a change wasn't done. A delete that has to be confirmed with a count asks for it instead,
    /// with the focus off the button, so that an Enter already on its way confirms nothing.
    fn failed(&mut self, sending: &Sending, error: &Error) {
        let Sending { change, from } = sending;
        if *from == Origin::Undo && !is_unanswered(error) {
            self.undo.pop();
        }
        if let (Error::Unconfirmed { descendants }, Change::DeleteContext { context, .. }) =
            (error, change)
        {
            match (from, &mut self.overlay) {
                (Origin::Dialog, Some(Overlay::Dialog(dialog, _))) => {
                    if let Dialog::DeleteContext {
                        descendants: asked, ..
                    } = &mut **dialog
                    {
                        *asked = *descendants;
                    }
                    self.ask_focus(Focus::Dialog(InDialog::Top));
                    return;
                }
                (Origin::ClosedDialog, _) => return,
                (_, Some(Overlay::Dialog(..))) => {}
                _ => {
                    let dialog = Dialog::DeleteContext {
                        context: self.subject(*context),
                        descendants: *descendants,
                    };
                    self.ask(dialog);
                    return;
                }
            }
        }
        if let (Origin::Dialog, Some(Overlay::Dialog(dialog, shown))) = (from, &mut self.overlay) {
            if let (Error::Conditions { refused, .. }, Some(filter)) = (error, dialog.filter_mut())
            {
                filter.refuse(refused);
            }
            *shown = Some(error.clone());
            return;
        }
        let to = match change {
            Change::CreateContext(new) => Location::Context(new.parent),
            Change::RenameContext(id, _)
            | Change::MoveContext(id, _)
            | Change::DeleteContext { context: id, .. } => Location::Context(*id),
            Change::DeleteItem(item) | Change::RetryIngest(item) => Location::Item {
                context: self.selected,
                item: *item,
            },
        };
        let text = trouble(error);
        let key = NoticeKey::Failed(change.clone());
        self.notices.set(key, Notice { text, to });
    }

    /// Answers what the state waits for with what `answer` makes of each request, and what it then waits for,
    /// until nothing is left or `answer` gives nothing more. What it leaves stays under way, so a test or a
    /// capture can show that too.
    pub fn settle_with(&mut self, answer: impl Fn(&Request) -> Option<Answer>) -> Vec<Report> {
        let mut reports = Vec::new();
        loop {
            let before = self.clone();
            let answers: Vec<Answer> = self.waits_for().iter().filter_map(&answer).collect();
            reports.extend(answers.into_iter().filter_map(|answer| self.answer(answer)));
            if *self == before {
                return reports;
            }
        }
    }
}
