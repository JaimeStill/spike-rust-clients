//! The problem document a service refuses a request with, RFC 9457's `application/problem+json`.

use std::fmt;

use serde::Deserialize;

/// A service's refusal of a request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Problem {
    /// The HTTP status the service answered with.
    pub status: u16,
    /// The kind of problem, the same for every occurrence of it.
    pub title: String,
    /// What went wrong this time, when the service says.
    #[serde(default)]
    pub detail: Option<String>,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.detail.as_deref().unwrap_or(&self.title))
    }
}

impl std::error::Error for Problem {}
