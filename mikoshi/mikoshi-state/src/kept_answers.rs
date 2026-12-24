//! What the answers of sessions were saved as, and the names a person writes to save them under.
//!
//! Neither can be read again from a [`Chat`](crate::chat::Chat): the service says of no turn that it was saved, and makes
//! another analysis each time it is asked. So they are held apart from the chat, which is let go of a few steps after it was
//! left, and by session, for as long as the client runs.

use mikoshi_domain::id::{ItemId, SessionId};

/// How many answers something is known of at most. The one that was written or saved longest ago is forgotten for the next,
/// and could be saved again then.
const MOST: usize = 1_000;

/// What the answer of a turn was saved as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedAnswer {
    /// The turn.
    pub seq: u32,
    /// The analysis.
    pub item: ItemId,
    /// Its name.
    pub name: String,
}

/// What is known of one answer.
#[derive(Debug, Clone, PartialEq)]
enum Known {
    /// It is to be saved under this name, as far as that is written.
    Named(String),
    Saved(SavedAnswer),
}

/// What is known of each answer that a person began to save, the latest last.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct KeptAnswers {
    held: Vec<((SessionId, u32), Known)>,
}

impl KeptAnswers {
    fn of(&self, session: SessionId, seq: u32) -> Option<&Known> {
        let own = self.held.iter().find(|(of, _)| *of == (session, seq));
        own.map(|(_, known)| known)
    }

    /// Puts what is known of an answer in the place of what was, or takes that away.
    fn put(&mut self, session: SessionId, seq: u32, known: Option<Known>) {
        self.held.retain(|(of, _)| *of != (session, seq));
        self.held.extend(known.map(|known| ((session, seq), known)));
        if self.held.len() > MOST {
            self.held.remove(0);
        }
    }

    /// The name that is written for it, or nothing.
    pub(crate) fn name(&self, session: SessionId, seq: u32) -> &str {
        match self.of(session, seq) {
            Some(Known::Named(name)) => name,
            _ => "",
        }
    }

    /// Writes the name of one that isn't saved.
    pub(crate) fn write(&mut self, session: SessionId, seq: u32, name: String) {
        if self.saved_as(session, seq).is_none() {
            let named = (!name.is_empty()).then_some(Known::Named(name));
            self.put(session, seq, named);
        }
    }

    pub(crate) fn saved_as(&self, session: SessionId, seq: u32) -> Option<&SavedAnswer> {
        match self.of(session, seq) {
            Some(Known::Saved(saved)) => Some(saved),
            _ => None,
        }
    }

    /// What the answers of a session were saved as.
    pub(crate) fn saved_of(&self, session: SessionId) -> impl Iterator<Item = &SavedAnswer> {
        let own = self.held.iter().filter(move |((of, _), _)| *of == session);
        own.filter_map(|(_, known)| match known {
            Known::Saved(saved) => Some(saved),
            Known::Named(_) => None,
        })
    }

    pub(crate) fn save(&mut self, session: SessionId, saved: SavedAnswer) {
        self.put(session, saved.seq, Some(Known::Saved(saved)));
    }

    /// Forgets what was saved as an item that is gone, so that it can be saved again.
    pub(crate) fn forget(&mut self, item: ItemId) {
        let is_it = |known: &Known| matches!(known, Known::Saved(saved) if saved.item == item);
        self.held.retain(|(_, known)| !is_it(known));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test fails where one does")]

    use super::*;

    fn session() -> SessionId {
        "0198f1c2-0000-7000-8000-000000000001".parse().unwrap()
    }

    #[test]
    fn the_oldest_is_forgotten_for_one_more_than_the_limit() {
        let mut kept = KeptAnswers::default();
        for seq in 1..=1_000 {
            kept.write(session(), seq, format!("n{seq}"));
        }
        // It is the latest now.
        kept.write(session(), 1, "again".to_owned());
        assert_eq!(kept.name(session(), 2), "n2");
        kept.write(session(), 1_001, "one more".to_owned());
        assert_eq!(kept.name(session(), 2), "");
        assert_eq!(kept.name(session(), 1), "again");
        assert_eq!(kept.held.len(), 1_000);
        kept.write(session(), 1, String::new());
        assert_eq!(kept.held.len(), 999, "nothing written holds nothing");
    }
}
