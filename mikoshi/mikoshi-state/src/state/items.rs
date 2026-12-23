//! One item: reading it, deleting it, and retrying its ingest.

use mikoshi_domain::error::Error;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{IngestState, ItemDetail};

use super::State;
use crate::command::Refusal;
use crate::dialog::Dialog;
use crate::kit::load::Load;
use crate::location::Location;
use crate::request::Names;
use crate::view::View;

impl State {
    pub(super) fn take_item(&mut self, detail: Result<ItemDetail, Error>) {
        if let View::Item(view) = &mut self.view {
            // Also one that showed before: a person who comes back finds the same whether it was kept until then or not.
            if detail.as_ref().is_err_and(Error::is_gone) {
                self.find_nowhere(false);
                return;
            }
            view.names = None;
            view.detail.settle(detail);
        }
        self.show_content();
    }

    pub(super) fn take_names(&mut self, names: Names) {
        if let View::Item(view) = &mut self.view {
            view.names = Some(names);
        }
    }

    pub(super) fn check_begin_delete_item(&self) -> Result<(), Refusal> {
        match &self.view {
            View::Item(view) if view.detail.shown().is_some() => Ok(()),
            _ => Err(Refusal::NotThere),
        }
    }

    pub(super) fn begin_delete_item(&mut self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let detail = view.detail.shown().ok_or(Refusal::NotThere)?;
        self.ask(Dialog::DeleteItem {
            item: view.id,
            name: detail.item.name.clone(),
            placements: detail.item.placements.len(),
        });
        Ok(())
    }

    pub(super) fn check_retry(&self, item: ItemId) -> Result<(), Refusal> {
        let ingest = match &self.view {
            View::Item(view) if view.id == item => view.ingest(),
            _ => None,
        };
        match ingest {
            Some(ingest) if !ingest.is_retryable() => Err(Refusal::NotRetryable),
            _ => Ok(()),
        }
    }

    /// Shows the context in the place of the item that is gone.
    pub(super) fn item_deleted(&mut self, item: ItemId) {
        match &self.view {
            View::Item(view) if view.id == item => self.show(Location::Context(self.selected)),
            _ => self.view.read_again(),
        }
    }

    pub(super) fn ingest_retried(&mut self, item: ItemId, state: &IngestState) {
        if let View::Item(view) = &mut self.view
            && view.id == item
            && let Load::Ready(detail) | Load::Reading(Some(detail)) = &mut view.detail
        {
            detail.item.ingest = state.clone();
        }
    }
}
