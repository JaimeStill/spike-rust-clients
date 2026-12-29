//! The list that stays while something from it is open, in the layout that has a place for both ([`Areas::List`]).
//!
//! While nothing from it is open, the list is [the view](State::view), as in every layout. What a person opens from it is the view
//! then, and the list stands beside that with all that it was. So whoever acts on a list asks [`listing`](State::listing),
//! wherever it stands.
//!
//! The two are one step of the [history](super::places): the next row takes the place of the last, and Back leaves the list. A
//! link in what is open is a step of its own. Where there is room for one of them, the list is the step behind what was opened
//! from it, which is how the other layouts have it, and it is taken back from there once there is room again.

use super::State;
use super::places::Step;
use crate::area::Areas;
use crate::command::{ListRow, Refusal};
use crate::focus::{Focus, InView};
use crate::location::Location;
use crate::view::View;

/// The list beside the view. It is of the selected context, or of all.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ListBeside {
    /// The step that first showed it, by which the UI keeps where it is scrolled to.
    pub(super) step: u64,
    pub(super) view: View,
}

/// What shows.
impl State {
    /// The list that stands beside the view, while something from it is open.
    pub fn list(&self) -> Option<&View> {
        self.list.as_ref().map(|it| &it.view)
    }

    /// The step of the history that the list beside the view was first shown at, as [`step`](Self::step) is the view's.
    pub fn list_step(&self) -> Option<u64> {
        self.list.as_ref().map(|it| it.step)
    }

    /// Whether the layout has a place for a list and one for what is opened from it.
    pub fn keeps_list(&self) -> bool {
        self.areas == Areas::List
    }

    /// The list that shows, beside the view or as the view. It is another view where none does.
    pub fn listing(&self) -> &View {
        self.list().unwrap_or(&self.view)
    }

    pub(super) fn listing_mut(&mut self) -> &mut View {
        self.list
            .as_mut()
            .map_or(&mut self.view, |list| &mut list.view)
    }

    /// The row of the list that is open beside it, whether or not the list has it on the page that shows.
    pub fn row_open(&self) -> Option<ListRow> {
        let list = self.list()?;
        match (&self.view, list) {
            (View::Item(view), View::Search(_)) => Some(ListRow::Match(view.found_in?, view.id)),
            (View::Item(view), _) => Some(ListRow::Item(view.id)),
            (View::Session(view), _) => Some(ListRow::Chat(view.session)),
            _ => None,
        }
    }

    /// Whether a list has a place of its own now, with something from it beside it or nothing yet.
    pub(crate) fn has_list(&self) -> bool {
        self.keeps_list() && self.listing().is_list()
    }

    /// Whether this control, as the view has it where that stands alone, has gone with the list to its place.
    pub(crate) fn went_with_list(&self, control: &InView) -> bool {
        // What is said over a context, and done with it, stands over the list always. All else is what the list has while nothing
        // from it is open, but for what begins a chat, which is beside those there are.
        let is_over = matches!(
            control,
            InView::Undo | InView::Context | InView::Chat | InView::Begin(_)
        );
        self.has_list() && (is_over || self.list.is_none() && !begins_chat(control))
    }

    /// The heading of what a person has come to.
    pub(super) fn heading(&self) -> Focus {
        self.where_it_stands(InView::Top)
    }

    /// A control of the view, or of the list where it belongs to that.
    fn where_it_stands(&self, control: InView) -> Focus {
        if self.went_with_list(&control) {
            Focus::List(control)
        } else {
            Focus::View(control)
        }
    }

    /// Where a row of the list that shows leads.
    fn leads_to(&self, row: ListRow) -> Option<Location> {
        let context = self.selected;
        match (row, self.listing()) {
            (ListRow::Item(item), View::Context(view)) => {
                let covered = view.covered.shown()?;
                let mut items = covered.page.items.iter().flatten();
                items.any(|it| it.id == item).then_some(())?;
                Some(Location::Item { context, item })
            }
            (ListRow::Match(text, item), View::Search(view)) => {
                let mut found = view.found()?.matches.found.iter();
                found
                    .any(|it| (it.text_sha256, it.item) == (text, item))
                    .then_some(())?;
                Some(Location::Item { context, item })
            }
            (ListRow::Chat(session), View::Sessions(view)) => {
                let mut sessions = view.sessions.entries().iter().flatten();
                sessions.any(|it| it.id == session).then_some(())?;
                Some(Location::Session {
                    context,
                    session,
                    agent: None,
                })
            }
            (ListRow::Chat(session), View::Chats) => {
                let own = &self.conversations.find(session)?.session;
                Some(Location::Session {
                    context: own.context,
                    session,
                    agent: None,
                })
            }
            _ => None,
        }
    }

    pub(super) fn check_row_of_list(&self, row: ListRow) -> Result<(), Refusal> {
        let leads = self.keeps_list() && self.leads_to(row).is_some();
        leads.then_some(()).ok_or(Refusal::NotThere)
    }
}

