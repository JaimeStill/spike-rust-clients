//! The chats of every context in one list, as far as they are read: the latest first, each with where it is and whether it
//! waits for a person. It is read, and kept as new as the service, only while it shows
//! ([`State::shows_conversations`](crate::state::State::shows_conversations)).

use mikoshi_domain::chat::{Conversation, Session};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};
use native_core::page::{Page, PageRequest};

use crate::kit::list::{Growing, Rest, again};
use crate::view::PAGE_SIZES;

/// The chats read so far, in the service's order, each once, and what follows them.
pub type List = Growing<Entry<Conversation, SessionId>, Error>;

/// A closed module of the state: only its own calls change it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Conversations {
    is_shown: bool,
    /// `None` until it was shown first. What was read of it stays while it doesn't show.
    list: Option<List>,
    /// How often what it says may have changed.
    edition: u64,
}

impl Conversations {
    pub(crate) fn list(&self) -> Option<&List> {
        self.list.as_ref()
    }

    pub(crate) fn edition(&self) -> u64 {
        self.edition
    }

    /// The list, to change it.
    fn changed(&mut self) -> Option<&mut List> {
        self.edition += 1;
        self.list.as_mut()
    }

    /// The list, while it shows.
    fn shown(&self) -> Option<&List> {
        self.list.as_ref().filter(|_| self.is_shown)
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.is_shown
    }

    /// The page that it waits for.
    pub(crate) fn awaited(&self) -> Option<&PageRequest> {
        self.shown()?.awaited()
    }

    /// Whether what a session went through is worth reading it again for. It isn't where the service has no such list: that
    /// is asked again only with everything else, as after an outage, in which another service may have come.
    pub(crate) fn follows(&self) -> bool {
        let is_lacking = |list: &List| matches!(list.rest(), Rest::Failed(_, Error::Lacks(_)));
        self.shown().is_some_and(|list| !is_lacking(list))
    }

    /// Whether a chat may be in this context, or in one below it. Of what isn't read, or can't be, nobody knows.
    pub(crate) fn may_name(&self, context: ContextId) -> bool {
        let Some(list) = self.shown().filter(|_| self.follows()) else {
            return false;
        };
        let is_in = |entry: &Entry<Conversation, SessionId>| match entry {
            Ok(conversation) => conversation.path.iter().any(|it| it.id == context),
            Err(_) => true,
        };
        list.awaited().is_some() || list.entries().iter().any(is_in)
    }

    /// The session `id`, as the list has it, whether it shows or not.
    pub(crate) fn find(&self, id: SessionId) -> Option<&Conversation> {
        let entries = self.list.iter().flat_map(|list| list.entries());
        entries.flatten().find(|it| it.session.id == id)
    }

    /// Whether it shows, and is neither being read nor failed.
    pub(crate) fn is_up_to_date(&self) -> bool {
        let list = self.shown();
        list.is_some_and(|it| matches!(it.rest(), Rest::More(_) | Rest::End))
    }

    /// Takes a session as it is now, and whether a call in it waits.
    pub(crate) fn see(&mut self, now: &Session, waits: bool) {
        let entries = self.changed().into_iter().flat_map(List::entries_mut);
        for conversation in entries.flatten().filter(|it| it.session.id == now.id) {
            conversation.session = now.clone();
            conversation.needs_decision = waits;
        }
    }

    /// Takes out a session that is gone.
    pub(crate) fn take_out(&mut self, gone: SessionId) {
        if let Some(list) = self.changed() {
            list.take_out(|entry| match entry {
                Ok(conversation) => conversation.session.id == gone,
                Err(unreadable) => unreadable.id == Some(gone),
            });
        }
    }

    /// Whether it shows, and failed for what can pass.
    pub(crate) fn is_unread(&self) -> bool {
        self.shown().is_some_and(
            |list| matches!(list.rest(), Rest::Failed(_, error) if error.is_transient()),
        )
    }

    /// What was read before shows at once, and is read again.
    pub(crate) fn show(&mut self, is_shown: bool) {
        self.is_shown = is_shown;
        if !is_shown {
            return;
        }
        match self.list {
            Some(_) => self.read_again(),
            None => {
                self.edition += 1;
                self.list = Some(Growing::reading());
            }
        }
    }

    /// Reads it again from the start while it shows, as far as it was read.
    pub(crate) fn read_again(&mut self) {
        if !self.is_shown {
            return;
        }
        if let Some(list) = self.changed() {
            let (usual, most) = PAGE_SIZES;
            list.restart(again(list.entries().len(), usual, most));
        }
    }

    pub(crate) fn has_more(&self) -> bool {
        self.shown().is_some_and(Growing::has_more)
    }

    pub(crate) fn read_on(&mut self) {
        if let Some(list) = self.changed() {
            list.read_on();
        }
    }

    pub(crate) fn settle(
        &mut self,
        page: &PageRequest,
        answer: Result<Page<Entry<Conversation, SessionId>>, Error>,
    ) {
        if let Some(list) = self.changed() {
            list.settle(page, answer);
            list.keep_first(|entry| match entry {
                Ok(conversation) => Some(conversation.session.id),
                Err(unreadable) => unreadable.id,
            });
        }
    }
}
