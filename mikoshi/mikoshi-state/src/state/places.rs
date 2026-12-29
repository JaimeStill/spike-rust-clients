//! Where the client is: its place, the way there and back, and the page of items that shows.

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_domain::content::MEMORY_LIMIT;
use mikoshi_domain::contexts::Path;
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};
use mikoshi_domain::search::{Match, Query};
use native_core::page::{At, PageRequest};

use super::beside::Beside;
use super::fresh::Topic;
use super::list_beside::ListBeside;
use super::{Live, State};
use crate::area::{Area, Talk};
use crate::command::Refusal;
use crate::dialog::Dialog;
use crate::doubt::Keep;
use crate::focus::all_try;
use crate::kit::load::Load;
use crate::location::Location;
use crate::request::{Covered, Pace, Request, Wait};
use crate::tree::RowKey;
use crate::view::{SearchView, View};

/// How many steps away, each way, a place is kept whole for coming back to: with what was read of it, the session it shows,
/// and what the UI keeps of it, unless it was further once. What is or was further is kept as the person had set it, and is read anew.
const NEAR: usize = 5;

/// A step of the history, as a browser's history entry: a place as it was left, by a number that no other step has had.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Step {
    pub(super) number: u64,
    /// The context that was selected.
    context: ContextId,
    pub(super) view: View,
    /// Whether what it held was let go of for the memory it took, with what the UI keeps of it.
    is_let_go: bool,
    /// What was typed in the search and not asked.
    unasked: Option<String>,
    /// What its context was called.
    was_called: Option<Called>,
    /// What showed of the chats beside it.
    beside: Option<Beside>,
    /// The list that it was opened from, where that stood beside it.
    pub(super) list: Option<ListBeside>,
}

impl Step {
    /// What showed of the chats, beside the view or as the view.
    fn talk(&self) -> Option<Talk> {
        let beside = self.beside.map(|it| it.talk);
        beside.or_else(|| Talk::read(&self.place()))
    }

    /// Where its view was.
    pub(super) fn place(&self) -> Location {
        self.view.location(self.context)
    }

    /// Whether a view showed that isn't a chat's: of a chat that showed alone, that is all there was.
    fn has_view(&self) -> bool {
        Talk::read(&self.place()).is_none()
    }
}

/// What a context was called when its path was read. The two are one value, since a step may be in no context while another
/// one is selected, and a name says nothing without whose it is.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Called {
    context: ContextId,
    name: String,
}

/// Where the client was left, as the disk has it, for the next time this service is used.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Kept {
    /// What was written last, or refused.
    at: Location,
    /// What is being written, by the write's number.
    writing: Option<(u64, Location)>,
}

impl Kept {
    /// What the client before this one left.
    pub(super) fn new(at: Location) -> Self {
        Self { at, writing: None }
    }

