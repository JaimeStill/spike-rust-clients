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
    is_cut: bool,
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

    /// Whether more was said than is kept: the list ends though the service has more.
    pub fn is_cut(&self) -> bool {
        self.is_cut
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
    /// Whether a person looks for something else since. Nothing more is read of it then, also where they come back to its words.
    is_left: bool,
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

    /// What is read by what a person looks for now.
    pub(crate) fn current(&self) -> Option<&List> {
        let found = self.found.as_ref().filter(|_| !self.is_left);
        found.map(|it| &it.list)
    }

    /// The page that is awaited, and by what.
    pub(crate) fn awaited(&self) -> Option<(&Sought, &PageRequest)> {
        let found = self.found.as_ref().filter(|_| !self.is_left)?;
        Some((&found.by, found.list.awaited()?))
    }

    fn current_mut(&mut self) -> Option<&mut Found> {
        self.found.as_mut().filter(|_| !self.is_left)
    }

    /// Reads nothing more by what it was asked by, since a person looks for something else. What was found stays until that is
    /// [sought](Self::seek).
    pub(crate) fn leave(&mut self) {
        self.is_left = true;
    }

    /// Looks by `sought` from now on, where it doesn't yet. What was found before it was [left](Self::leave) goes.
    pub(crate) fn seek(&mut self, sought: &Sought) {
        if self.current().is_some() {
            return;
        }
        let is_sent = self.lack.is_none() && sought.finds_said();
        self.is_left = false;
        self.found = is_sent.then(|| {
            let mut list = Growing::reading();
            list.replace();
            let by = sought.clone();
            Found {
                by,
                list,
                is_cut: false,
            }
        });
    }

    /// Another service may answer by now, so one that couldn't find any is asked again.
    pub(crate) fn hope_again(&mut self) {
        self.lack = None;
    }

    /// Reads it again from the start, as far as it was read, since something happened. A search that took too long would again,
    /// and nobody asks for it: it is left as it is.
    pub(crate) fn read_again(&mut self) {
        if !self.took_too_long() {
            self.ask_again();
        }
    }

    /// Reads it again for a person who asks for that, whatever became of it before.
    pub(crate) fn ask_again(&mut self) {
        if let Some(Found { list, .. }) = self.current_mut() {
            let (usual, most) = PAGE_SIZES;
            list.restart(again(list.entries().len(), usual, most));
        }
    }

    pub(crate) fn read_on(&mut self) {
        if let Some(found) = self.current_mut() {
            found.list.read_on();
        }
    }

    fn took_too_long(&self) -> bool {
        let rest = self.current().map(Growing::rest);
        matches!(rest, Some(Rest::Failed(_, error)) if error.took_too_long())
    }

    /// Whether it failed for what can pass by itself.
    pub(crate) fn is_unread(&self) -> bool {
        let rest = self.current().map(Growing::rest);
        matches!(rest, Some(Rest::Failed(_, error)) if error.is_transient())
            && !self.took_too_long()
    }

    /// Takes a page. It says whether that is the first answer to what a person looks for.
    pub(crate) fn settle(
        &mut self,
        page: &PageRequest,
        answer: Result<Page<Entry<Said, SaidId>>, Error>,
    ) -> bool {
        let Some(found) = self.current_mut() else {
            return false;
        };
        let list = &mut found.list;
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
        let is_full = now >= MOST;
        match list.rest() {
            Rest::More(_) => found.is_cut = is_full,
            Rest::End => found.is_cut = false,
            // It is as it was until that is known.
            Rest::Reading(_) | Rest::Failed(..) => {}
        }
        if is_full || reads_on && now == held {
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
