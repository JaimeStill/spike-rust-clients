//! Which page of a list to read, as plain data, so that a command or a saved view can hold it.

use std::num::{NonZeroU16, NonZeroU64};

/// Which page of a list to read. The default is the first, at the service's own size.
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
    /// After the page whose [`next`](native_sdk::page::Page::next) cursor this is. Nothing is skipped
    /// or repeated when the list changes meanwhile.
    After(String),
    /// At the page with this number, counted from 1.
    Number(NonZeroU64),
}

impl PageRequest {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let at = match &self.at {
            At::First => None,
            At::After(cursor) => Some(("cursor", cursor.clone())),
            At::Number(number) => Some(("page", number.to_string())),
        };
        let size = self.size.map(|size| ("size", size.to_string()));
        at.into_iter().chain(size).collect()
    }
}

pub(crate) fn borrowed<K: AsRef<str>>(query: &[(K, String)]) -> Vec<(&str, &str)> {
    query
        .iter()
        .map(|(name, value)| (name.as_ref(), value.as_str()))
        .collect()
}
