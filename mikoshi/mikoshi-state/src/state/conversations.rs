//! The list of every context's chats: showing it, and reading on in it. What makes it old is in [`super::fresh`].

use mikoshi_domain::chat::Conversation;
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};
use native_core::page::{Page, PageRequest};

use super::State;
use super::fresh::Topic;
use crate::command::Refusal;
use crate::conversations::{List, Unsought};
use crate::dialog::{Dialog, Subject};
use crate::picker::Picker;

impl State {
    /// The chats of every context, the latest first, each once, as far as they were read. `None` until they first
    /// show, at [their own place](crate::location::Location::Chats) or [beside a chat](State::lists_chats_beside); while they
    /// don't, they are as they were.
    ///
    /// A service that is older than this client can't list them. Then what [follows](crate::kit::list::Growing::rest) says so by
    /// [`Error::Lacks`](mikoshi_domain::error::Error::Lacks), and everything else goes on.
    pub fn conversations(&self) -> Option<&List> {
        self.conversations.list()
    }

    /// A number that is another once what they say may have changed.
    pub fn conversations_edition(&self) -> u64 {
        self.conversations.edition()
    }

    /// Whether they show.
    pub fn shows_conversations(&self) -> bool {
        self.conversations.is_shown()
    }

    pub(super) fn show_conversations(&mut self, is_shown: bool) {
        if is_shown == self.conversations.is_shown() {
            return;
        }
        // One that was asked for before they were hidden may be older than what has happened since.
        self.touch(&[]);
        self.conversations.show(is_shown);
    }

    pub(super) fn check_more_conversations(&self) -> Result<(), Refusal> {
        let has_more = self.conversations.has_more();
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    /// What a person typed to find some of them, by their names and those of their contexts. The service finds them, a moment
    /// after they stop typing; the list is as it was until then.
    pub fn chats_typed(&self) -> &str {
        self.conversations.typed()
    }

    /// The context whose chats, and those of all beneath it, they are looked for in, or `None` for all.
    pub fn chats_within(&self) -> Option<&Subject> {
        self.conversations.within()
    }

    /// Whether the list is of what a person looks for, and that is some of them.
    pub fn chats_are_narrowed(&self) -> bool {
        self.conversations.is_narrowed()
    }

    /// Why the list isn't of what a person looks for: there is too much of that, the service can't find any, or the context that
    /// they chose is gone.
    pub fn chats_trouble(&self) -> Option<String> {
        self.chats_unsought().or_else(|| {
            let Unsought::Gone(name) = self.conversations.trouble()? else {
                return None;
            };
            Some(format!(
                "The context {name} is gone. Now all contexts are looked through."
            ))
        })
    }

    /// Why what was typed isn't what the list is read by.
    pub(crate) fn chats_unsought(&self) -> Option<String> {
        if let Some(why) = self.conversations.unread() {
            return Some(why.to_string());
        }
        let is_wanted = !self.chats_typed().trim().is_empty() || self.chats_within().is_some();
        match self.conversations.trouble()? {
            Unsought::Lacks(why) if is_wanted => Some(format!("{why} All chats show.")),
            _ => None,
        }
    }

    /// Tells why, where it is another reason than `before`.
    fn tell_unsought(&mut self, before: Option<&String>) {
        let why = self.chats_trouble();
        if let Some(why) = why.filter(|it| before != Some(it)) {
            self.tell(why);
        }
    }

    pub(crate) fn check_find_chats(&self) -> Result<(), Refusal> {
        let is_there = self.conversations.follows();
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn find_chats(&mut self, text: String) {
        let before = self.chats_trouble();
        if self.conversations.write(text) {
            // What the read before owes is in this one.
            self.drop_pins();
            self.read_calmly(Topic::Conversations);
        }
        self.tell_unsought(before.as_ref());
    }

    pub(super) fn begin_look_within(&mut self) {
        let chosen = self.conversations.within().cloned();
        let to = match chosen {
            Some(chosen) => Picker::on(chosen, self.tree.clone(), None),
            None => Picker::on(self.subject(ContextId::ROOT), self.tree.clone(), None),
        };
        self.ask(Dialog::LookWithin { to });
    }

    pub(super) fn check_look_within(&self, context: Option<ContextId>) -> Result<(), Refusal> {
        self.check_find_chats()?;
        let is_there = match context {
            None => self.chats_within().is_some(),
            Some(id) => match self.dialog() {
                Some(Dialog::LookWithin { to }) => to.has(id),
                _ => false,
            },
        };
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    /// It takes the names from the dialog's tree, in which the context was chosen.
    pub(super) fn look_within(&mut self, context: Option<ContextId>) {
        let named = context.map(|id| {
            let names = match self.dialog() {
                Some(Dialog::LookWithin { to }) => to.tree().names(id),
                _ => None,
            };
            Subject {
                id,
                names: names.unwrap_or_default(),
            }
        });
        if context.is_some() {
            self.close();
        }
        self.conversations.look_within(named);
    }

    pub(super) fn take_conversations(
        &mut self,
        page: &PageRequest,
        read: Result<Page<Entry<Conversation, SessionId>>, Error>,
    ) {
        let before = self.chats_trouble();
        let found = self.conversations.settle(page, read);
        self.tell_unsought(before.as_ref());
        if let Some(count) = found {
            self.tell(match count {
                0 => "No chat was found.".to_owned(),
                1 => "One chat was found.".to_owned(),
                count => format!("{count} chats were found."),
            });
        }
    }

    /// The list, where what happened to a session is worth reading it again for.
    pub(super) fn topic_of_conversations(&self) -> Option<Topic> {
        let follows = self.conversations.follows();
        follows.then_some(Topic::Conversations)
    }
}
