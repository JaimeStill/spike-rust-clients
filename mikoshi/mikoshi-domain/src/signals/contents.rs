//! Which file each content is.
//!
//! A content's name is, in this order: that of the first item that was seen to be made over it, what the items read
//! found, and what a job of it was queued as.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use super::signal::{JobId, Signal};
use super::waterfall::Bar;
use crate::digest::Sha256;
use crate::id::ItemId;
use crate::time::Timestamp;

/// How many of the items that were seen to be made are kept.
pub const KEPT_ITEMS: usize = 5_000;

/// The contents of the jobs and of the items that are kept.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Contents {
    items: HashMap<ItemId, Made>,
    /// The same, the oldest first.
    order: VecDeque<ItemId>,
    each: BTreeMap<Sha256, Content>,
    /// Those a job has, that nothing names, and that nobody has looked for, in the order they came: what is being asked for
    /// keeps its place.
    unnamed: Vec<Sha256>,
}

/// An item that was seen to be made.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Made {
    name: Option<String>,
    content: Option<Sha256>,
    /// From when it was made until that was heard, where the event has a time.
    pub(super) bar: Option<Bar>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Content {
    /// The first item seen to be made over it, which it keeps when the items let go of that.
    first: Option<(ItemId, Made)>,
    /// What the items read found, once that was asked.
    found: Option<Option<String>>,
    queued: Option<String>,
    jobs: BTreeSet<JobId>,
}

impl Content {
    fn name(&self) -> Option<&str> {
        let first = self
            .first
            .as_ref()
            .and_then(|(_, made)| made.name.as_deref());
        let found = || self.found.as_ref()?.as_deref();
        first.or_else(found).or(self.queued.as_deref())
    }
}

impl Contents {
    /// Takes an item that was made, and gives its content where it is the first over that.
    pub(super) fn make(
        &mut self,
        item: ItemId,
        signal: &Signal,
        at: Timestamp,
    ) -> Option<(Sha256, Made)> {
        let made = Made {
            name: signal.made_name.clone(),
            content: signal.content,
            bar: signal.time.map(|time| Bar::closed(time, at.max(time))),
        };
        if self.items.insert(item, made.clone()).is_none() {
            self.order.push_back(item);
        }
        while self.order.len() > KEPT_ITEMS {
            self.let_go_of_oldest();
        }
        let sha256 = signal.content?;
        let content = self.each.entry(sha256).or_default();
        if content.first.is_some() {
            return None;
        }
        content.first = Some((item, made.clone()));
        self.review(sha256);
        Some((sha256, made))
    }

    fn let_go_of_oldest(&mut self) {
        let oldest = self.order.pop_front();
        let made = oldest.and_then(|item| self.items.remove(&item));
        if let Some(content) = made.and_then(|made| made.content) {
            self.drop_unused(content);
        }
    }

    /// Has `job` be of `content`, queued under this name, and gives the first item over that where one was seen.
    pub(super) fn belong(
        &mut self,
        sha256: Sha256,
        job: &JobId,
        queued: Option<String>,
    ) -> Option<Made> {
        let content = self.each.entry(sha256).or_default();
        content.jobs.insert(job.clone());
        content.queued = content.queued.take().or(queued);
        let first = content.first.as_ref().map(|(_, made)| made.clone());
        self.review(sha256);
        first
    }

    /// Has `job` be of it no more, since it was let go of.
    pub(super) fn leave(&mut self, sha256: Sha256, job: &JobId) {
        if let Some(content) = self.each.get_mut(&sha256) {
            content.jobs.remove(job);
        }
        self.drop_unused(sha256);
        self.review(sha256);
    }

    /// Forgets a content that no job and no kept item is of.
    fn drop_unused(&mut self, sha256: Sha256) {
        let is_used = self.each.get(&sha256).is_some_and(|content| {
            let first = content.first.as_ref();
            !content.jobs.is_empty() || first.is_some_and(|(item, _)| self.items.contains_key(item))
        });
        if !is_used {
            self.each.remove(&sha256);
        }
    }

    /// Takes what was found of one. Without a job nobody asks for its name any more.
    pub(super) fn find(&mut self, sha256: Sha256, name: Option<String>) {
        if let Some(content) = self.each.get_mut(&sha256) {
            content.found = Some(name);
        }
        self.review(sha256);
    }

    pub(super) fn look_again(&mut self) {
        let unfound = self.each.iter_mut();
        let unfound = unfound.filter(|(_, content)| content.found == Some(None));
        let unfound: Vec<Sha256> = unfound
            .map(|(sha256, content)| {
                content.found = None;
                *sha256
            })
            .collect();
        for sha256 in unfound {
            self.review(sha256);
        }
    }

    fn review(&mut self, sha256: Sha256) {
        let is_unnamed = self.each.get(&sha256).is_some_and(|content| {
            !content.jobs.is_empty() && content.name().is_none() && content.found.is_none()
        });
        let place = self.unnamed.iter().position(|it| *it == sha256);
        match (place, is_unnamed) {
            (None, true) => self.unnamed.push(sha256),
            (Some(place), false) => _ = self.unnamed.remove(place),
            _ => {}
        }
    }

    pub(super) fn unnamed(&self) -> impl Iterator<Item = Sha256> {
        self.unnamed.iter().copied()
    }

    pub(super) fn name(&self, sha256: Sha256) -> Option<&str> {
        self.each.get(&sha256)?.name()
    }

    pub(super) fn item_name(&self, item: ItemId) -> Option<&str> {
        self.items.get(&item)?.name.as_deref()
    }

    pub(super) fn jobs_of(&self, sha256: Sha256) -> Vec<JobId> {
        let content = self.each.get(&sha256);
        let jobs = content.into_iter().flat_map(|content| &content.jobs);
        jobs.cloned().collect()
    }

    /// When `item` was made, where that was seen and it is over `content`.
    pub(super) fn made(&self, item: ItemId, content: Sha256) -> Option<Timestamp> {
        let first = self.each.get(&content)?.first.as_ref();
        let first = first.filter(|(id, _)| *id == item).map(|(_, made)| made);
        let made = first.or_else(|| self.items.get(&item))?;
        let is_over = made.content == Some(content);
        made.bar.filter(|_| is_over).map(|bar| bar.from)
    }
}
