//! Search: what it found, and the conditions that narrow it or fill a query context.

use mikoshi_domain::error::Error;

use super::State;
use crate::command::{FilterEdit, Refusal};
use crate::dialog::Dialog;
use crate::filter::FilterDraft;
use crate::focus::{Focus, InDialog, InFilter};
use crate::request::Found;
use crate::view::View;

impl State {
    pub(super) fn take_found(&mut self, found: Result<Found, Error>) {
        let edition = self.next_turn();
        if let View::Search(view) = self.listing_mut()
            && let Some(asked) = &mut view.asked
        {
            if found.as_ref().ok() != asked.found.shown() {
                view.edition = edition;
            }
            asked.found.settle(found);
        }
    }

    pub(super) fn check_begin_filters(&self) -> Result<(), Refusal> {
        let is_search = matches!(self.listing(), View::Search(_));
        is_search.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn begin_filters(&mut self) -> Result<(), Refusal> {
        let View::Search(view) = self.listing() else {
            return Err(Refusal::NotThere);
        };
        self.ask(Dialog::FilterSearch {
            context: self.selected,
            query: view.terms().query,
            filter: FilterDraft::of(&view.conditions, view.refused(), &self.zone),
        });
        Ok(())
    }

    pub(super) fn write_condition(&mut self, index: usize, text: String) {
        if let Some(filter) = self.dialog_mut().and_then(Dialog::filter_mut) {
            filter.write(index, text);
        }
    }

    pub(super) fn edit_filter(&mut self, edit: FilterEdit) {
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
            self.request_focus(Focus::Dialog(InDialog::Filter(focus)));
        }
    }
}
