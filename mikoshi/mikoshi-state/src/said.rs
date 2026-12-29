//! What was said that a person looks for: the turns that the service found, below the chats that it found by their names, and by the
//! same words. It is asked for once the names have answered, whatever that answer was, so nothing of theirs moves as it comes.

use mikoshi_domain::chat::{Said, SaidId, Sought};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::id::{ContextId, SessionId};
use native_core::page::{Page, PageRequest};

use crate::kit::list::{Growing, Rest, again};
use crate::view::PAGE_SIZES;

/// How many turns are kept. Whoever has read as many looks for another word.
const MOST: usize = 1_000;

/// The turns found so far, the latest first, each once, and what follows them: of more than 1,000 nothing.
pub type List = Growing<Entry<Said, SaidId>, Error>;

/// What was found, and by what: a person may look for something else by now.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    by: Sought,
    list: List,
}

impl Found {
    /// What it was looked for by. The words to mark in a [passage](Said::passage) are these.
    pub fn by(&self) -> &Sought {
        &self.by
    }

    /// The turns.
    pub fn turns(&self) -> &List {
        &self.list
    }
}

/// The turn of a chat that a person has come to by what was said in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSought {
    /// The turn.
    pub id: SaidId,
    /// Another number each time that a person comes to one, the same one again too: once for each, the chat goes there.
    pub number: u64,
}

/// A closed module of the state: only its own calls change it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Sayings {
    found: Option<Found>,
    /// Why the service can't find any.
    lack: Option<Error>,
}

impl Sayings {
    pub(crate) fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }

    pub(crate) fn lack(&self) -> Option<&Error> {
        self.lack.as_ref()
    }

    /// What is read by `sought`. What was found by something else waits for nothing.
    fn of(&self, sought: &Sought) -> Option<&List> {
        let found = self.found.as_ref().filter(|it| it.by == *sought);
        found.map(|it| &it.list)
    }

    fn of_mut(&mut self, sought: &Sought) -> Option<&mut List> {
        let found = self.found.as_mut().filter(|it| it.by == *sought);
        found.map(|it| &mut it.list)
    }

    /// The page that is awaited of what `sought` finds.
    pub(crate) fn awaited(&self, sought: &Sought) -> Option<&PageRequest> {
        self.of(sought)?.awaited()
    }

    /// Looks by `sought` from now on, where it doesn't yet. What was found by anything else goes.
    pub(crate) fn seek(&mut self, sought: &Sought) {
        if self.of(sought).is_some() {
            return;
        }
        let is_sent = self.lack.is_none() && sought.finds_said();
        self.found = is_sent.then(|| {
            let mut list = Growing::reading();
            list.replace();
            let by = sought.clone();
            Found { by, list }
        });
    }

    /// Another service may answer by now, so one that couldn't find any is asked again.
    pub(crate) fn hope_again(&mut self) {
        self.lack = None;
    }

    /// Reads it again from the start, as far as it was read.
    pub(crate) fn read_again(&mut self, sought: &Sought) {
        if let Some(list) = self.of_mut(sought) {
            let (usual, most) = PAGE_SIZES;
            list.restart(again(list.entries().len(), usual, most));
        }
    }

    pub(crate) fn has_more(&self, sought: &Sought) -> bool {
        self.of(sought).is_some_and(Growing::has_more)
    }

    pub(crate) fn read_on(&mut self, sought: &Sought) {
        if let Some(list) = self.of_mut(sought) {
            list.read_on();
        }
    }

    /// Whether it failed for what can pass by itself. A search that took too long does so again.
    pub(crate) fn is_unread(&self, sought: &Sought) -> bool {
        let rest = self.of(sought).map(Growing::rest);
        matches!(rest, Some(Rest::Failed(_, error)) if error.is_transient() && !error.took_too_long())
    }

    /// Takes a page. It says whether that is the first answer of what `sought` finds.
    pub(crate) fn settle(
        &mut self,
        sought: &Sought,
        page: &PageRequest,
        answer: Result<Page<Entry<Said, SaidId>>, Error>,
    ) -> bool {
        let Some(list) = self.of_mut(sought) else {
            return false;
        };
        let is_first = list.is_replaced();
        if let Err(error @ Error::Lacks(Lack::FindSaid)) = answer {
            self.lack = Some(error);
            self.found = None;
            return is_first;
        }
        let reads_on = answer.is_ok() && !list.is_read_again();
        let held = list.entries().len();
        list.settle(page, answer);
        list.keep_first(|entry| match entry {
            Ok(said) => Some(said.id),
            Err(unreadable) => unreadable.id,
        });
        let now = list.entries().len();
        // A service that goes in circles, as by a cursor that it gave before, never comes to an end by itself.
        if now >= MOST || reads_on && now == held {
            list.end();
        }
        is_first
    }

    /// Whether something that was found is of this session.
    pub(crate) fn has(&self, session: SessionId) -> bool {
        let mut list = self.found.iter().flat_map(|it| it.list.entries());
        list.any(|entry| match entry {
            Ok(said) => said.id.session == session,
            Err(unreadable) => unreadable.id.is_some_and(|it| it.session == session),
        })
    }

    /// Whether what was found is of this context, or of one below it.
    pub(crate) fn names(&self, context: ContextId) -> bool {
        let list = self.found.iter().flat_map(|it| it.list.entries());
        list.flatten()
            .any(|it| it.path.iter().any(|step| step.id == context))
    }

    /// Takes the name that a session has now.
    pub(crate) fn see(&mut self, session: SessionId, name: Option<&String>) {
        let list = self.found.iter_mut().flat_map(|it| it.list.entries_mut());
        for said in list.flatten().filter(|it| it.id.session == session) {
            said.name = name.cloned();
        }
    }

    /// Takes out what was said in a session that is gone.
    pub(crate) fn take_out(&mut self, gone: SessionId) {
        if let Some(found) = &mut self.found {
            found.list.take_out(|entry| match entry {
                Ok(said) => said.id.session == gone,
                Err(unreadable) => unreadable.id.is_some_and(|it| it.session == gone),
            });
        }
    }
}
