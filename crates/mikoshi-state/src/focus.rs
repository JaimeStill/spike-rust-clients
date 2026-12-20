//! Every control there is, what it is to a person, and what using it sends.
//!
//! A [`Focus`] names a region and the control in it. The UI draws [`State::control`] for each, and reports
//! which one has the focus. A click and a key both go through [`State::place`], so they can't differ.

use std::num::{NonZeroU16, NonZeroU64};
use std::ops::Range;

use mikoshi_domain::contexts::Contents;
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::filter::{Arity, FieldKind};
use mikoshi_domain::id::{ContextId, ItemId};

use crate::command::{Change, Command, Field, FilterEdit, Kind, NoticeKey, Refusal, Task};
use crate::dialog::Dialog;
use crate::filter::FilterDraft;
use crate::kit::router::{Key, Place, Role, Shortcut};
use crate::location::{Location, Terms};
use crate::state::State;
use crate::tree::{Rest, Row, RowKey, Shows, Tree, TreeId};
use crate::view::{ItemView, SearchView, View};

/// A command that can be run now, or why there is none.
pub type Offer = Result<Command, Refusal>;

/// A region and the control in it.
#[derive(Debug, Clone, PartialEq)]
pub enum Focus {
    /// Something this client has no name for, or nothing.
    Elsewhere,
    /// In the header.
    Header(InHeader),
    /// In the side pane.
    Pane(InPane),
    /// In the main pane.
    View(InView),
    /// In the list of notices.
    Notices(InNotices),
    /// In the open dialog.
    Dialog(InDialog),
}

/// A control of the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InHeader {
    /// The button that shows the side pane.
    Contexts,
    /// The search field.
    Search,
    /// The button that shows the notices.
    Notices,
    /// The link to the signal flow.
    Signals,
    /// The button that shows the keys.
    Help,
}

/// A control of the side pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InPane {
    /// The button that starts a task on the selected context.
    Begin(Task),
    /// A row of the tree.
    Row(RowKey),
    /// The button that closes the drawer.
    Close,
}

/// A control of the main pane.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InView {
    /// The view's heading, where a view opens.
    Top,
    /// The link to the context's items.
    Context,
    /// The button that reads again what couldn't be read.
    Reload,
    /// An item in the list.
    Item(ItemId),
    /// The button to the page before.
    PreviousPage,
    /// The button to the page after.
    NextPage,
    /// How many items a page has.
    PageSize,
    /// The button that retries the item's ingest.
    Retry,
    /// The button that starts deleting the item.
    Delete,
    /// A link of the item's origin, by its place in [`ItemView::links`].
    Origin(usize),
    /// The button that opens the search's filters.
    Filters,
    /// A match, by its text and item.
    Match(Sha256, ItemId),
    /// The link home from where nothing lives.
    Home,
}

/// A control of the list of notices.
#[derive(Debug, Clone, PartialEq)]
pub enum InNotices {
    /// The link to what a notice is about.
    Follow(NoticeKey),
    /// The button that takes it away.
    Dismiss(NoticeKey),
}

/// A control of the open dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
/// whose offer is a [`Refusal`] is drawn disabled, with the reason as its description.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// Its name.
    pub label: String,
    /// What it is, and the command each way of using it sends.
    pub role: Role<Offer>,
}

impl State {
    /// The control `focus` names, or `None` when there is none now. Under an open dialog or drawer every
    /// command it has is [refused](Refusal::Covered).
    pub fn control(&self, focus: &Focus) -> Option<Control> {
        let control = self.uncovered(focus)?;
        if !self.covers(focus) {
            return Some(control);
        }
        Some(Control {
            role: control.role.map(|_| Err(Refusal::Covered)),
            ..control
        })
    }

    fn uncovered(&self, focus: &Focus) -> Option<Control> {
        match focus {
            Focus::Elsewhere => None,
            Focus::Header(control) => Some(self.header_control(*control)),
            Focus::Pane(control) if self.shows_contexts() => self.pane_control(*control),
            Focus::Pane(_) => None,
            Focus::View(control) => self.view_control(control),
            Focus::Notices(control) if self.shows_notices() => self.notice_control(control),
            Focus::Notices(_) => None,
            Focus::Dialog(control) => self.dialog_control(self.dialog()?, *control),
        }
    }