/// Coming and going.
impl State {
    /// Opens what a row leads to beside the list, unless that is open: a person who comes back to its row finds it as they left
    /// it. The focus stays where it is, and what is typed in the search too, since the list is the place they are at.
    pub(super) fn look(&mut self, row: ListRow) {
        if self.row_open() == Some(row) {
            return;
        }
        let Some(to) = self.leads_to(row) else {
            return;
        };
        let says_it_waits = |of| {
            let listed = self.conversations.find(of);
            *self.listing() == View::Chats && listed.is_some_and(|it| it.needs_decision)
        };
        // A person who goes down the list hears of each row what that says, and it once.
        let waits = match row {
            ListRow::Chat(session) => Some(session).filter(|it| says_it_waits(*it)),
            _ => None,
        };
        // Another match in the same item only has it go to that.
        if self.list.is_none() || self.view_place() != to {
            self.show(to);
        }
        if let Some(chat) = waits.and_then(|session| self.chat_mut(session)) {
            chat.is_said_to_wait = chat.told.is_empty();
        }
        if let (ListRow::Match(text, _), View::Item(view)) = (row, &mut self.view) {
            view.found_in = Some(text);
        }
    }

    pub(super) fn go_into(&mut self, row: ListRow) {
        self.look(row);
        self.request_focus(Focus::View(InView::Top));
    }

    /// Whether going there opens something from the list that shows with nothing open beside it: the step then is the list's.
    pub(super) fn opens_from_list(&self, location: &Location) -> bool {
        self.keeps_list() && self.list.is_none() && holds(&self.view_place(), location)
    }

    /// The list that stands beside what is at `location`: the one that shows, where that is of it too, or else that of its context.
    pub(super) fn list_for(&mut self, location: &Location) -> Option<ListBeside> {
        if !self.keeps_list() {
            return None;
        }
        let own = own_list(location)?;
        if holds(&self.listing().location(self.selected), location) {
            return self.list.clone().or_else(|| {
                Some(ListBeside {
                    step: self.step,
                    view: self.view.clone(),
                })
            });
        }
        let (step, mut view) = self.kept_at(&own).unwrap_or_else(|| {
            self.visits += 1;
            (self.visits, View::at(own))
        });
        view.ask_again();
        Some(ListBeside { step, view })
    }

    /// Has the list that shows beside what is open be the view again, and read again, with nothing open from it.
    pub(super) fn show_list(&mut self, ListBeside { step, view }: ListBeside) {
        let context = view.location(self.selected).context();
        self.go(context, view, None);
        self.step = step;
        self.view.ask_again();
    }

    /// Shows the list alone where what was open beside it is gone, or else this in its place.
    pub(super) fn leave_opened(&mut self, or_else: Location) {
        match self.list.clone() {
            Some(list) => self.show_list(list),
            None => self.show(or_else),
        }
    }

    /// Reads all that the page shows again since something happened.
    pub(super) fn read_shown_again(&mut self) {
        self.view.read_again();
        if let Some(list) = &mut self.list {
            list.view.read_again();
        }
    }

    /// Has the list stand where the layout has it: beside what was opened from it, or one step behind that. A layout that has no
    /// place for it, a step that was left in one, and a window that is made wider all come here.
    pub(super) fn fit_list(&mut self) {
        if !self.keeps_list() {
            if let Some(list) = self.list.take() {
                let behind = self.step_of(list);
                self.history.put_behind(behind);
            }
            return;
        }
        let place = self.view_place();
        if self.list.is_some() || own_list(&place).is_none() {
            return;
        }
        let behind = self
            .history
            .take_behind(|step| step.list.is_none() && holds(&step.place(), &place));
        self.list = match behind {
            Some(Step {
                number, mut view, ..
            }) => {
                view.ask_again();
                Some(ListBeside { step: number, view })
            }
            None => self.list_for(&place),
        };
    }

    /// Has the list stand alone, where a person is in it as the layout loses its place, and says where the focus is then. What was
    /// open beside it was opened from there, and can be again.
    pub(super) fn part_from_opened(&mut self, focus: Focus) -> Focus {
        let Focus::List(control) = focus else {
            return focus;
        };
        if let Some(ListBeside { step, view }) = self.list.take() {
            self.leave_doubt();
            self.turn_to(view.location(self.selected).context(), view, None);
            self.drafts.forget_discarded();
            self.drop_chats();
            self.visits += 1;
            self.step = step;
        }
        Focus::View(control)
    }

    /// Where the focus is that was at a control of the view, once the layout has a place for the list.
    pub(super) fn part_from_list(&self, focus: Focus) -> Focus {
        match focus {
            Focus::View(control) => self.where_it_stands(control),
            _ => focus,
        }
    }
}

/// Whether it is among what a new chat is written with.
pub(crate) fn begins_chat(control: &InView) -> bool {
    matches!(control, InView::Message | InView::Send | InView::Unsent(..))
}

/// Whether what is at `location` is opened from the list at `list`. A list of every context's chats has any.
fn holds(list: &Location, location: &Location) -> bool {
    match (list, location) {
        (
            Location::Context(of) | Location::Search { context: of, .. },
            Location::Item { context, .. },
        )
        | (Location::Sessions(of), Location::Session { context, .. }) => of == context,
        (Location::Chats, Location::Session { .. }) => true,
        _ => false,
    }
}

/// The list that has what is at `location`, however a person came there, or `None` of what no list has.
fn own_list(location: &Location) -> Option<Location> {
    match location {
        Location::Item { context, .. } => Some(Location::Context(*context)),
        Location::Session { context, .. } => Some(Location::Sessions(*context)),
        _ => None,
    }
}
