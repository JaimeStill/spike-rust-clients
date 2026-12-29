//! A session as the list of every context's sessions has it.

use std::ops::Range;

use serde::Deserialize;

use super::session::Session;
use crate::entry::Listed;
use crate::error::Error;
use crate::id::{ContextId, SessionId};
use crate::phrase::Phrase;

/// A session among those of every context, with where it is and whether it waits for a person.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Conversation {
    /// The session.
    #[serde(flatten)]
    pub session: Session,
    /// The way down to its context, from the root to that itself.
    pub path: Vec<Place>,
    /// Whether a call waits for a person's decision, its own or one of a sub-agent's.
    pub needs_decision: bool,
}

/// A context on the way to a session.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Place {
    /// Its id.
    pub id: ContextId,
    /// What it is called.
    pub name: String,
}

/// Which of every context's sessions are looked for: those of a context and of all beneath it, whose name, with the names of
/// their contexts, has every word, whatever its case. Part of a word is enough.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Sought {
    words: String,
    context: Option<ContextId>,
}

impl Sought {
    /// As many characters as the service takes.
    pub const MOST: usize = 200;

    /// By the words of `text`, where it has any, and in `context`, or in all. A character that can't be seen stands between
    /// two words, as a space does.
    pub fn new(text: &str, context: Option<ContextId>) -> Result<Self, Error> {
        let words = text.split(|it: char| it.is_whitespace() || it.is_control());
        let words: Vec<_> = words.filter(|it| !it.is_empty()).collect();
        let words = words.join(" ");
        if words.chars().count() > Self::MOST {
            let why = format!("a chat is looked for by {} characters at most", Self::MOST);
            return Err(Error::Invalid(why));
        }
        // Every context is beneath the root.
        let context = context.filter(|it| *it != ContextId::ROOT);
        Ok(Self { words, context })
    }

    /// The words that what was said can be found by. A character alone is in nearly everything.
    fn long_words(&self) -> impl Iterator<Item = &str> {
        let words = self.words.split(' ');
        words.filter(|it| it.chars().nth(1).is_some())
    }

    /// Whether what was [said](super::Said) can be looked for by them.
    pub fn finds_said(&self) -> bool {
        self.long_words().next().is_some()
    }

    /// Every place in `text` where one of the words stands that what was said is found by, in bytes, from the first on, and
    /// none within or beside another.
    pub fn places_in(&self, text: &str) -> Vec<Range<usize>> {
        let words = self.long_words();
        let mut places: Vec<_> = words
            .flat_map(|it| Phrase::of(it).places_in(text))
            .collect();
        places.sort_by_key(|it| it.start);
        places.dedup_by(|next, last| {
            let is_one = next.start <= last.end;
            if is_one {
                last.end = last.end.max(next.end);
            }
            is_one
        });
        places
    }

    /// Whether every session is.
    pub fn is_all(&self) -> bool {
        self.words.is_empty() && self.context.is_none()
    }

    /// The words, a space between two.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// The context, where they aren't looked for in all.
    pub fn context(&self) -> Option<ContextId> {
        self.context
    }
}

impl Listed for Conversation {
    type Id = SessionId;
}