    /// Every control there is now, the ones under a dialog included, in reading order. Tab follows this order,
    /// with one stop for each tree.
    pub fn controls(&self) -> Vec<Focus> {
        self.in_order(|tree| self.row_focuses(tree))
    }

    /// Where Tab stops, in order: every control, but of each tree only the row a person was last on. It costs
    /// the same however many rows there are.
    pub fn stops(&self) -> Vec<Focus> {
        self.in_order(|tree| {
            let current = self.tree(tree).map(Tree::current);
            let current = current.map(|key| Focus::row(tree, key));
            current.into_iter().collect()
        })
    }

    fn in_order(&self, rows: impl Fn(TreeId) -> Vec<Focus>) -> Vec<Focus> {
        use InHeader::{Contexts, Help, Notices, Search, Signals};
        let header = [Contexts, Search, Notices, Signals, Help].map(Focus::Header);
        let tasks = [
            Task::CreateContext,
            Task::RenameContext,
            Task::MoveContext,
            Task::DeleteContext,
        ];
        let notices = self.notices().iter().flat_map(|(key, _)| {
            [
                InNotices::Follow(key.clone()),
                InNotices::Dismiss(key.clone()),
            ]
        });
        let pane = std::iter::once(InPane::Close).chain(tasks.map(InPane::Begin));
        header
            .into_iter()
            .chain(notices.map(Focus::Notices))
            .chain(pane.map(Focus::Pane))
            .chain(rows(TreeId::Side))
            .chain(self.view_controls().into_iter().map(Focus::View))
            .chain(self.dialog_controls(rows(TreeId::Target)))
            .filter(|focus| self.control(focus).is_some())
            .collect()
    }

    /// What keys and clicks do at `focus`: what its [`control`](Self::control) does, and what leaves it. Under
    /// an open dialog or drawer, Escape still closes that.
    pub fn place(&self, focus: &Focus) -> Place<Offer> {
        let has_modal = self.has_modal();
        let is_search = *focus == Focus::Header(InHeader::Search);
        Place {
            role: self
                .control(focus)
                .map_or(Role::Inert, |control| control.role),
            leave: if has_modal || self.shows_notices() {
                Some(Ok(Command::Close))
            } else {
                is_search.then_some(Ok(Command::LeaveSearch))
            },
            hears_shortcuts: !has_modal,
        }
    }

    /// The rows of a tree from `range`, each with its control, for a UI that draws those in sight alone.
    /// It costs the same however many there are. [`Tree::count`] says that.
    pub fn row_controls(&self, id: TreeId, range: Range<usize>) -> Vec<(Row<'_>, Control)> {
        let Some(tree) = self.tree(id) else {
            return Vec::new();
        };
        let is_covered = self.covers(&Focus::row(id, RowKey::Context(ContextId::ROOT)));
        let rows = range.map_while(|index| {
            let mut control = self.row_control(id, tree, index)?;
            if is_covered {
                control.role = control.role.map(|_| Err(Refusal::Covered));
            }
            Some((tree.row(index)?, control))
        });
        rows.collect()
    }

    /// The page's shortcuts, with what each does, which the help lists. The later slices add theirs.
    pub fn shortcuts(&self) -> Vec<Shortcut<Offer>> {
        let shortcuts = [
            ('t', Command::ToggleContexts),
            ('/', Command::EditSearch),
            ('n', Command::ToggleNotices),
            ('f', Command::Open(Location::Signals)),
            ('?', Command::ShowHelp),
        ];
        let shortcuts = shortcuts.into_iter().map(|(character, command)| Shortcut {
            character,
            command: self.offer(command),
        });
        shortcuts.collect()
    }

    /// What the empty search field says: the context it searches, once its path is read.
    pub fn search_prompt(&self) -> String {
        let names = self.path().shown().map(|path| {
            let names: Vec<&str> = path.names().map(|name| name.as_str()).collect();
            if names.is_empty() {
                "root".to_owned()
            } else {
                names.join("/")
            }
        });
        names.map_or("Search".to_owned(), |names| format!("Search {names}"))
    }

    fn offer(&self, command: Command) -> Offer {
        self.check(&command).map(|()| command)
    }

