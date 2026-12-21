//! Where the client is: its place, the way there and back, and the page of items that shows.

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use native_sdk::page::{At, PageRequest};

use super::fresh::Topic;
use super::{Live, State};
use crate::command::Refusal;
use crate::dialog::Dialog;
use crate::focus::{Focus, InView};
use crate::kit::load::Load;
use crate::location::Location;
use crate::request::Covered;
use crate::tree::RowKey;
use crate::view::{Asked, View};

impl State {
    pub(super) fn check_back(&self) -> Result<(), Refusal> {
        let has_back = self.history.has_back();
        has_back.then_some(()).ok_or(Refusal::NowhereToGo)
    }

    pub(super) fn check_forward(&self) -> Result<(), Refusal> {
        let has_forward = self.history.has_forward();
        has_forward.then_some(()).ok_or(Refusal::NowhereToGo)
    }

    pub(super) fn go_back(&mut self) {
        if let Some(to) = self.history.back(self.location()) {
            self.show(to);
        }
    }

    pub(super) fn go_forward(&mut self) {
        if let Some(to) = self.history.forward(self.location()) {
            self.show(to);
        }
    }

    /// Goes to `location` as a new step of the history. Opening where the client already is reads it again.
    pub(super) fn open(&mut self, location: Location) {
        let from = self.location();
        if from != location {
            self.history.leave(from);
        }
        self.show(location);
    }

    pub(super) fn show(&mut self, location: Location) {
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
                let query = asked.map(|Asked { query, .. }| query.as_str().to_owned());
                query.unwrap_or_default()
            }
            _ => String::new(),
        };
        self.open_chat();
        let was_covered = self.close_drawer() || self.overlay.is_some();
        self.drop_overlay();
        if was_covered || matches!(self.focus, Focus::View(_) | Focus::Dialog(_)) {
            self.ask_focus(Focus::View(InView::Top));
        }
    }

    pub(super) fn reload(&mut self) {
        self.path.again();
        self.tree.read_again();
        self.view.read_again();
        self.reload_item();
        if let View::Session(view) = self.view {
            self.read_chat_again(view.session);
        }
        if let Some(Dialog::Rules { read, .. }) = self.dialog_mut() {
            read.again();
        }
        if self.live == Live::Ended {
            self.live = Live::Waiting;
        }
        self.ask_anew();
    }

    pub(super) fn check_page(&self, number: NonZeroU64) -> Result<(), Refusal> {
        let View::Context(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let shown = view.covered.shown().ok_or(Refusal::NotThere)?;
        let is_known = number <= shown.number() || shown.page.more;
        let is_other = is_known && number != shown.number();
        is_other.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_page_size(&self) -> Result<(), Refusal> {
        let is_list = matches!(self.view, View::Context(_));
        is_list.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_page(&mut self, number: NonZeroU64) {
        if let View::Context(view) = &mut self.view {
            view.page.at = At::Number(number);
            view.covered.again();
        }
    }

    pub(super) fn show_page_size(&mut self, size: NonZeroU16) {
        if let View::Context(view) = &mut self.view {
            view.page = PageRequest {
                at: At::Number(NonZeroU64::MIN),
                size: Some(size),
            };
            view.covered.again();
        }
    }

    pub(super) fn take_path(&mut self, path: Result<Path, Error>) {
        // While the listening holds, nothing else would ask again, so a failure that may pass is tried again calmly.
        let is_passing = path.as_ref().is_err_and(Error::is_transient);
        self.path.settle(path);
        if is_passing && self.live == Live::Connected {
            self.touch(&[Topic::Path]);
        }
        if let Load::Ready(path) = &self.path {
            self.tree.reveal(path);
        }
    }

    pub(super) fn take_covered(&mut self, covered: Result<Covered, Error>) {
        if let View::Context(view) = &mut self.view {
            view.covered.settle(covered);
        }
    }
}
