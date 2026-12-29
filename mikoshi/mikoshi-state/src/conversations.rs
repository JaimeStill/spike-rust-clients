//! The chats of every context in one list, as far as they are read: the latest first, each with where it is and whether it
//! waits for a person. It is read, and kept as new as the service, only while it shows
//! ([`State::shows_conversations`](crate::state::State::shows_conversations)).
//!
//! A person looks for some of them by words and by a context, and the service finds them, so that none is missed for not
//! having been read yet. What was read before shows until the found ones are there.

use mikoshi_domain::chat::{Conversation, Said, SaidId, Session, Sought};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::id::{ContextId, SessionId};
use native_core::page::{Page, PageRequest};

use crate::dialog::Subject;
use crate::kit::list::{Growing, Rest, again};
use crate::said::{Found, Sayings};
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
    /// What a person looks for, as they typed it, and in which context.
    typed: String,
    within: Option<Subject>,
    /// What the list is read by.
    sought: Sought,
    /// Why it isn't read by what a person looks for, or not in the context that they chose.
    trouble: Option<Unsought>,
    /// What was said in them.
    said: Sayings,
}

/// Why the list isn't of what a person looks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Unsought {
    /// The service can't find any. All of them show.
    Lacks(Error),
    /// The context that was chosen is gone, which was called so. All of them are looked through.
    Gone(String),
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

    /// The page that it waits for, and by what.
    pub(crate) fn awaited(&self) -> Option<(&Sought, &PageRequest)> {
        Some((&self.sought, self.shown()?.awaited()?))
    }

    /// What a person typed to find some.
    pub(crate) fn typed(&self) -> &str {
        &self.typed
    }

    /// The context whose chats, and those beneath it, are looked through, or `None` for all.
    pub(crate) fn within(&self) -> Option<&Subject> {
        self.within.as_ref()
    }

    /// Whether the list is of what a person looks for, and that is some of them.
    pub(crate) fn is_narrowed(&self) -> bool {
        !self.sought.is_all()
    }

    pub(crate) fn trouble(&self) -> Option<&Unsought> {
        self.trouble.as_ref()
    }

    /// What is wrong with what was typed, by which nothing is looked for then.
    pub(crate) fn unread(&self) -> Option<Error> {
        self.asked().err()
    }

    fn asked(&self) -> Result<Sought, Error> {
        Sought::new(&self.typed, self.within.as_ref().map(|it| it.id))
    }

    /// Looks by what is typed now. It says whether the list has to be read for that.
    pub(crate) fn write(&mut self, text: String) -> bool {
        self.typed = text;
        self.seek()
    }

    /// Looks through the chats of this context and of those beneath it, or through all.
    pub(crate) fn look_within(&mut self, context: Option<Subject>) -> bool {
        self.within = context.filter(|it| it.id != ContextId::ROOT);
        _ = self.trouble.take_if(|it| matches!(it, Unsought::Gone(_)));
        self.seek()
    }

    fn seek(&mut self) -> bool {
        let is_lacking = matches!(self.trouble, Some(Unsought::Lacks(_)));
        let sought = match self.asked() {
            _ if is_lacking => return false,
            Ok(sought) if sought != self.sought => sought,
            _ => return false,
        };
        self.sought = sought;
        self.said.leave();
        if let Some(list) = self.changed() {
            list.replace();
        }
        self.is_shown
    }

    /// Another service may answer by now, so one that couldn't find any is asked again, for what was said too as the names are
    /// read again.
    pub(crate) fn hope_again(&mut self) {
        self.said.hope_again();
        let lack = self.trouble.take_if(|it| matches!(it, Unsought::Lacks(_)));
        if lack.is_some() {
            self.seek();
        }
    }

    /// Reads all of it again for a person who asks for that.
    pub(crate) fn ask_anew(&mut self) {
        self.hope_again();
        self.read_again();
        if self.is_shown {
            self.edition += 1;
            self.said.ask_again();
        }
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
        // What another context is called, or where it is now, may bring a chat in.
        if self.is_narrowed() {
            return true;
        }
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
        self.said.see(now.id, now.name.as_ref());
    }

    /// Takes out a session that is gone.
    pub(crate) fn take_out(&mut self, gone: SessionId) {
        self.said.take_out(gone);
        if let Some(list) = self.changed() {
            list.take_out(|entry| match entry {
                Ok(conversation) => conversation.session.id == gone,
                Err(unreadable) => unreadable.id == Some(gone),
            });
        }
    }

    /// Whether it shows, and failed for what can pass.
    pub(crate) fn is_unread(&self) -> bool {
        let is_unread =
            |list: &List| matches!(list.rest(), Rest::Failed(_, error) if error.is_transient());
        self.shown().is_some_and(is_unread) || self.is_shown && self.said.is_unread()
    }

    /// What was read before shows at once, and is read again. What the service can't do it can't by a person's coming back either.
    pub(crate) fn show(&mut self, is_shown: bool) {
        self.is_shown = is_shown;
        if !is_shown {
            return;
        }
        match self.list {
            Some(_) => {
                self.read_again();
                self.read_said_again();
            }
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

    /// Takes a page. It says how many were found, where it is the first of what a person looks for.
    pub(crate) fn settle(
        &mut self,
        page: &PageRequest,
        answer: Result<Page<Entry<Conversation, SessionId>>, Error>,
    ) -> Option<u64> {
        let answer = match answer {
            Err(error @ Error::Lacks(Lack::FindConversations)) => {
                self.trouble = Some(Unsought::Lacks(error));
                self.look_through_all();
                return None;
            }
            Err(error) if error.is_gone() && self.let_go_of_context() => return None,
            answer => answer,
        };
        let is_first = self.list.as_ref().is_some_and(List::is_replaced) && self.is_narrowed();
        let found = answer.as_ref().ok().filter(|_| is_first);
        let found = found.and_then(|it| it.total);
        if let Some(list) = self.changed() {
            list.settle(page, answer);
            list.keep_first(|entry| match entry {
                Ok(conversation) => Some(conversation.session.id),
                Err(unreadable) => unreadable.id,
            });
        }
        self.follow_name();
        // Whatever they answered: what was said doesn't rest on that.
        self.said.seek(&self.sought);
        found
    }

    pub(crate) fn said(&self) -> Option<&Found> {
        self.said.found()
    }

    /// Why what was said can't be found.
    pub(crate) fn said_lack(&self) -> Option<&Error> {
        self.said.lack()
    }

    /// Whether what was said was looked for by what the list is of.
    pub(crate) fn follows_said(&self) -> bool {
        self.is_shown && self.said.current().is_some()
    }

    /// The page that is awaited of what was said, and by what. While the chats are read by something new, none is.
    pub(crate) fn awaited_said(&self) -> Option<(&Sought, &PageRequest)> {
        self.said.awaited().filter(|_| self.is_shown)
    }

    /// Whether what happened to a context may have altered what was said in those that are looked through. Of what is awaited
    /// nobody knows.
    pub(crate) fn said_may_name(&self, context: ContextId) -> bool {
        let is_known = self.awaited_said().is_none() && self.within.is_none();
        self.follows_said() && (!is_known || self.said.names(context))
    }

    /// Whether what happened to a session may have altered what was said that was found.
    pub(crate) fn said_may_have(&self, session: SessionId) -> bool {
        self.follows_said() && (self.awaited_said().is_some() || self.said.has(session))
    }

    /// Whether something was looked for among the names whose words are too short to be looked for in what was said.
    pub(crate) fn is_too_short(&self) -> bool {
        let is_read = self.shown().is_some_and(|it| !it.is_replaced());
        is_read && !self.sought.words().is_empty() && !self.sought.finds_said()
    }

    pub(crate) fn has_more_said(&self) -> bool {
        self.is_shown && self.said.current().is_some_and(Growing::has_more)
    }

    pub(crate) fn read_on_said(&mut self) {
        self.edition += 1;
        self.said.read_on();
    }

    pub(crate) fn read_said_again(&mut self) {
        if self.is_shown {
            self.edition += 1;
            self.said.read_again();
        }
    }

    /// Takes a page of what was said. It says whether that is the first answer of what a person looks for.
    pub(crate) fn settle_said(
        &mut self,
        page: &PageRequest,
        answer: Result<Page<Entry<Said, SaidId>>, Error>,
    ) -> bool {
        if matches!(&answer, Err(error) if error.is_gone()) && self.let_go_of_context() {
            return false;
        }
        self.edition += 1;
        self.said.settle(page, answer)
    }

    /// Looks through all of them, since the context that was chosen is gone. It says whether one was.
    fn let_go_of_context(&mut self) -> bool {
        let Some(gone) = self.within.take() else {
            return false;
        };
        self.trouble = Some(Unsought::Gone(gone.to_string()));
        self.seek();
        true
    }

    /// Reads all of them, while what a person looks for stays as they wrote it.
    fn look_through_all(&mut self) {
        self.sought = Sought::default();
        self.said.leave();
        if let Some(list) = self.changed() {
            list.replace();
        }
    }

    /// The chosen context is called what the list calls it, since another may have renamed or moved it.
    fn follow_name(&mut self) {
        let Some(within) = &mut self.within else {
            return;
        };
        let entries = self.list.iter().flat_map(|list| list.entries()).flatten();
        let names = entries.filter_map(|it| {
            let down = it.path.iter().position(|step| step.id == within.id)?;
            Some(&it.path[..=down])
        });
        if let Some(path) = names.into_iter().next() {
            within.names = path.iter().skip(1).map(|it| it.name.clone()).collect();
        }
    }
}