    fn button(&self, label: impl Into<String>, command: Command) -> Control {
        Control {
            label: label.into(),
            role: Role::Button(self.offer(command)),
        }
    }

    fn link(&self, label: impl Into<String>, location: Location) -> Control {
        Control {
            label: label.into(),
            role: Role::Link(self.offer(Command::Open(location))),
        }
    }

    fn header_control(&self, control: InHeader) -> Control {
        match control {
            InHeader::Contexts => self.button("Contexts", Command::ToggleContexts),
            InHeader::Search => Control {
                label: "Search".to_owned(),
                role: Role::Field {
                    submit: self.search(),
                },
            },
            InHeader::Notices => {
                let label = match self.notices().len() {
                    0 => "Notices".to_owned(),
                    count => format!("Notices, {count}"),
                };
                self.button(label, Command::ToggleNotices)
            }
            InHeader::Signals => self.link("Signals", Location::Signals),
            InHeader::Help => self.button("Help", Command::ShowHelp),
        }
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
        Some(match control {
            InPane::Close if self.has_drawer() => self.button("Close", Command::Close),
            InPane::Close => return None,
            InPane::Begin(task) => {
                let label = match task {
                    Task::CreateContext => "New context",
                    _ if self.selected() == ContextId::ROOT => return None,
                    Task::RenameContext => "Rename",
                    Task::MoveContext => "Move",
                    Task::DeleteContext => "Delete",
                    Task::DeleteItem | Task::FilterSearch => return None,
                };
                self.button(label, Command::Begin(task))
            }
            InPane::Row(key) => self.keyed_row(TreeId::Side, key)?,
        })
    }

    fn row_focuses(&self, tree: TreeId) -> Vec<Focus> {
        let rows = self.tree(tree).map(|tree| tree.rows());
        let rows = rows.into_iter().flatten();
        rows.map(|row| Focus::row(tree, row.key)).collect()
    }

    fn keyed_row(&self, id: TreeId, key: RowKey) -> Option<Control> {
        let tree = self.tree(id)?;
        self.row_control(id, tree, tree.index(key)?)
    }

    fn row_control(&self, id: TreeId, tree: &Tree, index: usize) -> Option<Control> {
        let row = tree.row(index)?;
        let go = |to: RowKey| self.offer(Command::GoToRow(id, to));
        let key_at = |index: usize| tree.row(index).map(|row| row.key);
        let moves = [
            (Key::Up, index.checked_sub(1)),
            (Key::Down, Some(index + 1)),
            (Key::Home, Some(0)),
            (Key::End, tree.count().checked_sub(1)),
        ];
        let moves = moves.into_iter();
        let moves = moves.filter_map(|(key, to)| Some((key, go(key_at(to?)?))));
        let mut moves: Vec<(Key, Offer)> = moves.collect();
        let mut acts = Vec::new();
        let is_open = match row.shows {
            Shows::Context { is_open, .. } => is_open,
            Shows::More(_) | Shows::Unreadable(_) => None,
        };
        match (is_open, row.key) {
            (Some(true), RowKey::Context(context)) => {
                let child = tree.row(index + 1).filter(|below| below.level > row.level);
                moves.extend(child.map(|child| (Key::Right, go(child.key))));
                let collapse = Command::Collapse(id, context);
                acts.push((Key::Left, self.offer(collapse)));
            }
            (Some(false), RowKey::Context(context)) => {
                acts.push((Key::Right, self.offer(Command::Expand(id, context))));
            }
            _ => {}
        }
        if is_open != Some(true) {
            moves.extend(tree.above_row(index).map(|above| (Key::Left, go(above))));
        }
        let activate = match row.key {
            RowKey::Context(context) => Some(self.offer(match id {
                TreeId::Side => Command::Open(Location::Context(context)),
                TreeId::Target => Command::ChooseParent(context),
            })),
            RowKey::More(context) => Some(self.offer(Command::ReadMore(id, context))),
            RowKey::Unreadable(..) => None,
        };
        let label = match &row.shows {
            Shows::Context { name, contents, .. } => {
                let kind = match contents {
                    Contents::Explicit => "explicit",
                    Contents::Query(_) => "query",
                    Contents::Unknown(word) => word.as_str(),
                };
                format!("{name}, {kind}")
            }
            Shows::More(Rest::Reading(_)) => "Reading more".to_owned(),
            Shows::More(Rest::Failed(_, error)) => format!("Try again: {error}"),
            Shows::More(_) => "More".to_owned(),
            Shows::Unreadable(unreadable) => unreadable.to_string(),
        };
        Some(Control {
            label,
            role: Role::Row {
                activate,
                moves,
                acts,
            },
        })
    }

