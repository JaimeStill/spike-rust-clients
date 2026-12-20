//! Lists read a page at a time, each page naming the cursor the next one starts after.

use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::client::Client;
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

/// A list being read forward, one page at each call.
#[derive(Debug)]
pub struct Pages<T> {
    client: Client,
    path: Vec<String>,
    query: Vec<(String, String)>,
    position: Position,
    items: PhantomData<fn() -> T>,
}

#[derive(Debug)]
enum Position {
    Start,
    After(String),
    End,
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
            position: Position::Start,
            items: PhantomData,
        }
    }

    /// Reads the next page, or returns `None` after the last. A page that fails, or is cancelled, is
    /// the one the next call reads.
    pub async fn next(&mut self) -> Result<Option<Page<T>>, Error> {
        let after = match &self.position {
            Position::Start => None,
            Position::After(cursor) => Some(cursor.as_str()),
            Position::End => return Ok(None),
        };
        let path: Vec<&str> = self.path.iter().map(String::as_str).collect();
        let query: Vec<(&str, &str)> = self
            .query
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .chain(after.map(|cursor| ("cursor", cursor)))
            .collect();
        let page: Page<T> = self.client.get(&path, &query).await?;
        let position = match (&page.next, page.more) {
            (_, false) => Position::End,
            (Some(next), true) if Some(next.as_str()) != after => Position::After(next.clone()),
            (next, true) => {
                return Err(Error::Decode {
                    status: 200,
                    detail: match next {
                        Some(_) => "the page names its own cursor as the next",
                        None => "the list goes on, and the page names no cursor",
                    }
                    .to_owned(),
                });
            }
        };
        self.position = position;
        Ok(Some(page))
    }
}
