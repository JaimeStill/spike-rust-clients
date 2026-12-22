//! Where the client is: its place, the way there and back, and the page of items that shows.

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};
use native_core::page::{At, PageRequest};

use super::{Live, State};
use crate::command::Refusal;
use crate::dialog::Dialog;
use crate::focus::{Focus, InView};
use crate::kit::load::Load;
use crate::location::Location;
use crate::request::Covered;
use crate::settings::{self, Setting};
use crate::tree::RowKey;
use crate::view::{Asked, View};

/// How many steps away, each way, a place is kept whole for coming back to: with the sessions it shows, and with what the
/// UI keeps of it. What is further gives only its view back, whose rest is read anew.
const NEAR: usize = 5;

/// A step of the history, as a browser's history entry: a place as it was left, by a number that no other step has had.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Step {
    pub(super) number: u64,
    /// The context that was selected.
    context: ContextId,
    pub(super) view: View,
}

impl State {
    /// The step of the history that shows, by its number. The UI keeps what is its own of each: where it is scrolled to,
    /// and what has the focus.
    pub fn step(&self) -> u64 {
        self.step
    }

    /// The steps whose places are kept whole for coming back to, and the one that shows: what the UI keeps of any other
    /// it can let go of.
    pub fn steps(&self) -> impl Iterator<Item = u64> {
        let near = self.history.near(NEAR).map(|step| step.number);
        near.chain([self.step])
    }

    /// Whether a place that is kept whole shows `session`.
    pub(super) fn may_come_back_to(&self, session: SessionId) -> bool {
        let mut near = self.history.near(NEAR);
        near.any(|step| matches!(&step.view, View::Session(view) if view.session == session))
    }

    /// Where the client is, to come back to.
    fn leave(&self) -> Step {
        let mut view = self.view.clone();
        view.put_away();
        Step {
            number: self.step,
            context: self.selected,
            view,
        }
    }

    pub(super) fn check_back(&self) -> Result<(), Refusal> {
        let has_back = self.history.has_back();
        has_back.then_some(()).ok_or(Refusal::NowhereToGo)
    }

    pub(super) fn check_forward(&self) -> Result<(), Refusal> {
        let has_forward = self.history.has_forward();
        has_forward.then_some(()).ok_or(Refusal::NowhereToGo)
    }

    pub(super) fn go_back(&mut self) {
        if let Some(to) = self.history.back(self.leave()) {
            self.come_back(to);
        }
    }

    pub(super) fn go_forward(&mut self) {
        if let Some(to) = self.history.forward(self.leave()) {
            self.come_back(to);
        }
    }

    /// Shows a place as it was left, at once, and reads it again.
    fn come_back(
        &mut self,
        Step {
            number,
            context,
            view,
        }: Step,
    ) {
        let is_in_one = view.location(context).context().is_some();
        self.go(is_in_one.then_some(context), view);
        self.step = number;
        self.view.come_back();
    }

    /// Goes to `location` as a new step of the history. Opening where the client already is reads it again.
    pub(super) fn open(&mut self, location: Location) {
        if self.location() != location {
            self.history.leave(self.leave());
        }
        self.show(location);
    }

    /// Shows `location` anew, in the place of what shows.
    pub(super) fn show(&mut self, location: Location) {
        self.go(location.context(), View::at(location));
        self.step = self.visits;
    }

    /// Shows a view, in a context where it is in one.
    fn go(&mut self, context: Option<ContextId>, view: View) {
        self.leave_doubt();
        if let Some(context) = context
            && context != self.selected
        {
            self.selected = context;
            self.path = Load::Reading(None);
            self.tree.go_to(RowKey::Context(context));
        }
        self.view = view;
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
        // The view's controls are new ones: the focus on one is gone, and the UI takes it to the new heading. What
        // was over the view goes too, and the focus with it, which goes to the heading as well.
        self.visits += 1;
        if was_covered {
            self.request_focus(Focus::View(InView::Top));
        }
        self.keep_place();
    }