    fn view_controls(&self) -> Vec<InView> {
        let mut controls = vec![InView::Top, InView::Context];
        match self.view() {
            View::Context(view) => {
                controls.push(InView::Reload);
                let covered = view.covered().shown();
                let entries = covered.into_iter().flat_map(|covered| &covered.page.items);
                controls.extend(entries.flatten().map(|item| InView::Item(item.id)));
                controls.extend([InView::PreviousPage, InView::NextPage, InView::PageSize]);
            }
            View::Item(view) => {
                controls.extend([InView::Delete, InView::Reload, InView::Retry]);
                controls.extend((0..view.links().len()).map(InView::Origin));
            }
            View::Search(view) => {
                controls.extend([InView::Filters, InView::Reload]);
                let found = view.asked().and_then(|asked| asked.found.shown());
                let found = found.into_iter().flat_map(|found| &found.matches.found);
                controls.extend(found.map(|it| InView::Match(it.text_sha256, it.item)));
            }
            View::Signals => {}
            View::Unknown(_) => controls.push(InView::Home),
        }
        controls
    }

    fn view_control(&self, control: &InView) -> Option<Control> {
        let top = |label: &str| Control {
            label: label.to_owned(),
            role: Role::Inert,
        };
        let reload =
            |has_failed: bool| has_failed.then(|| self.button("Try again", Command::Reload));
        match (self.view(), control) {
            (View::Context(_) | View::Item(_) | View::Search(_), InView::Context) => {
                Some(self.link("Context", Location::Context(self.selected())))
            }
            (View::Context(_), InView::Top) => Some(top("Items")),
            (View::Search(_), InView::Top) => Some(top("Search")),
            (View::Signals, InView::Top) => Some(top("Signals")),
            (View::Unknown(_), InView::Top) => Some(top("Nothing lives here")),
            (View::Item(view), InView::Top) => {
                let detail = view.detail().shown();
                Some(top(detail.map_or("Item", |detail| &detail.item.name)))
            }
            (View::Context(view), InView::Reload) => reload(view.covered().error().is_some()),
            (View::Item(view), InView::Reload) => reload(view.detail().error().is_some()),
            (View::Search(view), InView::Reload) => reload(
                view.asked()
                    .is_some_and(|asked| asked.found.error().is_some()),
            ),
            (View::Unknown(_), InView::Home) => Some(self.link("Go to the root", Location::HOME)),
            (View::Context(_), control) => self.list_control(control),
            (View::Item(view), control) => self.item_control(view, control),
            (View::Search(view), control) => self.search_control(view, control),
            _ => None,
        }
    }

    fn list_control(&self, control: &InView) -> Option<Control> {
        let View::Context(view) = self.view() else {
            return None;
        };
        let covered = view.covered().shown()?;
        let number = covered.number().get();
        let page = |label, number| {
            let command = NonZeroU64::new(number).map(Command::ShowPage);
            let offer = command.map_or(Err(Refusal::NotThere), |command| self.offer(command));
            Control {
                label: String::from(label),
                role: Role::Button(offer),
            }
        };
        Some(match control {
            InView::Item(id) => {
                let item = covered
                    .page
                    .items
                    .iter()
                    .flatten()
                    .find(|item| item.id == *id)?;
                let context = self.selected();
                self.link(&item.name, Location::Item { context, item: *id })
            }
            InView::PreviousPage => page("Previous page", number - 1),
            InView::NextPage => page("Next page", number.saturating_add(1)),
            InView::PageSize => {
                let mut sizes = vec![10, 20, 50, 100];
                let shown = u16::try_from(covered.page.size).ok();
                sizes.extend(shown);
                sizes.sort_unstable();
                sizes.dedup();
                let sizes: Vec<NonZeroU16> =
                    sizes.into_iter().filter_map(NonZeroU16::new).collect();
                let option = |size: &NonZeroU16| {
                    (size.to_string(), self.offer(Command::ShowPageSize(*size)))
                };
                Control {
                    label: "Items a page".to_owned(),
                    role: Role::Choice {
                        chosen: sizes.iter().position(|size| Some(size.get()) == shown),
                        options: sizes.iter().map(option).collect(),
                    },
                }
            }
            _ => return None,
        })
    }

