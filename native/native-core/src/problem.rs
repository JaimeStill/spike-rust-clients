//! The problem document a service refuses a request with, RFC 9457's `application/problem+json`.

use std::fmt;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// A service's refusal of a request.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Problem {
    /// The URI that names the kind of problem, `about:blank` when the status says it all.
    #[serde(rename = "type", default = "blank")]
    pub kind: String,
    /// The HTTP status the service answered with.
    pub status: u16,
    /// The kind of problem in words, the same for every occurrence of it.
    pub title: String,
    /// What went wrong this time, when the service says.
    #[serde(default)]
    pub detail: Option<String>,
    /// For how many seconds the service asks to be left alone, by the answer's `Retry-After` and not by the document. A longer
    /// time than this holds is the longest it holds.
    #[serde(skip)]
    pub retry_after: Option<u16>,
    #[serde(flatten)]
    members: Map<String, Value>,
}

fn blank() -> String {
    "about:blank".to_owned()
}

impl Problem {
    /// The member `name` that this kind of problem adds to the standard ones, or `None` when it is
    /// absent or isn't a `T`.
    pub fn member<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        T::deserialize(self.members.get(name)?).ok()
    }

    /// The problem a refusal with `status` and `body` is. The status always comes from the answer
    /// itself, and a body that isn't a problem document leaves the status alone to say what is wrong.
    pub fn from_answer(status: u16, reason: &str, media_type: &str, body: &[u8]) -> Self {
        let title = if reason.is_empty() {
            format!("HTTP {status}")
        } else {
            reason.to_owned()
        };
        if media_type == "application/problem+json"
            && let Ok(mut members) = serde_json::from_slice::<Map<String, Value>>(body)
        {
            members.insert("status".to_owned(), status.into());
            if !members.get("title").is_some_and(Value::is_string) {
                members.insert("title".to_owned(), title.clone().into());
            }
            if let Ok(problem) = serde_json::from_value(Value::Object(members)) {
                return problem;
            }
        }
        Self {
            kind: blank(),
            status,
            title,
            detail: None,
            retry_after: None,
            members: Map::new(),
        }
    }
}

impl Problem {
    /// Whether nothing but the status says what is wrong: no problem document came, as from what stands before a service.
    pub fn is_bare(&self) -> bool {
        self.kind == blank() && self.detail.is_none() && self.members.is_empty()
    }
}

/// As the web client says it: the kind of problem, and then what went wrong this time, where the service says.
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.title)?;
        match self.detail.as_deref().filter(|it| !it.is_empty()) {
            Some(detail) => write!(f, ": {detail}"),
            None => Ok(()),
        }
    }
}
