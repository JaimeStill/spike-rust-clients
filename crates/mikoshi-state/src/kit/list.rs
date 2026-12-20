//! A list read a page at a time that grows as a person asks for more.

use std::num::NonZeroU16;

use native_sdk::error::Error as ServiceError;
use native_sdk::page::{At, Page, PageRequest};

/// The entries read so far, and what follows them.
#[derive(Debug, Clone, PartialEq)]
pub struct Growing<T, E> {
    entries: Vec<T>,
    rest: Rest<E>,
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

impl<T, E: From<ServiceError>> Growing<T, E> {
    /// A list whose first page is being read.
    pub fn reading() -> Self {
        Self {
            entries: Vec::new(),
            rest: Rest::Reading(PageRequest::default()),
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

    /// Reads it again from the start with `page`. What it holds shows until that comes.
    pub fn restart(&mut self, page: PageRequest) {
        self.rest = Rest::Reading(page);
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
                if page.at == At::First {
                    self.entries.clear();
                }
                self.entries.extend(read.items);
            }
            Err(error) => self.rest = Rest::Failed(page.clone(), error),
        }
    }
}