    pub(super) fn is_keeping(&self) -> bool {
        self.writing.is_some()
    }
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
        let near = self.history.near(NEAR).filter(|step| !step.is_let_go);
        let lists = |step: &Step| step.list.as_ref().map(|it| it.step);
        let near = near.flat_map(move |step| [Some(step.number), lists(step)]);
        near.chain([Some(self.step), self.list_step()]).flatten()
    }

    /// Whether a place that is kept whole shows `session`.
    pub(super) fn may_come_back_to(&self, session: SessionId) -> bool {
        let mut near = self.history.near(NEAR);
        let shown = |step: &Step| step.talk().and_then(Talk::session);
        near.any(|step| shown(step).is_some_and(|it| it.session == session))
    }

    /// Where the client is, to come back to.
    pub(super) fn leave(&self) -> Step {
        let view = match &self.view {
            // All that it holds goes, and that can be tens of megabytes to copy first.
            View::Signals(_) => View::at(Location::Signals),
            view => put_away(view),
        };
        let list = self.list.as_ref().map(|list| ListBeside {
            step: list.step,
            view: put_away(&list.view),
        });
        Step {
            number: self.step,
            context: self.selected,
            view,
            is_let_go: false,
            unasked: self.unasked.clone(),
            was_called: self.was_called.clone(),
            beside: self.beside,
            list,
        }
    }

    /// The step that a list was, by itself. What is typed in the search and wasn't asked stays with what shows.
    pub(super) fn step_of(&self, list: ListBeside, context: ContextId) -> Step {
        Step {
            number: list.step,
            context,
            view: put_away(&list.view),
            is_let_go: false,
            unasked: None,
            was_called: self.was_called.clone(),
            beside: None,
            list: None,
        }
    }

    /// Has the list of each chat in the history be a step of its own before that. Where the chats stand beside the view, coming
    /// back passes a chat that shows there already, and its list would be passed with it.
    pub(super) fn unfold_chats(&mut self) {
        let mut history = std::mem::take(&mut self.history);
        history.unfold(|step| {
            step.talk()?;
            // The one that shows is behind what was opened from it already.
            let list = step.list.take_if(|list| list.step != self.step)?;
            Some(self.step_of(list, step.context))
        });
        self.history = history;
    }

    /// A view that was at `place`, as it was left last of those that are kept whole for coming back to, with its number.
    pub(super) fn kept_at(&self, place: &Location) -> Option<(u64, View)> {
        let near = self.history.near(NEAR);
        let each = near.flat_map(|step| {
            let list = step.list.as_ref().map(|it| (it.step, &it.view));
            let own = (!step.is_let_go).then_some((step.number, &step.view));
            own.into_iter()
                .chain(list)
                .map(|(number, view)| (number, view, step.context))
        });
        let own = each.filter(|(_, view, context)| view.location(*context) == *place);
        let (number, view, _) = own.max_by_key(|(number, ..)| *number)?;
        Some((number, view.clone()))
    }

    /// What the selected context was called when its path was last read, if it was.
    pub(crate) fn was_called(&self) -> Option<&str> {
        let own = self.was_called.as_ref();
        let own = own.filter(|it| it.context == self.selected);
        own.map(|it| it.name.as_str())
    }

    /// What the search's field holds: what is typed there and wasn't asked, or else the search that shows.
    pub fn query(&self) -> &str {
        self.unasked.as_deref().unwrap_or(asked_in(self.listing()))
    }

    /// Takes what a person has typed there.
    pub(super) fn write_query(&mut self, text: String) {
        self.unasked = (text != asked_in(self.listing())).then_some(text);
    }

    pub(super) fn check_back(&self) -> Result<(), Refusal> {
        let has_back = self.history.has_back(|step| self.shows_else(step));
        let has_back = has_back || self.has_details_over();
        has_back.then_some(()).ok_or(Refusal::NowhereToGo)
    }

    pub(super) fn check_forward(&self) -> Result<(), Refusal> {
        let has_forward = self.history.has_forward(|step| self.shows_else(step));
        has_forward.then_some(()).ok_or(Refusal::NowhereToGo)
    }

    /// Goes back to the place before, or from the details that lie over an item to that, as from a page of their own: at a phone's
    /// width they look like one.
    pub(super) fn go_back(&mut self) {
        if self.has_details_over() {
            self.details.close_over();
            return;
        }
        let mut history = std::mem::take(&mut self.history);
        let to = history.back(self.leave(), |step| self.shows_else(step));
        self.history = history;
        self.come_to(to);
    }

    pub(super) fn go_forward(&mut self) {
        let mut history = std::mem::take(&mut self.history);
        let to = history.forward(self.leave(), |step| self.shows_else(step));
        self.history = history;
        self.come_to(to);
    }

    fn come_to(&mut self, step: Option<Step>) {
        self.let_go_of_far();
        if let Some(step) = step {
            self.come_back(step);
        }
    }

    /// The match that a person came to the item by which shows, and what they had searched for: of the search just behind, as
    /// it was left. `None` where they came another way, or what was found was let go of or is another since.
    pub fn found_by(&self) -> Option<(&Query, &Match)> {
        let View::Item(view) = &self.view else {
            return None;
        };
        let text = view.found_in?;
        let list = match self.list() {
            Some(list) => list,
            None => &self.history.last()?.view,
        };
        let View::Search(search) = list else {
            return None;
        };
        let found = search.found()?;
        let mut matches = found.matches.found.iter();
        let own = matches.find(|it| (it.text_sha256, it.item) == (text, view.id))?;
        Some((&found.query, own))
    }

    /// Goes to the item of a match, which the place knows from then on, whatever has the focus in the search later.
    pub(super) fn open_match(&mut self, text: Sha256, item: ItemId) {
        let context = self.selected;
        self.open(Location::Item { context, item });
        if let View::Item(view) = &mut self.view {
            view.found_in = Some(text);
        }
    }

    fn let_go_of_far(&mut self) {
        for step in self.history.beyond(NEAR) {
            step.view.let_go();
            if let Some(list) = &mut step.list {
                list.view.let_go();
            }
        }
    }

    /// Has the texts that are kept, with the one that shows, take no more memory than one may: those furthest away are let
    /// go of.
    pub(super) fn hold_less(&mut self) {
        let mut held = self.view.weight();
        for step in self.history.nearest(NEAR) {
            let weight = step.view.weight();
            if weight == 0 {
                continue;
            }
            held += weight;
            if held > MEMORY_LIMIT {
                held -= weight;
                if let View::Item(view) = &mut step.view {
                    view.let_go_of_content();
                }
                step.is_let_go = true;
            }
        }
    }

    /// Whether anything else shows at a step than what shows. It may not since the room for both areas came or went: a step says
    /// of the two what its own window had room for.
    fn shows_else(&self, step: &Step) -> bool {
        let is_other_view = step.number != self.step;
        let is_other_talk = step.talk().is_some_and(|it| self.talk() != Some(it));
        if self.beside.is_some() {
            step.has_view() && is_other_view || is_other_talk
        } else if step.beside.is_some_and(|it| it.is_last) {
            is_other_talk
        } else {
            is_other_view
        }
    }

    /// Shows what showed at a step, as far as there is room for it.
    fn come_back(&mut self, step: Step) {
        let (talk, has_view) = (step.talk(), step.has_view());
        let was_last = step.beside.map_or(!has_view, |it| it.is_last);
        if self.beside.is_some() {
            if has_view && step.number != self.step {
                self.come_back_to_view(step);
            }
            if let Some(talk) = talk.filter(|it| self.talk() != Some(*it)) {
                self.turn_beside(talk);
                self.uncover();
            }
            if let Some(beside) = &mut self.beside {
                beside.is_last = was_last;
            }
            return;
        }
        match talk.filter(|_| was_last && has_view) {
            Some(talk) => self.show(talk.location()),
            None => self.come_back_to_view(step),
        }
    }

    /// Shows a view as it was left, at once, and reads it again, but for what a search found.
    fn come_back_to_view(
        &mut self,
        Step {
            number,
            context,
            view,
            is_let_go: _,
            unasked,
            was_called,
            beside: _,
            list,
        }: Step,
    ) {
        let is_in_one = view.location(context).context().is_some();
        self.go(is_in_one.then_some(context), view, list);
        self.step = number;
        self.fit_list();
        self.begin_stages();
        self.ask_shown_again();
        self.unasked = unasked;
        // What is known of it here was read later.
        if self.was_called().is_none() {
            self.was_called = was_called;
        }
    }

    /// Goes to `location` as a new step of the history, since a person asked to. Opening where the client already is reads
    /// it again, and what is typed in the search and wasn't asked stays there. Otherwise that is left behind with the place
    /// it was typed at, unless the same search is asked with other filters.
    pub(super) fn open(&mut self, location: Location) {
        if let Some(talk) = Talk::read(&location).filter(|_| self.beside.is_some()) {
            return self.open_beside(talk);
        }
        // It opens beside the list, and that is where they are still.
        let is_same = self.opens_from_list(&location);
        let is_same = is_same
            || match (&location, self.listing()) {
                (Location::Search { context, terms }, View::Search(view)) => {
                    *context == self.selected && terms.query == view.terms().query
                }
                _ => location == self.view_place(),
            };
        // What is asked now is unasked no more, at the place that is left either.
        if let Location::Search { terms, .. } = &location {
            let asked = terms.query.as_ref().map(Query::as_str);
            self.unasked.take_if(|typed| {
                let typed = Query::new(typed.as_str()).ok();
                typed.as_ref().map(Query::as_str) == asked
            });
        }
        if is_same && location == Location::Chats {
            self.conversations.ask_anew();
        }
        self.lead(location);
        if let Some(beside) = &mut self.beside {
            beside.is_last = false;
        }
        if !is_same {
            self.unasked = None;
        }
    }

    /// Goes to `location` as a new step of the history, as an answer leads there and not a person: what they have typed in
    /// the search meanwhile stays.
    pub(super) fn lead(&mut self, location: Location) {
        let is_beside = self.beside.is_some() && Talk::read(&location).is_some();
        let shown = self.beside().filter(|_| is_beside);
        let is_other = shown.unwrap_or_else(|| self.view_place()) != location;
        if is_other && !self.opens_from_list(&location) {
            let left = self.leave();
            self.history.leave(left);
            self.let_go_of_far();
        }
        let is_there = location.context() == Some(self.selected);
        let before = match (&location, self.listing()) {
            (Location::Search { .. }, View::Search(view)) if is_there => Some(view.clone()),
            _ => None,
        };
        self.show(location);
        if let (View::Search(view), Some(before)) = (&mut self.view, before) {
            view.follow(&before);
        }
    }

    /// Shows `location` anew, in the place of what shows, as when that is gone.
    pub(super) fn show(&mut self, location: Location) {
        if let Some(talk) = Talk::read(&location).filter(|_| self.beside.is_some()) {
            return self.turn_beside(talk);
        }
        let is_its_list = |list: &&ListBeside| list.view.location(self.selected) == location;
        if let Some(list) = self.list.as_ref().filter(is_its_list).cloned() {
            return self.show_list(list);
        }
        let context = location.context();
        let list = self.list_for(&location);
        let view = match (location, &mut self.view) {
            // It is up to date by itself, and what it read can't be read again.
            (Location::Signals, View::Signals(view)) => View::Signals(std::mem::take(view)),
            (location, _) => View::at(location),
        };
        self.go(context, view, list);
        self.step = self.visits;
    }

    /// Shows a view, in a context where it is in one. What a person has typed in the search and not asked stays, whatever
    /// brings the view: only where they went themselves does [`open`](Self::open) drop it, and a step they come back to
    /// have its own. The chats beside it stay as they are, with all that is written there. From now on `list` stands beside it.
    pub(super) fn go(&mut self, context: Option<ContextId>, view: View, list: Option<ListBeside>) {
        if self.beside.is_none() {
            self.leave_talk();
        }
        let from = self.view_place();
        if Area::of(&view.location(self.selected)) != Area::of(&from) {
            self.left.note(from.clone());
        }
        let left = self.address_here();
        // A person who opens something from a list that stays goes nowhere else.
        let at = self.listing().location(self.selected);
        self.turn_to(context, view, list);
        if self.listing().location(self.selected) != at {
            self.undo = None;
        }
        if self.address_here() != left {
            self.drafts.forget_discarded();
        }
        if self.beside.is_some() {
            self.drop_chats();
        } else {
            self.open_chat();
        }
        let was_covered = self.uncover();
        // The view's controls are new ones: the focus on one is gone, and the UI takes it to the new heading. What
        // was over the view goes too, and the focus with it, which goes to the heading as well.
        self.visits += 1;
        if was_covered {
            self.request_focus(self.heading());
        }
    }

    /// Has this be the view, in a context where it is in one, and `list` stand beside it. What lay over the one before goes with it. What
    /// else follows, whoever turns to it says.
    pub(super) fn turn_to(
        &mut self,
        context: Option<ContextId>,
        view: View,
        list: Option<ListBeside>,
    ) {
        let is_chat = Talk::read(&view.location(context.unwrap_or(self.selected))).is_some();
        debug_assert!(
            self.beside.is_none() || !is_chat,
            "a chat stands in both places"
        );
        if let Some(context) = context
            && context != self.selected
        {
            self.selected = context;
            self.path = Load::Reading(None);
            self.tree.go_to(RowKey::Context(context));
        }
        let was_covered = self.has_details_over() && self.details.close_over();
        (self.view, self.list) = (view, list);
        if was_covered {
            self.request_focus(self.heading());
        }
        self.begin_signals();
    }

    /// Closes what lies over the page, and says whether anything did.
    pub(super) fn uncover(&mut self) -> bool {
        self.note_listed();
        let was_covered = self.close_drawer() || self.overlay.is_some();
        self.drop_overlay();
        was_covered
    }

    /// Reads what the page shows again since a person asks for it.
    fn ask_shown_again(&mut self) {
        self.view.ask_again();
        if let Some(list) = &mut self.list {
            list.view.ask_again();
        }
    }

    /// Has the disk follow where the client is, one write at a time.
    pub(super) fn keep_place(&mut self) {
        let at = self.location().to_keep();
        if self.kept.writing.is_none() && self.kept.at != at {
            let turn = self.next_turn();
            self.kept.writing = Some((turn, at));
        }
    }

    pub(super) fn place_write(&self) -> Option<Wait> {
        let (turn, at) = self.kept.writing.clone()?;
        Some(Wait {
            turn,
            request: Request::Place(at),
            pace: Pace::Now,
        })
    }

    /// A place that couldn't be written isn't tried again until the client is elsewhere, and nobody is told: nobody
    /// chose it, and all it costs is a step or two the next time.
    pub(super) fn place_written(&mut self) {
        if let Some((_, at)) = self.kept.writing.take() {
            self.kept.at = at;
        }
    }

    /// Shows that nothing lives where the client is, once the service says that what the place names is gone: as
    /// when it opens where it was left, or a person goes back, and somebody has deleted that since, or deletes it while it
    /// shows. It closes nothing that is open over it, and what is typed in the search stays there. A view that
    /// [holds a person's words](Self::holds_words) stays with them instead, and says that they can't be sent from there.
    pub(super) fn find_nowhere(&mut self, is_context: bool) {
        self.undo = None;
        // The list of every context's chats is of none.
        let stays = |list: &ListBeside| !is_context || list.view == View::Chats;
        let list = self.list.take().filter(stays);
        // What acts on the selected context has one that is there.
        let context = is_context.then_some(ContextId::ROOT);
        self.turn_to(context, View::Unknown(self.view_place().lost()), list);
        self.visits += 1;
        if self.list.is_some() {
            // It may have what is gone still.
            self.touch(&[Topic::List]);
        }
    }

    /// Reads all that shows again. Where all that failed is tried again already, what is under way is let go on: whoever runs
    /// the state ends the rest that a read may be in, and one that is out is neither cancelled nor sent twice.
    pub(super) fn reload(&mut self) {
        let tries = match self.dialog() {
            Some(Dialog::Rules { read, .. }) => read.tries_again(),
            _ => all_try([self.view_tries_again(), self.chat_beside_tries_again()]),
        };
        self.reload_item();
        self.reload_signals();
        if self.live == Live::Ended {
            self.live = Live::Waiting;
        }
        // The way down is no matter of a session's button, nor of the rules', but failed alone it is read again all the same.
        if tries == Some(true) && self.path.tries_again() != Some(false) {
            return;
        }
        self.path.again();
        self.tree.read_again();
        self.ask_shown_again();
        if let Some((_, view)) = self.session_shown() {
            self.read_chat_again(view.session);
        }
        self.conversations.ask_anew();
        if let Some(Dialog::Rules { read, .. }) = self.dialog_mut() {
            read.again();
        }
        let kept: Vec<Keep> = self.doubts.kept().collect();
        for keep in kept {
            self.doubts.look_at_kept(keep);
        }
        self.ask_anew();
    }

    pub(super) fn check_page(&self, number: NonZeroU64) -> Result<(), Refusal> {
        let View::Context(view) = self.listing() else {
            return Err(Refusal::NotThere);
        };
        let shown = view.paging().ok_or(Refusal::NotThere)?;
        let is_known = number <= shown.pages().unwrap_or(shown.number);
        let is_next = shown.has_more && shown.number.checked_add(1) == Some(number);
        let is_known = is_known || is_next;
        let is_other = is_known && number != shown.number;
        is_other.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_page_size(&self) -> Result<(), Refusal> {
        let is_list = matches!(self.listing(), View::Context(_));
        is_list.then_some(()).ok_or(Refusal::NotThere)
    }

    /// The number of a page can be typed where there is more than one, or where that isn't known.
    pub(super) fn check_typed_page(&self) -> Result<(), Refusal> {
        let View::Context(view) = self.listing() else {
            return Err(Refusal::NotThere);
        };
        let shown = view.paging().ok_or(Refusal::NotThere)?;
        let first = NonZeroU64::MIN;
        let is_only = shown.pages() == Some(first) && shown.number == first;
        (!is_only).then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn write_page(&mut self, text: String) {
        if let View::Context(view) = self.listing_mut() {
            view.typed = Some(text);
        }
    }

    pub(super) fn show_typed_page(&mut self) {
        let View::Context(view) = self.listing_mut() else {
            return;
        };
        let Some((typed, shown)) = view.typed.take().zip(view.paging()) else {
            return;
        };
        let last = shown.pages().unwrap_or(NonZeroU64::MAX);
        let number = match typed.trim().parse::<u64>() {
            Ok(number) => NonZeroU64::new(number).unwrap_or(NonZeroU64::MIN).min(last),
            Err(_) => return,
        };
        if number != shown.number {
            self.show_page(number);
        }
    }

    pub(super) fn show_page(&mut self, number: NonZeroU64) {
        if let View::Context(view) = self.listing_mut() {
            (view.typed, view.is_instead) = (None, false);
            view.page.at = At::Number(number);
            view.covered.another();
        }
    }

    pub(super) fn show_page_size(&mut self, size: NonZeroU16) {
        if let View::Context(view) = self.listing_mut() {
            (view.typed, view.is_instead) = (None, false);
            view.page = PageRequest {
                at: At::Number(NonZeroU64::MIN),
                size: Some(size),
            };
            view.covered.another();
        }
    }

    pub(super) fn take_path(&mut self, path: Result<Path, Error>) {
        if path.as_ref().is_err_and(Error::is_gone) && self.selected_is_gone() {
            return;
        }
        let is_gone = path.as_ref().is_err_and(Error::is_gone);
        self.path.settle_again(path);
        self.see_undo();
        if let Some(name) = self.path_shown() {
            let context = self.selected;
            self.was_called = Some(Called { context, name });
        }
        // One that spans every context is there without the one that was selected, and the root is where the way out
        // leads.
        let is_in_one = self
            .view_place()
            .context()
            .is_some_and(|it| it != ContextId::ROOT);
        if is_gone && is_in_one {
            if self.beside.is_none() && self.holds_words() {
                self.undo_is_gone();
                // What else it shows was read while the context was there.
                self.read_shown_again();
            } else {
                self.find_nowhere(true);
            }
            return;
        }
        if let Load::Ready(path) = &self.path {
            self.tree.reveal(path);
        }
    }

    /// The list can have become shorter since its page was chosen. Beyond its end the last page is asked for instead, once:
    /// where the list is shorter still by then, that empty page shows, and Previous leads to the last there is.
    pub(super) fn take_covered(&mut self, covered: Result<Covered, Error>) {
        let edition = self.next_turn();
        let View::Context(view) = self.listing_mut() else {
            return;
        };
        let was_instead = std::mem::take(&mut view.is_instead);
        let last = covered.as_ref().ok().and_then(Covered::last_instead);
        match last.filter(|_| !was_instead) {
            Some(last) => (view.page.at, view.is_instead) = (At::Number(last), true),
            None => {
                if let Ok(covered) = &covered {
                    if Some(covered) != view.covered.shown() {
                        view.edition = edition;
                    }
                    view.last = Some(covered.paging());
                }
                // Another page that was asked for isn't the one that shows, which would stand under its number.
                if view.is_turning() {
                    view.covered.settle(covered);
                } else {
                    view.covered.settle_again(covered);
                }
            }
        }
    }
}

/// A view as it is kept for coming back to.
fn put_away(view: &View) -> View {
    let mut view = view.clone();
    view.put_away();
    view
}

/// The search that a view is of, as its field has it.
fn asked_in(view: &View) -> &str {
    match view {
        View::Search(SearchView {
            asked: Some(asked), ..
        }) => asked.query.as_str(),
        _ => "",
    }
}
