//! What is open on top of the page, and what that covers.

use mikoshi_domain::contexts::Name;
use mikoshi_domain::error::{Error, sentence};

use super::State;
use super::changes::Origin;
use crate::area::Area;
use crate::command::{Command, Field, NoticeKey, Pick, Refusal, RuleEdit, Task};
use crate::details::{Fit, Tab};
use crate::dialog::Dialog;
use crate::focus::{Focus, InDetails, InDialog, InFilter, InNotices};
use crate::location::Location;
use crate::removal::Removal;
use crate::request::{Trouble, is_gone, saving_answer};
use crate::settings::{self, Setting};
use crate::tree::TreeId;
use crate::view::View;

/// Why a dialog's last attempt failed, as it says it. The dialog counts conditions from 1, and the service, which names
/// them in its own words, from 0.
fn told_in_dialog(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Failed(Error::Conditions { refused, detail }) => {
            let refused = refused.iter();
            let refused = refused.map(|at| format!("condition {} (filter[{at}])", at + 1));
            let refused: Vec<String> = refused.collect();
            let detail = sentence(detail);
            format!("The server refused {}. {detail}", refused.join(", "))
        }
        trouble => trouble.to_string(),
    }
}

/// How the side pane stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pane {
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
pub(super) enum Overlay {
    /// The list of notices.
    Notices,
    Dialog(Box<Open>),
}

/// The open dialog. What it says went wrong is set and ended here alone, by [`State::set_trouble`] and
/// [`State::end_trouble_if`].
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Open {
    dialog: Dialog,
    trouble: Option<Trouble>,
}

impl Open {
    pub(super) fn dialog_mut(&mut self) -> &mut Dialog {
        &mut self.dialog
    }
}

/// The layers of the page, from the lowest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Page,
    Details,
    Drawer,
    Dialog,
}

/// What covers what.
impl State {
    /// The highest layer there is. What is below it can't be used.
    fn top(&self) -> Layer {
        if self.dialog().is_some() {
            Layer::Dialog
        } else if self.has_drawer() && self.shows_contexts() {
            Layer::Drawer
        } else if self.has_details_over() {
            Layer::Details
        } else {
            Layer::Page
        }
    }

    /// Whether a dialog, the drawer or the details over an item is open, which is modal: nothing below it can be used.
    pub fn has_modal(&self) -> bool {
        self.top() != Layer::Page
    }

    /// Whether one of these is open over the control `focus` names.
    pub fn covers(&self, focus: &Focus) -> bool {
        let layer = match focus {
            Focus::Dialog(_) => Layer::Dialog,
            Focus::Pane(_) if self.has_drawer() => Layer::Drawer,
            Focus::Details(_) if self.has_details_over() => Layer::Details,
            _ => Layer::Page,
        };
        layer < self.top()
    }

