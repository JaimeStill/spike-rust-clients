//! A list read a page at a time that grows as a person asks for more.

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use native_core::error::Error as ServiceError;
use native_core::page::{At, Page, PageRequest};

/// The entries read so far, and what follows them.
#[derive(Debug, Clone, PartialEq)]
pub struct Growing<T, E> {
    entries: Vec<T>,
    rest: Rest<E>,
    /// What was read of it since it was restarted, until that takes the place of the entries.
    anew: Option<Vec<T>>,
    /// Whether that is of another list than the entries are.
    is_other: bool,
}

/// What follows the entries read so far.
#[derive(Debug, Clone, PartialEq)]
pub enum Rest<E> {
    /// More, from this page on.
    More(PageRequest),
    /// This page is being read.
    Reading(PageRequest),
    /// This page couldn't be read.
    Failed(PageRequest, E),
    /// Nothing.
    End,
}

/// The request that reads again, in one page, as many entries as are held, so that a list doesn't shrink under
/// a person. It asks for `most` at the most, which is as many as the service gives at once, and for the
/// service's own size when fewer than `usual` are held.
pub fn again(held: usize, usual: u16, most: u16) -> PageRequest {
    let size = u16::try_from(held).unwrap_or(most).min(most);
    PageRequest {
        at: At::First,
        size: NonZeroU16::new(size).filter(|size| size.get() > usual),
    }
}

/// Adds a page to `anew`, what was read so far of a list that is read again while its `held` entries show. Gives
/// the whole once it is as long as they are, once `rest` names no next page, or once a page brought nothing, by which no
/// number of pages may make it as long. Until then it asks for the next one.
pub fn gather<T, E>(
    anew: &mut Option<Vec<T>>,
    page: Vec<T>,
    held: usize,
    rest: &mut Rest<E>,
) -> Option<Vec<T>> {
    let mut read = anew.take().unwrap_or_default();
    let brings_any = !page.is_empty();
    read.extend(page);
    if read.len() < held
        && brings_any
        && let Rest::More(next) = rest
    {
        *rest = Rest::Reading(next.clone());
        *anew = Some(read);
        return None;
    }
    Some(read)
}

impl<T, E: From<ServiceError>> Growing<T, E> {
    /// A list whose first page is being read.
    pub fn reading() -> Self {
        Self {
            entries: Vec::new(),
            rest: Rest::Reading(PageRequest::default()),
            anew: None,
            is_other: false,
        }
    }

    /// The entries read so far.
    pub fn entries(&self) -> &[T] {
        &self.entries
    }

    /// What follows them.
    pub fn rest(&self) -> &Rest<E> {
        &self.rest
    }

    /// The page being read.
    pub fn awaited(&self) -> Option<&PageRequest> {
        match &self.rest {
            Rest::Reading(page) => Some(page),
            _ => None,
        }
    }

    /// Whether [`read_on`](Self::read_on) has something to read.
    pub fn has_more(&self) -> bool {
        matches!(self.rest, Rest::More(_) | Rest::Failed(..))
    }

    /// Reads the next page, or the one that failed again.
    pub fn read_on(&mut self) {
        if let Rest::More(page) | Rest::Failed(page, _) = &self.rest {
            self.rest = Rest::Reading(page.clone());
        }
    }

    /// Reads it again from the start with `page`, and on from there until it is as long as it was. What it
    /// holds shows until then.
    pub fn restart(&mut self, page: PageRequest) {
        self.anew = Some(Vec::new());
        self.rest = Rest::Reading(page);
    }

    /// Reads another list in place of this one, from its first page, which takes the place of the entries as soon as it is
    /// read. They show until then, and no longer than that where it can't be read.
    pub fn replace(&mut self) {
        self.restart(PageRequest::default());
        self.is_other = true;
    }

    /// Whether it is read from the start again, and not on from its end.
    pub fn is_read_again(&self) -> bool {
        self.anew.is_some()
    }

    /// Whether what is read is another list than the entries are of.
    pub fn is_replaced(&self) -> bool {
        self.is_other
    }

    /// The entries read so far, to say something of one that is known by now. The next read says it again.
    pub fn entries_mut(&mut self) -> &mut [T] {
        &mut self.entries
    }

    /// Takes out the entries that are gone, before the next read says so.
    pub fn take_out(&mut self, is_gone: impl Fn(&T) -> bool) {
        self.entries.retain(|entry| !is_gone(entry));
    }

    /// Leaves out each entry whose `key` one before it has. Nothing of it can be told apart from that one, by which a person
    /// chooses it or a control is named. One without a key stays.
    pub fn keep_first<K: Ord>(&mut self, key: impl Fn(&T) -> Option<K>) {
        let mut seen = BTreeSet::new();
        self.entries
            .retain(|entry| key(entry).is_none_or(|key| seen.insert(key)));
    }

    /// Reads no further, whatever follows.
    pub fn end(&mut self) {
        if let Rest::More(_) = self.rest {
            self.rest = Rest::End;
        }
    }

    /// Takes `page`, when it is the one being read.
    pub fn settle(&mut self, page: &PageRequest, answer: Result<Page<T>, E>) {
        if self.awaited() != Some(page) {
            return;
        }
        match answer {
            Ok(read) => {
                self.rest = match page.following(&read) {
                    Ok(Some(next)) => Rest::More(next),
                    Ok(None) => Rest::End,
                    Err(error) => Rest::Failed(page.clone(), error.into()),
                };
                let is_other = std::mem::take(&mut self.is_other);
                if self.anew.is_none() {
                    self.entries.extend(read.items);
                    return;
                }
                let held = if is_other { 0 } else { self.entries.len() };
                if let Some(whole) = gather(&mut self.anew, read.items, held, &mut self.rest) {
                    self.entries = whole;
                }
            }
            Err(error) => {
                if self.is_other {
                    self.entries.clear();
                }
                self.rest = Rest::Failed(page.clone(), error);
            }
        }
    }
}
