//! What is open on top of the page, and what that covers.

use super::State;
use super::changes::Origin;
use crate::command::{Command, Field, NoticeKey, Pick, Refusal, RuleEdit, Task};
use crate::dialog::Dialog;
use crate::focus::{Focus, InDialog, InFilter, InHeader, InNotices, InPane, InView};
use crate::location::Location;
use crate::request::Trouble;
use crate::settings::{self, Setting};
use crate::tree::TreeId;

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
    /// The list of notices, and where the focus was when it opened.
    Notices(Focus),
    Dialog(Box<Dialog>, Option<Trouble>),
}

/// The layers of the page, from the lowest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Page,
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
        } else {
            Layer::Page
        }
    }

    /// Whether a dialog or the drawer is open, which is modal: nothing below it can be used.
    pub fn has_modal(&self) -> bool {
        self.top() != Layer::Page
    }

    /// Whether a dialog or the drawer is open over the control `focus` names.
    pub fn covers(&self, focus: &Focus) -> bool {
        let layer = match focus {
            Focus::Dialog(_) => Layer::Dialog,
            Focus::Pane(_) if self.has_drawer() => Layer::Drawer,
            _ => Layer::Page,
        };
        layer < self.top()
    }

    /// Whether what `command` acts on is in the highest layer.
    pub(super) fn reaches(&self, command: &Command) -> bool {
        // The system's own dialog was open over everything here, and what it answers with says all of it. What the
        // UI and the catalog tell is no person's doing, and nothing covers it.
        if matches!(
            command,
            Command::Upload(..)
                | Command::Save(..)
                | Command::SetWide(_)
                | Command::FocusIs(_)
                | Command::FocusTaken
                | Command::Settings(settings::Command::Offer(_) | settings::Command::TellOfLook(_))
        ) {
            return true;
        }
        match self.top() {
            Layer::Page => true,
            Layer::Drawer => matches!(
                command,
                Command::Close
                    | Command::ToggleContexts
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
                | Command::Write(Field::Name | Field::Condition(_), _)
                | Command::ChooseKind(_)
                | Command::ChooseParent(_)
                | Command::ChooseTarget(_)
                | Command::EditFilter(_)
                | Command::EditRule(_)
                | Command::Expand(TreeId::Target, _)
                | Command::Collapse(TreeId::Target, _)
                | Command::ReadMore(TreeId::Target, _)
                | Command::GoToRow(TreeId::Target, _) => true,
                Command::Reload => matches!(self.dialog(), Some(Dialog::Rules { .. })),
                Command::Settings(settings::Command::Set(_)) => {
                    matches!(self.dialog(), Some(Dialog::Settings))
                }
                Command::Pause(_) | Command::GoOn(_) | Command::Cancel(_) | Command::Clear(_) => {
                    matches!(self.dialog(), Some(Dialog::Upload { .. }))
                }
                Command::Begin(Task::SaveAnswer(_)) => {
                    matches!(self.dialog(), Some(Dialog::Answers))
                }
                Command::Open(_) | Command::Change(_) | Command::Pick(Pick::Files(_)) => {
                    self.is_dialogs(command)
                }
                _ => false,
            },
        }
    }

    /// Whether `command` is the one the open dialog goes ahead with, or removes what it lists.
    pub(super) fn is_dialogs(&self, command: &Command) -> bool {
        if let (Some(dialog), Command::Change(change)) = (self.dialog(), command)
            && dialog.removes(change)
        {
            return true;
        }
        if let Command::Open(location) = command
            && self.dialog_links().contains(location)
        {
            return true;
        }
        let own = self.dialog().map(|dialog| dialog.command(&self.zone));
        matches!(own, Some(Ok(own)) if own == *command)
    }
}