    fn item_control(&self, view: &ItemView, control: &InView) -> Option<Control> {
        let detail = view.detail().shown()?;
        Some(match control {
            InView::Retry if detail.item.ingest.is_retryable() => {
                self.button("Retry", Command::Change(Change::RetryIngest(view.id())))
            }
            InView::Delete => self.button("Delete", Command::Begin(Task::DeleteItem)),
            InView::Origin(index) => {
                let link = view.links().into_iter().nth(*index)?;
                self.link(origin_label(view, &link), link)
            }
            _ => return None,
        })
    }

    fn search_control(&self, view: &SearchView, control: &InView) -> Option<Control> {
        Some(match control {
            InView::Filters => {
                let label = match view.conditions().as_slice().len() {
                    0 => "Filters".to_owned(),
                    count => format!("Filters, {count} applied"),
                };
                self.button(label, Command::Begin(Task::FilterSearch))
            }
            InView::Match(text, item) => {
                let found = view.asked()?.found.shown()?.matches.found.iter();
                let mut found = found.filter(|it| (it.text_sha256, it.item) == (*text, *item));
                let found = found.next()?;
                let name = found.name.clone().unwrap_or_else(|| item.to_string());
                let context = self.selected();
                self.link(
                    name,
                    Location::Item {
                        context,
                        item: *item,
                    },
                )
            }
            _ => return None,
        })
    }

    fn notice_control(&self, control: &InNotices) -> Option<Control> {
        let (InNotices::Follow(key) | InNotices::Dismiss(key)) = control;
        let notice = self.notices().get(key)?;
        Some(match control {
            InNotices::Follow(_) => self.link(&notice.text, notice.to.clone()),
            InNotices::Dismiss(_) => self.button("Dismiss", Command::Dismiss(key.clone())),
        })
    }

    fn dialog_controls(&self, rows: Vec<Focus>) -> Vec<Focus> {
        let Some(dialog) = self.dialog() else {
            return Vec::new();
        };
        let mut controls = vec![
            InDialog::Top,
            InDialog::Close,
            InDialog::Name,
            InDialog::Kind,
        ];
        let mut controls: Vec<Focus> = controls.drain(..).map(Focus::Dialog).collect();
        controls.extend(rows);
        let drafts = dialog.filter().map_or(&[][..], FilterDraft::drafts);
        let filter = drafts.iter().enumerate().flat_map(|(index, draft)| {
            let words = match draft.field().kind {
                FieldKind::Word(words) => words,
                _ => &[],
            };
            let words = words.iter().map(move |word| InFilter::Word(index, word));
            [
                InFilter::Field(index),
                InFilter::Op(index),
                InFilter::Value(index),
            ]
            .into_iter()
            .chain(words)
            .chain([InFilter::Remove(index)])
        });
        let filter = filter.chain([InFilter::Add]).map(InDialog::Filter);
        controls.extend(filter.chain([InDialog::Confirm]).map(Focus::Dialog));
        controls
    }