    /// Whether what `command` acts on is in the highest layer.
    pub(crate) fn reaches(&self, command: &Command) -> bool {
        // The system's own dialog was open over everything here, and what it answers with says all of it. What the
        // UI and the catalog tell is no person's doing, and nothing covers it.
        if matches!(
            command,
            Command::Save(..)
                | Command::SetWide(_)
                | Command::FitDetails(_)
                | Command::SetAreas(..)
                | Command::SeePages(..)
                | Command::Settings(settings::Command::Offer(_) | settings::Command::TellOfLook(_))
        ) {
            return true;
        }
        match self.top() {
            Layer::Page => true,
            Layer::Details => matches!(
                command,
                Command::Close
                    | Command::ToggleDetails
                    | Command::ShowTab(_)
                    | Command::Back
                    | Command::Forward
            ),
            Layer::Drawer => matches!(
                command,
                Command::Close
                    | Command::ToggleContexts
                    // The browser's own go back from under the web client's drawer, which closes as it does.
                    | Command::Back
                    | Command::Forward
                    | Command::Open(Location::Context(_))
                    | Command::Expand(TreeId::Side, _)
                    | Command::Collapse(TreeId::Side, _)
                    | Command::ReadMore(TreeId::Side, _)
                    | Command::GoToRow(TreeId::Side, _)
                    | Command::Begin(
                        Task::CreateContext
                            | Task::RenameContext
                            | Task::MoveContext
                            | Task::DeleteContext
                            | Task::EditRules
                    )
            ),
            Layer::Dialog => match command {
                Command::Close
                | Command::Write(Field::Name | Field::AnswerName(_) | Field::Condition(_), _)
                | Command::Leave(_)
                | Command::ChooseKind(_)
                | Command::ChooseParent(_)
                | Command::ChooseTarget(_)
                | Command::EditFilter(_)
                | Command::EditRule(_)
                | Command::Expand(TreeId::Target, _)
                | Command::Collapse(TreeId::Target, _)
                | Command::ReadMore(TreeId::Target, _)
                | Command::GoToRow(TreeId::Target, _) => true,
                Command::Reload | Command::GoToMissing => {
                    matches!(self.dialog(), Some(Dialog::Rules { .. }))
                }
                Command::GoToSetting(_) | Command::Settings(settings::Command::Set(_)) => {
                    matches!(self.dialog(), Some(Dialog::Settings))
                }
                Command::Pause(_)
                | Command::GoOn(_)
                | Command::Cancel(_)
                | Command::Clear(_)
                | Command::Take(_)
                | Command::LeaveOut(_)
                | Command::LeaveAllOut
                | Command::ClearRefused
                | Command::ShowMoreFiles
                | Command::ShowMoreUploads => {
                    matches!(self.dialog(), Some(Dialog::Upload { .. }))
                }
                Command::LookWithin(_) => matches!(self.dialog(), Some(Dialog::LookWithin { .. })),
                Command::Open(_)
                | Command::Change(_)
                | Command::Pick(Pick::Files(_))
                | Command::Upload(..) => self.is_dialogs(command),
                _ => false,
            },
        }
    }

    /// Whether `command` is the one the open dialog goes ahead with, or removes what it lists.
    pub(super) fn is_dialogs(&self, command: &Command) -> bool {
        if self.dialog_is_over() {
            return false;
        }
        if let (Some(dialog), Command::Change(change)) = (self.dialog(), command)
            && (dialog.lists(change) || self.is_of_answers(change))
        {
            return true;
        }
        if let Command::Open(location) = command
            && self.dialog_links().contains(location)
        {
            return true;
        }
        let own = self.dialog().map(|dialog| match command {
            Command::Pick(_) => dialog.pick(),
            _ => dialog.command(&self.zone),
        });
        matches!(own, Some(Ok(own)) if own == *command)
    }
}

/// The side pane, the details of an item, the notices, and the open dialog.
impl State {
    /// Whether the details of the item that shows are open, beside its content or over it.
    pub fn shows_details(&self) -> bool {
        matches!(self.view(), View::Item(_)) && self.details.is_open()
    }

    /// Whether they lie over it, and are modal.
    pub fn has_details_over(&self) -> bool {
        self.shows_details() && self.details_fit() != Fit::Beside
    }

    /// How much room there is for them.
    pub fn details_fit(&self) -> Fit {
        self.details.fit()
    }

    /// The tab of them that shows, or would.
    pub fn details_tab(&self) -> Tab {
        self.details.tab
    }

