//! The list of every context's chats, the same controls wherever it stands: in the side pane beside a chat, or as a view.

use mikoshi_domain::id::SessionId;
use mikoshi_domain::time::Timestamp;
use native_core::page::At;

use super::{Control, InView, Offer};
use crate::area::Area;
use crate::command::{Command, Field, ListRow, Refusal, Task};
use crate::conversations::List;
use crate::handed;
use crate::kit::controls::Kind;
use crate::kit::list::Rest;
use crate::location::Location;
use crate::state::State;

/// What the list of them is called, and what leads to a new one, whose heading that is too.
pub(super) const CHATS: &str = "Chats";
pub(super) const NEW_CHAT: &str = "New chat";

/// What reads more of them, and why it can't while that is under way.
const MORE: &str = "More chats";
const READING: &str = "More chats are being read.";
/// What the field finds a chat by, which it says as long as nothing is typed in it. What was said in one it doesn't find yet.
pub const FIND_CHAT: &str = "Find by name or context";
const NOTHING_TYPED: &str = "Type a part of the name of a chat or of its context.";
const IN_ALL: &str = "Show the chats of all contexts";

/// A control of the list, whatever it is called where that stands.
#[derive(Debug, Clone, Copy)]
pub(super) enum OfChats {
    Find,
    /// Empties the field, which Escape does too, where there is such a key.
    Clear,
    New,
    Within,
    InAll,
    One(SessionId),
    More,
    /// What to do where nothing was found in the context that was chosen.
    Instead,
}

/// What each of them is where the list stands.
pub(super) struct Named<T> {
    pub find: T,
    pub clear: T,
    pub new: T,
    pub within: T,
    pub in_all: T,
    pub one: fn(SessionId) -> T,
    pub more: T,
    pub instead: T,
}

/// What each of them is in a view, whether the list is the view itself or stands beside one.
pub(super) const IN_VIEW: Named<InView> = Named {
    find: InView::FindChat,
    clear: InView::ClearChats,
    new: InView::NewChat,
    within: InView::ChatsWithin,
    in_all: InView::ChatsOfAll,
    one: InView::Session,
    more: InView::Older,
    instead: InView::LookInAll,
};

impl OfChats {
    /// The control that is `control` [in a view](IN_VIEW).
    pub(super) fn in_view(control: &InView) -> Option<Self> {
        Some(match control {
            InView::FindChat => Self::Find,
            InView::ClearChats => Self::Clear,
            InView::NewChat => Self::New,
            InView::ChatsWithin => Self::Within,
            InView::ChatsOfAll => Self::InAll,
            InView::Session(id) => Self::One(*id),
            InView::Older => Self::More,
            InView::LookInAll => Self::Instead,
            _ => return None,
        })
    }
}

/// What a row of the list says of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// What it is [called](mikoshi_domain::chat::Session::called).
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
    pub(super) fn chats_controls<T>(&self, named: Named<T>) -> Vec<T> {
        let list = self.conversations().into_iter();
        let entries = list.flat_map(|list| list.entries()).flatten();
        let ids = entries.map(|it| (named.one)(it.session.id));
        let over = [
            named.find,
            named.clear,
            named.new,
            named.within,
            named.in_all,
        ];
        let over = over.into_iter().chain(ids);
        over.chain([named.more, named.instead]).collect()
    }

    pub(super) fn chats_control(&self, control: OfChats) -> Option<Control> {
        Some(match control {
            OfChats::Find | OfChats::Within if self.check_find_chats().is_err() => return None,
            OfChats::Find => Control {
                label: FIND_CHAT.to_owned(),
                kind: Kind::Field {
                    submit: self.first_found(),
                },
            },
            OfChats::Clear if self.chats_typed().is_empty() => return None,
            OfChats::Clear => {
                let empty = Command::Write(Field::Chats, String::new());
                self.button("Clear what is looked for", empty)
            }
            OfChats::Within => {
                let within = self.chats_within().map(|it| format!("In {it}"));
                let within = within.unwrap_or_else(|| "In all contexts".to_owned());
                self.button(within, Command::Begin(Task::LookWithin))
            }
            OfChats::InAll => {
                self.chats_within()?;
                self.button(IN_ALL, Command::LookWithin(None))
            }
            OfChats::Instead => {
                self.chats_within().filter(|_| self.finds_no_chat())?;
                self.button("Look in all contexts", Command::LookWithin(None))
            }
            // Where a person looks in one context, that is the one they mean, and the new chat stands in the list beside it.
            OfChats::New => {
                let within = self.chats_within().map(|it| it.id);
                let on = within.unwrap_or_else(|| self.selected());
                self.link(NEW_CHAT, Location::Sessions(on))
            }
            OfChats::One(id) => {
                let list = self.conversations()?;
                let mut entries = list.entries().iter().flatten();
                let session = &entries.find(|it| it.session.id == id)?.session;
                let to = Location::Session {
                    context: session.context,
                    session: id,
                    agent: None,
                };
                self.list_row(
                    self.chat_listed(id)?.name,
                    ListRow::Chat(id),
                    Command::Open(to),
                )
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

    /// Whether no chat is what a person looks for, once the service has said so.
    pub fn finds_no_chat(&self) -> bool {
        let is_empty = |list: &List| list.entries().is_empty() && *list.rest() == Rest::End;
        self.chats_are_narrowed() && self.conversations().is_some_and(is_empty)
    }

    /// Enter opens the first chat that was found. While others may be, it would be one that nobody looked for.
    fn first_found(&self) -> Offer {
        let list = self.conversations().ok_or(Refusal::NotThere)?;
        if self.chats_typed().trim().is_empty() {
            return Err(Refusal::Unfinished(NOTHING_TYPED.to_owned()));
        }
        // What shows is found by something else then: all of them, or by the words before.
        if let Some(why) = self.chats_unsought() {
            return Err(Refusal::Unfinished(why));
        }
        if list.is_replaced() {
            return Err(Refusal::Unfinished("The chats are being read.".to_owned()));
        }
        let first = list.entries().iter().flatten().next();
        let session = &first.ok_or(Refusal::NotThere)?.session;
        if self.keeps_list() {
            return self.offer(Command::GoInto(ListRow::Chat(session.id)));
        }
        self.offer(Command::Open(Location::Session {
            context: session.context,
            session: session.id,
            agent: None,
        }))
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
            name: session.called(self.zone()),
            place: place.join("/"),
            active: session.active,
            waits: own.needs_decision,
        })
    }
}
