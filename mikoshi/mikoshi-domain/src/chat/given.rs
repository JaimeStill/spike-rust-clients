//! What a call was given, as the service reads it: by which it goes to a context, and to a rule of the tool's.

use std::collections::BTreeMap;

use serde_json::value::RawValue;

use crate::legible::{self, compact, twice};
use std::sync::Arc;

/// The arguments of a call that waits, read once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Given {
    /// A key that stands twice in one object, however deep that is. The service then reads none of them.
    pub(super) twice: Option<String>,
    /// Each value by its key: a word's text, and anything else as it was written, without the space between.
    values: BTreeMap<String, String>,
    /// PROBE: all of it as a person reads it, and whether that is JSON.
    pub(super) legible: Arc<str>,
    pub(super) is_json: bool,
}

impl Given {
    pub(super) fn read(arguments: &str) -> Self {
        let read = serde_json::from_str::<BTreeMap<String, Box<RawValue>>>(arguments);
        let twice = read.as_ref().ok().and_then(|_| twice(arguments));
        let values = read.ok().filter(|_| twice.is_none()).unwrap_or_default();
        let text = |value: &RawValue| {
            let word = serde_json::from_str::<String>(value.get());
            word.unwrap_or_else(|_| compact(value.get()))
        };
        let values = values.into_iter().map(|(key, value)| (key, text(&value)));
        let json = legible::json(arguments);
        let is_empty = arguments.trim().is_empty();
        Self {
            is_json: json.is_some() || is_empty,
            legible: match json {
                Some(json) => json.into(),
                None if is_empty => "No arguments.".into(),
                None => legible::plain(arguments).into(),
            },
            twice,
            values: values.collect(),
        }
    }

    pub(super) fn value(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }
}