    fn dialog_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        Some(match control {
            InDialog::Top => Control {
                label: dialog.title().to_owned(),
                role: Role::Inert,
            },
            InDialog::Close => self.button("Close", Command::Close),
            InDialog::Name => {
                dialog.text(Field::Name)?;
                Control {
                    label: "Name".to_owned(),
                    role: Role::Field {
                        submit: self.confirm(dialog),
                    },
                }
            }
            InDialog::Kind => {
                let Dialog::CreateContext { kind, .. } = dialog else {
                    return None;
                };
                let options = [("Explicit", Kind::Explicit), ("Query", Kind::Query)];
                let option = |(label, kind): (&str, Kind)| {
                    (label.to_owned(), self.offer(Command::ChooseKind(kind)))
                };
                Control {
                    label: "Kind".to_owned(),
                    role: Role::Choice {
                        chosen: options.iter().position(|(_, option)| option == kind),
                        options: options.into_iter().map(option).collect(),
                    },
                }
            }
            InDialog::Row(key) => self.keyed_row(TreeId::Target, key)?,
            InDialog::Filter(control) => self.filter_control(dialog, control)?,
            InDialog::Confirm => Control {
                label: dialog.action()?,
                role: Role::Button(self.confirm(dialog)),
            },
        })
    }

    fn confirm(&self, dialog: &Dialog) -> Offer {
        self.offer(dialog.command(self.zone())?)
    }

    fn filter_control(&self, dialog: &Dialog, control: InFilter) -> Option<Control> {
        let filter = dialog.filter()?;
        let edit = |edit| self.offer(Command::EditFilter(edit));
        let choice = |label: String, options: Vec<(&str, FilterEdit)>, chosen: &str| Control {
            label,
            role: Role::Choice {
                chosen: options.iter().position(|(option, _)| *option == chosen),
                options: options
                    .into_iter()
                    .map(|(option, change)| (option.to_owned(), edit(change)))
                    .collect(),
            },
        };
        let draft = |index: usize| filter.drafts().get(index);
        let number = |index: usize| index + 1;
        Some(match control {
            InFilter::Field(index) => {
                let fields = filter
                    .purpose()
                    .fields()
                    .iter()
                    .map(|field| (field.name, FilterEdit::Field(index, field.name.to_owned())));
                let label = format!("Field, condition {}", number(index));
                choice(label, fields.collect(), draft(index)?.field().name)
            }
            InFilter::Op(index) => {
                let draft = draft(index)?;
                let ops = draft.field().ops.iter();
                let ops = ops.map(|op| (op.as_str(), FilterEdit::Op(index, *op)));
                let label = format!("Operator, condition {}", number(index));
                choice(label, ops.collect(), draft.op().as_str())
            }
            InFilter::Value(index) => {
                let draft = draft(index)?;
                let label = format!("Value, condition {}", number(index));
                match (draft.field().kind, draft.op().arity()) {
                    (_, Arity::None) | (FieldKind::Word(_), Arity::List) => return None,
                    (FieldKind::Word(words), Arity::One) => {
                        let words = words.iter();
                        let words =
                            words.map(|word| (*word, FilterEdit::Word(index, (*word).to_owned())));
                        choice(label, words.collect(), draft.text())
                    }
                    _ => Control {
                        label,
                        role: Role::Field {
                            submit: self.confirm(dialog),
                        },
                    },
                }
            }
            InFilter::Word(index, word) => {
                let draft = draft(index)?;
                let is_list = draft.op().arity() == Arity::List;
                match draft.field().kind {
                    FieldKind::Word(words) if is_list && words.contains(&word) => Control {
                        label: format!("{word}, condition {}", number(index)),
                        role: Role::Check {
                            checked: draft.has(word),
                            toggle: edit(FilterEdit::Toggle(index, word.to_owned())),
                        },
                    },
                    _ => return None,
                }
            }
            InFilter::Remove(index) => {
                draft(index)?;
                Control {
                    label: format!("Remove condition {}", number(index)),
                    role: Role::Button(edit(FilterEdit::Remove(index))),
                }
            }
            InFilter::Add => Control {
                label: "Add condition".to_owned(),
                role: Role::Button(edit(FilterEdit::Add)),
            },
        })
    }
}

fn origin_label(view: &ItemView, link: &Location) -> String {
    let names = view.names();
    match link {
        Location::Context(id) => {
            let path = names.and_then(|names| {
                let found = names.contexts.iter().find(|(context, _)| context == id);
                found.map(|(_, path)| path)
            });
            path.map_or(id.to_string(), |path| {
                let names: Vec<&str> = path.names().map(|name| name.as_str()).collect();
                if names.is_empty() {
                    "root".to_owned()
                } else {
                    names.join("/")
                }
            })
        }
        Location::Item { item, .. } => {
            let name = names.and_then(|names| names.items.iter().find(|(id, _)| id == item));
            name.map_or(item.to_string(), |(_, name)| name.clone())
        }
        other => other.to_string(),
    }
}