    /// Has the settings keep where the client is, for the next time it opens.
    fn keep_place(&mut self) {
        let place = self.location().to_string();
        if Location::read(&self.settings().place).to_string() != place {
            self.apply_settings(settings::Command::Set(Setting::Place(place)));
        }
    }

    /// Shows that nothing lives where the client is, once the service says that what the place names is gone and none of
    /// it has shown: as when it opens where it was left, and somebody has deleted that since. It closes nothing that is
    /// open over it. A session that is gone isn't one: words that a person wrote there, or that may not have arrived,
    /// stay with it, and it says why it can't be read, under the way to its context.
    pub(super) fn find_nowhere(&mut self, is_context: bool) {
        self.view = View::Unknown(self.location().lost());
        self.query.clear();
        if is_context {
            // What acts on the selected context has one that is there.
            self.selected = ContextId::ROOT;
            self.path = Load::Reading(None);
            self.tree.go_to(RowKey::Context(ContextId::ROOT));
        }
        self.visits += 1;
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
        let is_known = number <= shown.pages().unwrap_or_else(|| shown.number());
        let is_next = shown.page.more && shown.number().checked_add(1) == Some(number);
        let is_known = is_known || is_next;
        let is_other = is_known && number != shown.number();
        is_other.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_page_size(&self) -> Result<(), Refusal> {
        let is_list = matches!(self.view, View::Context(_));
        is_list.then_some(()).ok_or(Refusal::NotThere)
    }

    /// The number of a page can be typed where there is more than one, or where that isn't known.
    pub(super) fn check_typed_page(&self) -> Result<(), Refusal> {
        let View::Context(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let shown = view.covered.shown().ok_or(Refusal::NotThere)?;
        let is_only = shown.pages() == Some(NonZeroU64::MIN);
        (!is_only).then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn write_page(&mut self, text: String) {
        if let View::Context(view) = &mut self.view {
            view.typed = Some(text);
        }
    }

    pub(super) fn show_typed_page(&mut self) {
        let View::Context(view) = &mut self.view else {
            return;
        };
        let Some((typed, shown)) = view.typed.take().zip(view.covered.shown()) else {
            return;
        };
        let last = shown.pages().unwrap_or(NonZeroU64::MAX);
        let number = match typed.trim().parse::<u64>() {
            Ok(number) => NonZeroU64::new(number).unwrap_or(NonZeroU64::MIN).min(last),
            Err(_) => return,
        };
        if number != shown.number() {
            self.show_page(number);
        }
    }

    pub(super) fn show_page(&mut self, number: NonZeroU64) {
        if let View::Context(view) = &mut self.view {
            view.typed = None;
            view.page.at = At::Number(number);
            view.covered.again();
        }
    }

    pub(super) fn show_page_size(&mut self, size: NonZeroU16) {
        if let View::Context(view) = &mut self.view {
            view.typed = None;
            view.page = PageRequest {
                at: At::Number(NonZeroU64::MIN),
                size: Some(size),
            };
            view.covered.again();
        }
    }

    pub(super) fn take_path(&mut self, path: Result<Path, Error>) {
        let is_gone = path.as_ref().is_err_and(Error::is_gone) && self.path.shown().is_none();
        self.path.settle(path);
        // One that spans every context is there without the one that was selected, and the root is where the way out
        // leads.
        let is_in_one = self
            .location()
            .context()
            .is_some_and(|it| it != ContextId::ROOT);
        if is_gone && is_in_one && !matches!(self.view, View::Session(_)) {
            self.find_nowhere(true);
            return;
        }
        if let Load::Ready(path) = &self.path {
            self.tree.reveal(path);
        }
    }

    pub(super) fn take_covered(&mut self, covered: Result<Covered, Error>) {
        let edition = self.next_turn();
        if let View::Context(view) = &mut self.view {
            view.edition = edition;
            view.covered.settle(covered);
        }
    }
}