/// The side pane, the notices, and the open dialog.
impl State {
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
            Some(Overlay::Dialog(dialog, _)) => Some(dialog),
            _ => None,
        }
    }

    /// Why what the open dialog last sent wasn't done, to show in it.
    pub fn trouble(&self) -> Option<String> {
        match &self.overlay {
            Some(Overlay::Dialog(_, trouble)) => trouble.as_ref().map(ToString::to_string),
            _ => None,
        }
    }

    /// Whether the list of notices is open.
    pub fn shows_notices(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Notices(_)))
    }

    /// Says whether the window has room for the side pane beside the view.
    pub(super) fn fit_width(&mut self, is_wide: bool) {
        match (is_wide, self.pane) {
            (true, Pane::Drawer { .. }) => self.pane = Pane::Docked,
            (false, Pane::Docked) => self.pane = Pane::Drawer { is_open: false },
            _ => {}
        }
        self.keep_focus();
    }

    pub(super) fn toggle_contexts(&mut self) {
        match self.pane {
            Pane::Docked => {
                let shows = !self.settings().shows_contexts;
                self.apply_settings(settings::Command::Set(Setting::Contexts(shows)));
            }
            Pane::Drawer { is_open: true } => self.close(),
            Pane::Drawer { is_open: false } => {
                self.overlay = None;
                self.pane = Pane::Drawer { is_open: true };
                self.ask_focus(Focus::Pane(InPane::Row(self.tree.current())));
            }
        }
    }

    pub(super) fn toggle_notices(&mut self) {
        if self.shows_notices() {
            let bell = Focus::Header(InHeader::Notices);
            let is_on_bell = self.focus == bell;
            self.close();
            // Closed by its own button, the focus stays there; Escape goes back to where it was.
            if is_on_bell {
                self.ask_focus(bell);
            }
        } else {
            self.overlay = Some(Overlay::Notices(self.focus.clone()));
            // As a popover opened from its button: the focus goes to the first notice, and closing gives it back.
            let first = self.notices.iter().next().map(|(key, _)| key.clone());
            if let Some(key) = first {
                self.ask_focus(Focus::Notices(InNotices::Follow(key)));
            }
        }
    }

    /// Takes a notice away. Focus on it goes to the next notice, else the one before, else the bell, as in a
    /// list whose item is deleted; the list stays open.
    pub(super) fn dismiss(&mut self, key: &NoticeKey) {
        let at = self.notices.iter().position(|(held, _)| held == key);
        let is_on_it = matches!(&self.focus,
            Focus::Notices(InNotices::Follow(on) | InNotices::Dismiss(on)) if on == key);
        self.notices.clear(key);
        if !is_on_it || !self.shows_notices() {
            return;
        }
        let near = at.and_then(|at| {
            let next = self.notices.iter().nth(at);
            next.or_else(|| self.notices.iter().nth(at.checked_sub(1)?))
        });
        let focus = match near {
            Some((near, _)) => Focus::Notices(InNotices::Follow(near.clone())),
            None => Focus::Header(InHeader::Notices),
        };
        self.ask_focus(focus);
    }

    pub(super) fn check_dismiss(&self, key: &NoticeKey) -> Result<(), Refusal> {
        let notice = self.notices.get(key);
        notice.map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_close(&self) -> Result<(), Refusal> {
        let is_open = self.overlay.is_some() || self.pane == (Pane::Drawer { is_open: true });
        is_open.then_some(()).ok_or(Refusal::NotThere)
    }

    /// An edit of the open dialog, which holds still while it sends what is in it.
    pub(super) fn check_edit(&self, command: &Command) -> Result<(), Refusal> {
        let dialog = self.dialog().ok_or(Refusal::NotThere)?;
        let has = match command {
            Command::Write(field, _) => dialog.text(*field).is_some(),
            Command::ChooseKind(_) => matches!(dialog, Dialog::CreateContext { .. }),
            Command::ChooseParent(parent) => {
                let tree = dialog
                    .tree()
                    .filter(|_| matches!(dialog, Dialog::MoveContext { .. }));
                tree.is_some_and(|tree| tree.contents(*parent).is_some())
            }
            Command::ChooseTarget(target) => match dialog {
                Dialog::Upload { tree, .. } => tree.contents(*target).is_some(),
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
                let tree = dialog.tree().filter(|_| dialog.tool().is_some());
                tree.is_some_and(|tree| tree.contents(*target).is_some())
            }
            Command::EditFilter(edit) => {
                let filter = dialog.filter();
                filter.is_some_and(|filter| filter.check(edit).is_ok())
            }
            _ => false,
        };
        if !has {
            return Err(Refusal::NotThere);
        }
        let is_sending = self.sends_for() == Some(Origin::Dialog);
        (!is_sending).then_some(()).ok_or(Refusal::Busy)
    }

    /// Opens `dialog` with the focus on its first control that edits or chooses, or else on its heading.
    pub(super) fn ask(&mut self, dialog: Dialog) {
        let focus = match &dialog {
            Dialog::CreateContext { .. }
            | Dialog::RenameContext { .. }
            | Dialog::SaveAnswer { .. } => InDialog::Name,
            Dialog::MoveContext { tree, .. } | Dialog::Upload { tree, .. } => {
                InDialog::Row(tree.current())
            }
            Dialog::Settings => InDialog::Palette,
            Dialog::FilterSearch { filter, .. } if filter.drafts().is_empty() => {
                InDialog::Filter(InFilter::Add)
            }
            Dialog::FilterSearch { .. } => InDialog::Filter(InFilter::Field(0)),
            // The tools aren't read yet, so there is nothing to choose.
            Dialog::Help
            | Dialog::DeleteContext { .. }
            | Dialog::DeleteItem { .. }
            | Dialog::Citations { .. }
            | Dialog::Answers
            | Dialog::Rules { .. } => InDialog::Top,
        };
        self.overlay = Some(Overlay::Dialog(Box::new(dialog), None));
        self.ask_focus(Focus::Dialog(focus));
    }

    /// Closes what is on top: a dialog, then the notices, then the drawer. The focus goes back to the control
    /// that opens it, but from the notices, which cover nothing: it stays where it is beside them, and from one of
    /// them it goes back to where it was before they opened.
    pub(super) fn close(&mut self) {
        let focus = match &self.overlay {
            Some(Overlay::Dialog(dialog, _)) => match **dialog {
                Dialog::Help => Focus::Header(InHeader::Help),
                Dialog::Settings => Focus::Header(InHeader::Settings),
                Dialog::Upload { .. } => Focus::Header(InHeader::Upload),
                Dialog::Citations { .. } => Focus::View(InView::Citations),
                Dialog::Answers => Focus::View(InView::Answers),
                Dialog::CreateContext { .. } => Focus::Pane(InPane::Begin(Task::CreateContext)),
                Dialog::RenameContext { .. } => Focus::Pane(InPane::Begin(Task::RenameContext)),
                Dialog::MoveContext { .. } => Focus::Pane(InPane::Begin(Task::MoveContext)),
                Dialog::DeleteContext { .. } => Focus::Pane(InPane::Begin(Task::DeleteContext)),
                Dialog::DeleteItem { .. } => Focus::View(InView::Delete),
                Dialog::Rules { .. } => Focus::Pane(InPane::Begin(Task::EditRules)),
                Dialog::SaveAnswer { seq, .. } => Focus::View(InView::SaveAnswer(seq)),
                Dialog::FilterSearch { .. } => Focus::View(InView::Filters),
            },
            Some(Overlay::Notices(before)) => match (&self.focus, before) {
                (Focus::Notices(_), Focus::Elsewhere) => Focus::Header(InHeader::Notices),
                // The bell, where the last notice's dismissal left it, is the list's too.
                (Focus::Notices(_) | Focus::Header(InHeader::Notices), before) => before.clone(),
                (here, _) => here.clone(),
            },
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

    pub(super) fn drop_overlay(&mut self) {
        self.overlay = None;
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
            Some(Overlay::Dialog(dialog, _)) => Some(dialog),
            _ => None,
        }
    }
}
