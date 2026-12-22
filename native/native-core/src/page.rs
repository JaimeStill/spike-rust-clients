//! Lists read a page at a time, each page naming the cursor the next one starts after.

use std::num::{NonZeroU16, NonZeroU64};

use serde::Deserialize;

use crate::error::Error;

/// One page of a list, in the envelope go-web-sdk writes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Page<T> {
    /// The page's items, in the list's order.
    pub items: Vec<T>,
    /// The most items a page holds.
    pub size: usize,
    /// Whether the list goes on after this page.
    pub more: bool,
    /// The cursor the next page starts after. A read that has more and no cursor goes on only by page
    /// number.
    #[serde(default)]
    pub next: Option<String>,
    /// The page's number, counted from 1, when it was read by number.
    #[serde(default)]
    pub page: Option<u64>,
    /// How many items the whole list holds, when the read counted them.
    #[serde(default)]
    pub total: Option<u64>,
}

/// Which page of a list to read, as plain data, so that a command or a saved view can hold it. The
/// default is the first, at the service's own size.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageRequest {
    /// Where the page starts.
    pub at: At,
    /// The most entries it holds. The service has a default, and a largest size it refuses to pass.
    pub size: Option<NonZeroU16>,
}

/// Where a page starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum At {
    /// At the list's first entry.
    #[default]
    First,
    /// After the page whose [`next`](Page::next) cursor this is. Nothing is skipped or repeated when
    /// the list changes meanwhile.
    After(String),
    /// At the page with this number, counted from 1.
    Number(NonZeroU64),
}

impl PageRequest {
    /// What to ask for after `page`, which answered this request, or `None` when the list ends there.
    /// A page that says the list goes on, and not how, is an error.
    pub fn following<T>(&self, page: &Page<T>) -> Result<Option<Self>, Error> {
        let stuck = |detail: &str| {
            Err(Error::Decode {
                status: 200,
                detail: detail.to_owned(),
            })
        };
        match &page.next {
            _ if !page.more => Ok(None),
            None => stuck("the list goes on, and the page names no cursor"),
            Some(next) if self.at == At::After(next.clone()) => {
                stuck("the page names its own cursor as the next")
            }
            Some(next) => Ok(Some(Self {
                at: At::After(next.clone()),
                size: self.size,
            })),
        }
    }

    /// The query parameters that ask for this page, in go-web-sdk's names.
    pub fn query(&self) -> Vec<(&'static str, String)> {
        let at = match &self.at {
            At::First => None,
            At::After(cursor) => Some(("cursor", cursor.clone())),
            At::Number(number) => Some(("page", number.to_string())),
        };
        let size = self.size.map(|size| ("size", size.to_string()));
        at.into_iter().chain(size).collect()
    }
}
