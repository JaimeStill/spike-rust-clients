//! Moments in time, as Mikoshi writes them.

use std::fmt;
use std::str::FromStr;
use std::time::SystemTime;

use serde::Deserialize;

use crate::error::Error;

/// A moment, read from RFC 3339 and shown as RFC 3339 in UTC. A view turns it into a [`SystemTime`] to
/// show it in local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct Timestamp(jiff::Timestamp);

impl FromStr for Timestamp {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        match text.parse() {
            Ok(moment) => Ok(Self(moment)),
            Err(_) => Err(Error::Invalid(format!(
                "{text:?} isn't a time such as 2026-01-31T09:30:00Z"
            ))),
        }
    }
}

impl TryFrom<String> for Timestamp {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl TryFrom<SystemTime> for Timestamp {
    type Error = Error;

    fn try_from(time: SystemTime) -> Result<Self, Error> {
        match time.try_into() {
            Ok(moment) => Ok(Self(moment)),
            Err(_) => Err(out_of_range()),
        }
    }
}

impl TryFrom<Timestamp> for SystemTime {
    type Error = Error;

    fn try_from(moment: Timestamp) -> Result<Self, Error> {
        match moment.0.try_into() {
            Ok(time) => Ok(time),
            Err(_) => Err(out_of_range()),
        }
    }
}

fn out_of_range() -> Error {
    Error::Invalid("the time is out of range".to_owned())
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
