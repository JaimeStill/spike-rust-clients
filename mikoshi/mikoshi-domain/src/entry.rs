//! The entries of a list, each read on its own.

use std::fmt;

use native_core::page::Page;
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use crate::error::sentence;

/// One entry of a list. One that can't be read keeps its place, so that it costs its own row and not
/// the list.
pub type Entry<T, Id> = Result<T, Unreadable<Id>>;

/// An entry that breaks a promise of the service's, such as one with a member missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable<Id> {
    /// What names it, if that much could be read.
    pub id: Option<Id>,
    /// What is wrong with it.
    pub reason: String,
}

/// A whole sentence, with what is wrong: its own place in the list is the one where someone looks for that.
impl<Id: fmt::Display> fmt::Display for Unreadable<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = &self.reason;
        f.write_str(&sentence(&match &self.id {
            Some(id) => format!("Can't read {id}: {reason}"),
            None => format!("Can't read an entry: {reason}"),
        }))
    }
}

impl<Id: fmt::Debug + fmt::Display> std::error::Error for Unreadable<Id> {}

pub(crate) trait Listed: DeserializeOwned {
    type Id: DeserializeOwned;
    const ID: &'static str = "id";

    /// What names an entry that can't be read, by the members it has.
    fn id_of(mut members: Map<String, Value>) -> Option<Self::Id> {
        serde_json::from_value(members.remove(Self::ID)?).ok()
    }
}

pub(crate) struct Row<T: Listed>(Entry<T, T::Id>);

impl<'de, T: Listed> Deserialize<'de> for Row<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = Box::<RawValue>::deserialize(deserializer)?;
        Ok(Self(serde_json::from_str(json.get()).map_err(|error| {
            let members: Option<Map<String, Value>> = serde_json::from_str(json.get()).ok();
            Unreadable {
                id: members.and_then(T::id_of),
                reason: error.to_string(),
            }
        })))
    }
}

pub(crate) fn rows<'de, T: Listed, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Entry<T, T::Id>>, D::Error> {
    let rows = Vec::<Row<T>>::deserialize(deserializer).map_err(D::Error::custom)?;
    Ok(rows.into_iter().map(|row| row.0).collect())
}

pub(crate) fn entries<T: Listed>(page: Page<Row<T>>) -> Page<Entry<T, T::Id>> {
    Page {
        items: page.items.into_iter().map(|row| row.0).collect(),
        size: page.size,
        more: page.more,
        next: page.next,
        page: page.page,
        total: page.total,
    }
}
