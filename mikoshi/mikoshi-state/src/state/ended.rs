//! How the last download of each item ended, which is what the place where it was asked for says, and what the notice of
//! one that failed is made of.

use mikoshi_domain::id::ItemId;

use super::{Saving, State};
use crate::command::NoticeKey;
use crate::doubt::Doubts;
use crate::kit::notices::{Notice, Notices};
use crate::location::Location;

/// How many downloads that ended are remembered.
const LIMIT: usize = 50;

/// How a download ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum How {
    /// As the person meant: it is saved, or they stopped it.
    Done,
    /// It failed, and whether the person has dismissed the notice that says so.
    Failed { is_seen: bool },
}

#[derive(Debug, Clone, PartialEq)]
struct End {
    key: NoticeKey,
    how: How,
    /// What is said of it, and the item.
    said: Notice<Location>,
}

impl End {
    fn is_notice(&self) -> bool {
        self.how == How::Failed { is_seen: false }
    }
}

/// The last download of each item that ended, the oldest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Ended {
    held: Vec<End>,
    /// How often the notices made of them have changed.
    version: u64,
}

impl Ended {
    pub(super) fn set(&mut self, item: ItemId, how: How, said: Notice<Location>) {
        self.forget(item);
        let key = NoticeKey::Save(item);
        if self.held.len() >= LIMIT {
            // One of those before it, and one that still has a notice last.
            let oldest = self.held.iter().position(|it| !it.is_notice());
            let gone = self.held.remove(oldest.unwrap_or(0));
            self.version += u64::from(gone.is_notice());
        }
        self.held.push(End { key, how, said });
        self.version += u64::from(how != How::Done);
    }

    /// Another download of it begins.
    pub(super) fn forget(&mut self, item: ItemId) {
        let is_it = |it: &End| it.key == NoticeKey::Save(item);
        let had_notice = self.notices().any(is_it);
        self.version += u64::from(had_notice);
        self.held.retain(|it| !is_it(it));
    }

    /// The person has dismissed its notice. What is said where it was asked for stays.
    fn see(&mut self, key: &NoticeKey) {
        for end in self.held.iter_mut().filter(|it| it.key == *key) {
            self.version += u64::from(end.is_notice());
            if let How::Failed { is_seen } = &mut end.how {
                *is_seen = true;
            }
        }
    }

    pub(super) fn of(&self, item: ItemId) -> Option<Saving> {
        let mut held = self.held.iter();
        let end = held.find(|it| it.key == NoticeKey::Save(item))?;
        let said = end.said.text.clone();
        Some(match end.how {
            How::Done => Saving::Done(said),
            How::Failed { .. } => Saving::Failed(said),
        })
    }

    fn notices(&self) -> impl Iterator<Item = &End> {
        self.held.iter().filter(|it| it.is_notice())
    }
}

/// Every notice there is: those that are kept as such, and after them those of the changes in doubt and of the downloads
/// that failed.
#[derive(Debug, Clone, Copy)]
pub struct AllNotices<'a> {
    own: &'a Notices<NoticeKey, Location>,
    doubts: &'a Doubts,
    ended: &'a Ended,
}

impl<'a> AllNotices<'a> {
    /// Each with its key.
    pub fn iter(self) -> impl Iterator<Item = (&'a NoticeKey, &'a Notice<Location>)> {
        let ended = self.ended.notices().map(|it| (&it.key, &it.said));
        self.own.iter().chain(self.doubts.notices()).chain(ended)
    }

    /// The one under `key`.
    pub fn get(self, key: &NoticeKey) -> Option<&'a Notice<Location>> {
        let mut all = self.iter();
        all.find(|(own, _)| *own == key).map(|(_, notice)| notice)
    }

    /// How many there are.
    pub fn len(self) -> usize {
        self.iter().count()
    }

    /// Whether there are none.
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// How often they have changed, which a list that shows them makes anew each time, as the web does.
    pub fn version(self) -> u64 {
        self.own.version() + self.doubts.version() + self.ended.version
    }
}

impl State {
    /// The notices.
    pub fn notices(&self) -> AllNotices<'_> {
        AllNotices {
            own: &self.notices,
            doubts: &self.doubts,
            ended: &self.saved,
        }
    }

    /// Takes a notice away; the list stays open.
    pub(super) fn dismiss(&mut self, key: &NoticeKey) {
        self.notices.clear(key);
        if let NoticeKey::Unsent(session, agent) = key {
            self.drafts.dismiss(*session, *agent);
        }
        self.dismiss_stopped(key);
        self.doubts.dismiss(key);
        self.dismiss_decisions(key);
        self.saved.see(key);
    }
}
