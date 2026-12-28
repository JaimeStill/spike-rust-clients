//! The list of every context's chats, the same controls wherever it stands: in the side pane beside a chat, or as a view.

use mikoshi_domain::chat::Session;
use mikoshi_domain::id::SessionId;
use mikoshi_domain::time::Timestamp;
use native_core::page::At;

use super::Control;
use crate::area::Area;
use crate::command::{Command, Refusal};
use crate::handed;
use crate::kit::controls::Kind;
use crate::kit::list::Rest;
use crate::location::Location;
use crate::state::State;

/// What reads more of them, and why it can't while that is under way.
const MORE: &str = "More chats";
const READING: &str = "More chats are being read.";

/// A control of the list, whatever it is called where that stands.
#[derive(Debug, Clone, Copy)]
pub(super) enum OfChats {
    New,
    One(SessionId),
    More,
}

/// What a row of the list says of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// What it is called, or when it began where nothing names it.
    pub name: String,
    /// The path of its context.
    pub place: String,
    /// When something last happened in it.
    pub active: Timestamp,
    /// Whether a call in it waits for a person's decision.
    pub waits: bool,
}

impl State {
    pub(super) fn area_control(&self, area: Area) -> Control {
        self.link(area.name(), self.way_to(area))
    }

    /// The controls of the list, in order, by what each is called where it stands.
    pub(super) fn chats_controls<T>(
        &self,
        new: T,
        one: impl Fn(SessionId) -> T,
        more: T,
    ) -> Vec<T> {
        let list = self.conversations().into_iter();
        let entries = list.flat_map(|list| list.entries()).flatten();
        let ids = entries.map(|it| one(it.session.id));
        std::iter::once(new).chain(ids).chain([more]).collect()
    }

    pub(super) fn chats_control(&self, control: OfChats) -> Option<Control> {
        Some(match control {
            OfChats::New => self.link("New chat", Location::Sessions(self.selected())),
            OfChats::One(id) => {
                let list = self.conversations()?;
                let mut entries = list.entries().iter().flatten();
                let session = &entries.find(|it| it.session.id == id)?.session;
                let to = Location::Session {
                    context: session.context,
                    session: id,
                    agent: None,
                };
                self.link(self.chat_listed(id)?.name, to)
            }
            OfChats::More => match self.conversations()?.rest() {
                Rest::More(_) => self.button(MORE, Command::ReadMoreConversations),
                Rest::Failed(_, error) => self.button(
                    format!("Try again. {error}"),
                    Command::ReadMoreConversations,
                ),
                // It stays while the next page is read, and so does the focus on it.
                Rest::Reading(page) if page.at != At::First => Control {
                    label: MORE.to_owned(),
                    kind: Kind::Button(Err(Refusal::Unfinished(READING.to_owned()))),
                },
                Rest::Reading(_) | Rest::End => return None,
            },
        })
    }

    /// What a chat is called where each has its name: that, or by the day it was made, where it has none.
    pub(super) fn called_chat(&self, session: &Session) -> String {
        let name = session.name.as_deref().map(handed::shown);
        name.unwrap_or_else(|| {
            let made = session.created.local(self.zone());
            format!("Chat of {}", made.date_in_words())
        })
    }

    /// What the list says of one of its chats.
    pub fn chat_listed(&self, id: SessionId) -> Option<Listed> {
        let list = self.conversations()?;
        let mut entries = list.entries().iter().flatten();
        let own = entries.find(|it| it.session.id == id)?;
        let session = &own.session;
        // The root's own name says nothing, but where it is all there is.
        let below = if own.path.len() > 1 { 1 } else { 0 };
        let place = own.path.iter().skip(below);
        let place: Vec<_> = place.map(|it| handed::shown(&it.name)).collect();
        Some(Listed {
            name: self.called_chat(session),
            place: place.join("/"),
            active: session.active,
            waits: own.needs_decision,
        })
    }
}
