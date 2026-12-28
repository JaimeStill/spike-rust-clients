//! The list of every context's chats: showing it, and reading on in it. What makes it old is in [`super::fresh`].

use super::State;
use super::fresh::Topic;
use crate::command::Refusal;
use crate::conversations::List;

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

    /// The list, where what happened to a session is worth reading it again for.
    pub(super) fn topic_of_conversations(&self) -> Option<Topic> {
        let follows = self.conversations.follows();
        follows.then_some(Topic::Conversations)
    }
}
