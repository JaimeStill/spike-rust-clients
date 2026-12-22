//! Lists read a page at a time, by cursor: [`Pages`] holds its client, and asks for each page by the plain data
//! [`native_core::page`] defines.

use std::marker::PhantomData;

use native_core::error::Error;
use native_core::page::{Page, PageRequest};
use serde::de::DeserializeOwned;

use crate::client::Client;

/// A list being read forward, one page at each call. It holds its client, so it is no part of a
/// command or of a view's state. Those hold a [`PageRequest`].
#[derive(Debug)]
pub struct Pages<T> {
    client: Client,
    path: Vec<String>,
    query: Vec<(String, String)>,
    next: Option<PageRequest>,
    items: PhantomData<fn() -> T>,
}

impl<T: DeserializeOwned> Pages<T> {
    pub(crate) fn new(client: Client, path: &[&str], query: &[(&str, &str)]) -> Self {
        Self {
            client,
            path: path.iter().map(|&segment| segment.to_owned()).collect(),
            query: query
                .iter()
                .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            next: Some(PageRequest::default()),
            items: PhantomData,
        }
    }

    /// Reads the next page, or returns `None` after the last. A page that fails, or is cancelled, is
    /// the one the next call reads.
    pub async fn next(&mut self) -> Result<Option<Page<T>>, Error> {
        let Some(request) = &self.next else {
            return Ok(None);
        };
        let path: Vec<&str> = self.path.iter().map(String::as_str).collect();
        let query: Vec<(&str, &str)> = self
            .query
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let page = self.client.page(&path, &query, request).await?;
        self.next = request.following(&page)?;
        Ok(Some(page))
    }
}
