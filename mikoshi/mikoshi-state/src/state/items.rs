//! One item: reading it, deleting it, and retrying its ingest.

use mikoshi_domain::error::Error;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{IngestState, ItemDetail};

use super::State;
use crate::command::Refusal;
use crate::kit::load::Load;
use crate::location::Location;
use crate::removal::Target;
use crate::request::{Names, Request};
use crate::view::View;

impl State {
    pub(super) fn take_item(&mut self, detail: Result<ItemDetail, Error>) {
        let shown = match &self.view {
            View::Item(view) => Some(Target::Item(view.id)),
            _ => None,
        };
        // Also one that showed before: a person who comes back finds the same whether it was kept until then or not.
        if let Some(gone) = shown.filter(|_| detail.as_ref().is_err_and(Error::is_gone)) {
            if !self.is_gone_now(gone) {
                self.find_nowhere(false);
            }
            return;
        }
        if let View::Item(view) = &mut self.view {
            view.names.again();
            if let (Ok(_), Some(stages)) = (&detail, &mut view.stages) {
                stages.runs = false;
            }
            view.detail.settle(detail);
            let item = view.detail.shown().map(|detail| &detail.item);
            if let Some((id, places)) = item.map(|item| (item.id, item.placements.clone())) {
                self.follow_places(id, &places);
            }
        }
        self.show_content();
    }

    pub(super) fn take_names(&mut self, request: &Request, names: Names) {
        let is_own = self.view.waits_for(self.selected).as_ref() == Some(request);
        if let View::Item(view) = &mut self.view
            && is_own
        {
            view.names.settle(Ok(names));
        }
    }

    pub(super) fn check_begin_delete_item(&self) -> Result<(), Refusal> {
        match &self.view {
            View::Item(view) if view.detail.shown().is_some() => Ok(()),
            _ => Err(Refusal::NotThere),
        }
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
        self.forget_saved_answer(item);
        match &self.view {
            View::Item(view) if view.id == item => {
                self.show(Location::Context(self.selected));
            }
            _ => self.view.read_again(),
        }
    }

    pub(super) fn ingest_retried(&mut self, item: ItemId, state: &IngestState) {
        if let View::Item(view) = &mut self.view
            && view.id == item
            && let Load::Ready(detail) | Load::Reading(Some(detail)) = &mut view.detail
        {
            detail.item.ingest = state.clone();
            if let Some(stages) = &mut view.stages {
                stages.stages.start_over();
            }
            // What they closed was the run before.
            view.opens_stages.take_if(|opens| !*opens);
        }
    }
}
