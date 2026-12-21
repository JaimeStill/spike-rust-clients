//! Where the focus is, which the UI reports and the state moves.

use super::{Ask, State};
use crate::focus::{Focus, InDialog, InPane, InView};
use crate::tree::TreeId;

impl State {
    /// Where the focus is: where the UI last said, or where the state has just asked for it.
    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    /// Says where the focus is. It counts for nothing while the state has asked for it elsewhere and the UI
    /// hasn't acknowledged that with `Command::FocusTaken` yet. From something that is gone or covered, the state asks for it back.
    pub(super) fn see_focus(&mut self, focus: Focus) {
        if self.asks_focus == Ask::None {
            match focus {
                Focus::Pane(InPane::Row(key)) => self.tree.go_to(key),
                Focus::Dialog(InDialog::Row(key)) => {
                    self.with_tree(TreeId::Target, |tree| tree.go_to(key));
                }
                _ => {}
            }
            self.focus = focus;
            self.keep_focus();
        }
    }

    /// The UI has moved the focus where the outbox asked. An ask raised since, not yet handed out, still holds.
    pub(super) fn focus_taken(&mut self) {
        if self.asks_focus == Ask::Handed {
            self.asks_focus = Ask::None;
        }
    }

    /// Moves the focus from what is gone or covered to what is nearest, so that it is always on something that
    /// can be used.
    pub(super) fn keep_focus(&mut self) {
        let is_usable = |focus: &Focus| self.control(focus).is_some() && !self.covers(focus);
        if self.focus == Focus::Elsewhere || is_usable(&self.focus) {
            return;
        }
        let row = |id: TreeId| Some(Focus::row(id, self.tree(id)?.current()));
        let nearest = match self.focus {
            Focus::Pane(InPane::Row(_)) => row(TreeId::Side),
            Focus::Dialog(InDialog::Row(_)) => row(TreeId::Target),
            // What acts on an answer or a decision goes with it, and writing is what comes next.
            Focus::View(
                InView::Interrupt
                | InView::Stop
                | InView::Verdict(_)
                | InView::Always(_)
                | InView::Note(_)
                | InView::Decide,
            ) => Some(Focus::View(InView::Message)),
            _ => None,
        };
        let top = if self.dialog().is_some() {
            Focus::Dialog(InDialog::Top)
        } else if self.has_modal() {
            Focus::row(TreeId::Side, self.tree.current())
        } else {
            Focus::View(InView::Top)
        };
        let nearest = nearest.filter(is_usable).unwrap_or(top);
        self.ask_focus(nearest);
    }

    pub(super) fn ask_focus(&mut self, focus: Focus) {
        self.focus = focus;
        self.asks_focus = Ask::Raised;
    }
}