    pub(crate) fn check_details(&self) -> Result<(), Refusal> {
        let is_item = matches!(self.view(), View::Item(_));
        is_item.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn toggle_details(&mut self) {
        if self.has_details_over() {
            self.close();
        } else {
            self.put_over(None);
            self.details.toggle();
        }
    }

    /// Shows this tab of the details, and leads there: whoever asked from elsewhere means to read it.
    pub(super) fn show_tab(&mut self, tab: Tab) {
        if !self.shows_details() {
            self.toggle_details();
        }
        self.details.tab = tab;
        self.request_focus(Focus::Details(InDetails::Tabs));
    }

    /// Whether the side pane shows, beside the view or as the open drawer.
    pub fn shows_contexts(&self) -> bool {
        match self.pane {
            Pane::Docked => self.settings().shows_contexts,
            Pane::Drawer { is_open } => is_open,
        }
    }

    /// Whether the side pane is a drawer over the view, which is modal while it shows.
    pub fn has_drawer(&self) -> bool {
        matches!(self.pane, Pane::Drawer { .. })
    }

    /// The open dialog.
    pub fn dialog(&self) -> Option<&Dialog> {
        match &self.overlay {
            Some(Overlay::Dialog(open)) => Some(&open.dialog),
            _ => None,
        }
    }

    /// Why what the open dialog last sent wasn't done, and what has changed since of what it asks, to show in it.
    pub fn trouble(&self) -> Option<String> {
        let Some(Overlay::Dialog(open)) = &self.overlay else {
            return None;
        };
        let Open { dialog, trouble } = &**open;
        if *trouble == Some(Trouble::Gone) {
            let name = match dialog {
                Dialog::Delete(removal) => Some(removal.name()),
                Dialog::RenameChat { called, .. } => Some(called.clone()),
                dialog => dialog.subject().map(ToString::to_string),
            };
            let name = name.unwrap_or_else(|| "It".to_owned());
            return Some(is_gone(&name));
        }
        let news = self.removal().and_then(Removal::news).map(str::to_owned);
        let said: Vec<String> = trouble.iter().map(told_in_dialog).chain(news).collect();
        let said = (!said.is_empty()).then(|| said.join(" "))?;
        Some(match dialog {
            Dialog::Answers { tried: Some(seq) } => saving_answer(*seq, said),
            _ => said,
        })
    }

    /// What is wrong with a field of the open dialog, once the person has been at it. Before that they are still to fill it
    /// in, and are told of nothing.
    pub fn problem(&self, field: Field) -> Option<String> {
        let dialog = self.dialog().filter(|_| !self.dialog_is_over())?;
        match field {
            Field::Name if self.name_was_left => {
                let error = Name::new(dialog.text(field)?).err()?;
                Some(error.to_string())
            }
            Field::Condition(index) => dialog.filter()?.problem(index, &self.zone),
            _ => None,
        }
    }

    /// Notes that the person has been at a field of the open dialog.
    pub(super) fn leave_field(&mut self, field: Field) {
        match field {
            Field::Name => self.name_was_left = true,
            Field::Condition(index) => {
                if let Some(filter) = self.dialog_mut().and_then(Dialog::filter_mut) {
                    filter.leave(index);
                }
            }
            _ => {}
        }
    }

    /// Whether what the open dialog says went wrong is like this.
    pub(super) fn has_trouble(&self, is_it: impl FnOnce(&Trouble) -> bool) -> bool {
        matches!(&self.overlay, Some(Overlay::Dialog(open)) if open.trouble.as_ref().is_some_and(is_it))
    }

    /// Has the open dialog say that this went wrong, or that nothing did.
    pub(super) fn set_trouble(&mut self, trouble: Option<Trouble>) {
        if let Some(Overlay::Dialog(open)) = &mut self.overlay {
            open.trouble = trouble;
        }
    }

    /// Has the open dialog say no more what went wrong, where that is like this.
    pub(super) fn end_trouble_if(&mut self, is_it: impl FnOnce(&Trouble) -> bool) {
        if self.has_trouble(is_it) {
            self.set_trouble(None);
        }
    }

    /// Whether what the open dialog is about is gone, so that all there is to do is to close it.
    pub fn dialog_is_over(&self) -> bool {
        self.has_trouble(|it| *it == Trouble::Gone)
    }

    /// Whether the open dialog is over and stays as it was filled in, since it holds what a person wrote there: it can go
    /// nowhere from here, and they can copy it.
    pub fn dialog_is_kept(&self) -> bool {
        self.dialog_is_over() && self.dialog().is_some_and(Dialog::holds_words)
    }

    /// Whether the list of notices is open.
    pub fn shows_notices(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Notices))
    }

    /// Says whether the window has room for the side pane beside the view.
    pub(super) fn fit_width(&mut self, is_wide: bool) {
        match (is_wide, self.pane) {
            (true, Pane::Drawer { .. }) => self.pane = Pane::Docked,
            (false, Pane::Docked) => self.pane = Pane::Drawer { is_open: false },
            _ => {}
        }
    }

    /// Whether the side pane stands beside the view, which it does where the window has room.
    pub fn is_wide(&self) -> bool {
        self.pane == Pane::Docked
    }

    pub(super) fn toggle_contexts(&mut self) {
        if self.pane_has_chats() {
            // The pane that would go is the chats', and what is asked for are the contexts.
            self.apply_settings(settings::Command::Set(Setting::Contexts(true)));
            self.open(self.way_to(Area::Files));
            return;
        }
        match self.pane {
            Pane::Docked => {
                let shows = !self.settings().shows_contexts;
                self.apply_settings(settings::Command::Set(Setting::Contexts(shows)));
            }
            Pane::Drawer { is_open: true } => self.close(),
            Pane::Drawer { is_open: false } => {
                self.put_over(None);
                self.pane = Pane::Drawer { is_open: true };
            }
        }
    }

    pub(super) fn toggle_notices(&mut self) {
        if self.shows_notices() {
            self.close();
        } else {
            self.put_over(Some(Overlay::Notices));
        }
    }

    pub(super) fn check_dismiss(&self, key: &NoticeKey) -> Result<(), Refusal> {
        let notice = self.notices().get(key);
        notice.map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_close(&self) -> Result<(), Refusal> {
        let has_drawer = self.pane == (Pane::Drawer { is_open: true });
        let is_open = self.overlay.is_some() || has_drawer || self.has_details_over();
        is_open.then_some(()).ok_or(Refusal::NotThere)
    }

    /// An edit of the open dialog, which holds still while it sends what is in it.
    pub(super) fn check_edit(&self, command: &Command) -> Result<(), Refusal> {
        if self.dialog_is_kept() {
            return Err(Refusal::CutOff);
        }
        let dialog = self.dialog().filter(|_| !self.dialog_is_over());
        let dialog = dialog.ok_or(Refusal::NotThere)?;
        let has = match command {
            Command::Write(Field::AnswerName(seq), _) | Command::Leave(Field::AnswerName(seq)) => {
                self.names_answer(*seq)
            }
            Command::Write(field, _) | Command::Leave(field) => dialog.text(*field).is_some(),
            Command::ChooseKind(_) => matches!(dialog, Dialog::CreateContext { .. }),
            Command::ChooseParent(parent) => match dialog {
                Dialog::MoveContext { to, .. } => to.has(*parent),
                _ => false,
            },
            Command::ChooseTarget(target) => match dialog {
                Dialog::Upload { to, .. } => to.has(*target),
                _ => false,
            },
            Command::EditRule(RuleEdit::Tool(tool)) => match dialog {
                Dialog::Rules { read, .. } => {
                    let tools = read.shown().map(|ruled| &ruled.tools);
                    let mut tools = tools.into_iter().flatten().flatten();
                    tools.any(|known| known.name == *tool)
                }
                _ => false,
            },
            Command::EditRule(RuleEdit::Effect(_)) => matches!(dialog, Dialog::Rules { .. }),
            Command::EditRule(RuleEdit::Target(target)) => {
                let picker = dialog.picker().filter(|_| dialog.tool().is_some());
                picker.is_some_and(|picker| picker.has(*target))
            }
            Command::EditFilter(edit) => {
                let filter = dialog.filter().ok_or(Refusal::NotThere)?;
                // The filter says why.
                filter.check(edit)?;
                true
            }
            _ => false,
        };
        if !has {
            return Err(Refusal::NotThere);
        }
        let is_sending = self.sends_for() == Some(Origin::Dialog);
        (!is_sending).then_some(()).ok_or(Refusal::Busy)
    }

    /// Opens `dialog`.
    pub(super) fn ask(&mut self, dialog: Dialog) {
        self.dialogs += 1;
        self.name_was_left = false;
        self.put_over(Some(Overlay::Dialog(Box::new(Open {
            dialog,
            trouble: None,
        }))));
    }

    /// Puts this on top, or nothing, in place of what is there. With the upload dialog goes its ask for files, and what it said of
    /// uploads that failed becomes a notice.
    pub(super) fn put_over(&mut self, overlay: Option<Overlay>) {
        if self.files_listed().is_some() {
            self.outbox.push(super::Event::PickOver);
            self.note_all_stopped();
        }
        self.overlay = overlay;
    }

    /// What is on top, which takes the focus as it opens, and the control that it takes it to: as a modal
    /// dialog's `autofocus`, its first control that edits or chooses, or else its heading; the drawer's tree's
    /// current row; the notices' first; the tab of an item's details that shows.
    pub fn first_control(&self) -> Option<Focus> {
        let dialog = match &self.overlay {
            Some(Overlay::Dialog(open)) => &open.dialog,
            Some(Overlay::Notices) => {
                let first = self.notices().iter().next().map(|(key, _)| key.clone());
                return first.map(|key| Focus::Notices(InNotices::Follow(key)));
            }
            None if self.pane == (Pane::Drawer { is_open: true }) => {
                return Some(Focus::row(TreeId::Side, self.tree.current()));
            }
            None if self.has_details_over() => return Some(Focus::Details(InDetails::Tabs)),
            None => return None,
        };
        Some(Focus::Dialog(match dialog {
            Dialog::CreateContext { .. }
            | Dialog::RenameContext { .. }
            | Dialog::RenameChat { .. } => InDialog::Name,
            Dialog::Answers { .. } => self
                .first_unsaved()
                .map_or(InDialog::Top, InDialog::AnswerName),
            Dialog::MoveContext { to, .. }
            | Dialog::Upload { to, .. }
            | Dialog::LookWithin { to } => InDialog::Row(to.tree().current()),
            Dialog::Settings => InDialog::Palette,
            Dialog::FilterSearch { filter, .. } if filter.drafts().is_empty() => {
                InDialog::Filter(InFilter::Add)
            }
            Dialog::FilterSearch { .. } => InDialog::Filter(InFilter::Field(0)),
            // The tools aren't read yet, so there is nothing to choose.
            Dialog::Help
            | Dialog::Delete(_)
            | Dialog::Citations { .. }
            | Dialog::Events
            | Dialog::Rules { .. } => InDialog::Top,
        }))
    }

    /// Closes what is on top: a dialog, then the notices, then the drawer or the details over an item. The UI gives the focus back to what had
    /// it as that opened, as a modal dialog does.
    pub(super) fn close(&mut self) {
        if self.overlay.is_none() && !self.close_drawer() {
            self.details.close_over();
        }
        self.drop_overlay();
    }

    pub(super) fn drop_overlay(&mut self) {
        self.put_over(None);
        self.dialog_closed();
    }

    pub(super) fn close_drawer(&mut self) -> bool {
        let was_open = self.pane == (Pane::Drawer { is_open: true });
        if was_open {
            self.pane = Pane::Drawer { is_open: false };
        }
        was_open
    }

    pub(super) fn dialog_mut(&mut self) -> Option<&mut Dialog> {
        match &mut self.overlay {
            Some(Overlay::Dialog(open)) => Some(&mut open.dialog),
            _ => None,
        }
    }
}
