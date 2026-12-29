//! The areas of the client: its contexts with what is in them, and its chats. A layout may show a way to each that always
//! stands there, and what an area is chosen from beside what was chosen ([`Command::SetAreas`](crate::command::Command::SetAreas)).

use mikoshi_domain::id::ContextId;

use crate::location::Location;
use crate::view::SessionView;

/// One of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Area {
    /// The contexts, the items in them, and what searches these.
    Files,
    /// The chats of every context.
    Chats,
}

impl Area {
    /// Every one, in the order that they stand in.
    pub const ALL: [Self; 2] = [Self::Files, Self::Chats];

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Chats => "Chats",
        }
    }

    /// Where it begins, while this context is selected.
    pub(crate) fn root(self, selected: ContextId) -> Location {
        match self {
            Self::Files => Location::Context(selected),
            Self::Chats => Location::Chats,
        }
    }

    /// The one that `location` is in, or `None` of what is in neither.
    pub fn of(location: &Location) -> Option<Self> {
        match location {
            Location::Context(_) | Location::Item { .. } | Location::Search { .. } => {
                Some(Self::Files)
            }
            Location::Chats
            | Location::Sessions(_)
            | Location::NewChat(_)
            | Location::Session { .. } => Some(Self::Chats),
            Location::Signals | Location::Unknown(_) => None,
        }
    }
}

/// How a layout shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Areas {
    /// As tabs of the context that is selected: what is in it, and its chats.
    Tabs,
    /// One at a time, with a way to each that always stands there. The chats are listed beside a chat.
    OneAtATime,
    /// Both at once: the chats, or one of them, stand [beside](crate::state::State::beside) the view.
    Both,
    /// As the tabs of a list, which [stays](crate::state::State::list) while something from it is open beside it.
    List,
}

/// What shows of the area of the chats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Talk {
    /// The chats of every context.
    All,
    /// What starts one in this context.
    New(ContextId),
    /// One of this context's.
    One(ContextId, SessionView),
}

impl Talk {
    /// What `location` shows of it, or `None` where that is elsewhere.
    pub(crate) fn read(location: &Location) -> Option<Self> {
        match *location {
            Location::Chats => Some(Self::All),
            Location::Sessions(context) | Location::NewChat(context) => Some(Self::New(context)),
            Location::Session {
                context,
                session,
                agent,
            } => Some(Self::One(context, SessionView { session, agent })),
            _ => None,
        }
    }

    pub(crate) fn location(self) -> Location {
        match self {
            Self::All => Location::Chats,
            Self::New(context) => Location::Sessions(context),
            Self::One(context, SessionView { session, agent }) => Location::Session {
                context,
                session,
                agent,
            },
        }
    }

    /// The session that it shows, if it shows one.
    pub(crate) fn session(self) -> Option<SessionView> {
        match self {
            Self::One(_, view) => Some(view),
            Self::All | Self::New(_) => None,
        }
    }
}

/// Where the person was last in each area, to go back there by the way to it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Left {
    files: Option<Location>,
    chats: Option<Location>,
}

impl Left {
    pub(crate) fn note(&mut self, location: Location) {
        match Area::of(&location) {
            Some(Area::Files) => self.files = Some(location),
            Some(Area::Chats) => self.chats = Some(location),
            None => {}
        }
    }

    pub(crate) fn at(&self, area: Area) -> Option<&Location> {
        match area {
            Area::Files => self.files.as_ref(),
            Area::Chats => self.chats.as_ref(),
        }
    }

    /// Forgets what is gone, so that no way leads to it.
    pub(crate) fn forget(&mut self, is_gone: impl Fn(&Location) -> bool) {
        for own in [&mut self.files, &mut self.chats] {
            own.take_if(|it| is_gone(it));
        }
    }
}
