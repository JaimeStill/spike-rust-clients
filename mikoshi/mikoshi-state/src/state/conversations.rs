//! The list of every context's chats: showing it, and reading on in it. What makes it old is in [`super::fresh`].

use mikoshi_domain::chat::{Conversation, Said, SaidId};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, SessionId};
use native_core::page::{Page, PageRequest};

use super::State;
use super::fresh::Topic;
use crate::command::Refusal;
use crate::conversations::{List, Unsought};
use crate::dialog::{Dialog, Subject};
use crate::kit::list::Rest;
use crate::location::Location;
use crate::picker::Picker;
use crate::said::{Found, TurnSought};

/// What a person can do where the service gave up, or where there is nothing to look for in what was said.
const TOO_LONG: &str =
    "Looking through what was said took too long. A longer word is found sooner.";
const TOO_SHORT: &str = "What was said is looked for by a word of two characters or more.";

impl State {
    /// The chats of every context, the latest first, each once, as far as they were read. `None` until they first
    /// show, at [their own place](crate::location::Location::Chats) or [beside a chat](State::lists_chats_beside); while they
    /// don't, they are as they were.
    ///
    /// A service that is older than this client can't list them. Then what [follows](crate::kit::list::Growing::rest) says so by
    /// [`Error::Lacks`], and everything else goes on.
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
        match found {
            // What was said may be found yet.
            Some(0) if self.conversations.awaited_said().is_some() => {}
            Some(0) => self.tell("No chat was found.".to_owned()),
            Some(1) => self.tell("One chat was found.".to_owned()),
            Some(count) => self.tell(format!("{count} chats were found.")),
            None => {}
        }
    }

    /// The turns of every context's chats in which what a person looks for was said, once the service has found any or is
    /// looking: below the chats that it found by their names, and after them. As those do, they stay while others are typed, and
    /// until the names of the new words have answered. `None` where nothing is looked for in what was said.
    pub fn chats_said(&self) -> Option<&Found> {
        self.conversations.said()
    }

    /// Why what was said isn't looked through, though a person looks for something: the service can't, it gave up, or there is
    /// no word that is long enough. The chats that were found by their names stand as they are.
    pub fn chats_said_trouble(&self) -> Option<String> {
        if self.chats_typed().trim().is_empty() || self.chats_unsought().is_some() {
            return None;
        }
        if self.conversations.is_too_short() {
            return Some(TOO_SHORT.to_owned());
        }
        if let Some(lack) = self.conversations.said_lack() {
            return Some(lack.to_string());
        }
        // What was found by the words before says nothing of these.
        let found = self
            .chats_said()
            .filter(|_| self.conversations.follows_said())?;
        match found.turns().rest() {
            Rest::Failed(_, error) if error.took_too_long() => Some(TOO_LONG.to_owned()),
            _ => None,
        }
    }

    pub(super) fn check_more_said(&self) -> Result<(), Refusal> {
        let has_more = self.conversations.has_more_said();
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn take_said(
        &mut self,
        page: &PageRequest,
        read: Result<Page<Entry<Said, SaidId>>, Error>,
    ) {
        let (before, gone_before) = (self.chats_said_trouble(), self.chats_trouble());
        let is_first = self.conversations.settle_said(page, read);
        self.tell_unsought(gone_before.as_ref());
        let why = self.chats_said_trouble();
        if let Some(why) = why.filter(|it| before.as_ref() != Some(it)) {
            self.tell(why);
        }
        if !is_first {
            return;
        }
        if self.finds_no_chat() {
            self.tell("No chat was found.".to_owned());
        }
        let found = self.chats_said().map(|it| it.turns());
        let more = found.filter(|it| it.has_more()).map_or("", |_| " or more");
        match found.map_or(0, |it| it.entries().len()) {
            0 => {}
            1 => self.tell("It was said in one place.".to_owned()),
            count => self.tell(format!("It was said in {count} places{more}.")),
        }
    }

    /// The context of the chat in which this was said, where it is among what was found.
    pub(super) fn context_said(&self, turn: SaidId) -> Result<ContextId, Refusal> {
        let found = self.chats_said().ok_or(Refusal::NotThere)?;
        let mut turns = found.turns().entries().iter().flatten();
        let own = turns.find(|it| it.id == turn).ok_or(Refusal::NotThere)?;
        Ok(own.context)
    }

    /// Goes to a chat at a turn of it.
    pub(super) fn open_said(&mut self, id: SaidId) {
        let Ok(context) = self.context_said(id) else {
            return;
        };
        self.open(Location::Session {
            context,
            session: id.session,
            agent: None,
        });
        let number = self.next_turn();
        self.turn_sought = Some(TurnSought { id, number });
    }

    /// The chat went to the turn of this number. Where a person has come to one since, that is another's.
    pub(super) fn showed_turn(&mut self, number: u64) {
        self.turn_sought.take_if(|it| it.number == number);
    }

    /// The turn that the chat that shows is to show, where a person has come to it by what was said there. It is there once the
    /// chat is read, which is always read whole. Once it [did](crate::command::Command::ShowedTurn), there is none.
    pub fn turn_sought(&self) -> Option<TurnSought> {
        self.turn_sought
    }

    /// Who goes to another chat, or to a sub-agent's side of this one, is at that turn no more.
    pub(super) fn follow_turn_sought(&mut self) {
        let shown = self.session_shown().filter(|(_, it)| it.agent.is_none());
        let shown = shown.map(|(_, it)| it.session);
        self.turn_sought.take_if(|it| Some(it.id.session) != shown);
    }

    /// The list, where what happened to a session is worth reading it again for.
    pub(super) fn topic_of_conversations(&self) -> Option<Topic> {
        let follows = self.conversations.follows();
        follows.then_some(Topic::Conversations)
    }

    /// What was said that was found, where what happened to a session is worth looking for it again. It isn't for each turn: that
    /// would be a search for each.
    pub(super) fn topic_of_said(&self, session: SessionId) -> Option<Topic> {
        let may_have = self.conversations.said_may_have(session);
        may_have.then_some(Topic::Said)
    }
}
