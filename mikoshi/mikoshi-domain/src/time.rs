//! Moments in time, as Mikoshi writes them and as a person's clock shows them.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde::Deserialize;

use crate::error::Error;

/// A moment, read from RFC 3339 and shown as RFC 3339 in UTC. A view shows it as
/// [`local`](Self::local) time.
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

impl Timestamp {
    /// What a clock in `zone` shows at this moment.
    pub fn local(self, zone: &Zone) -> LocalTime {
        LocalTime(zone.0.to_datetime(self.0))
    }

    /// This moment, by the machine's clock. Only what hears something from outside asks it, and hands it on.
    pub fn now() -> Self {
        Self(jiff::Timestamp::now())
    }

    /// How long after `earlier` it is: nothing where it is no later.
    pub fn since(self, earlier: Self) -> Duration {
        let time = self.0.duration_since(earlier.0);
        time.try_into().unwrap_or_default()
    }

    /// The moment this long before it, where there is one.
    pub fn before(self, time: Duration) -> Option<Self> {
        self.0.checked_sub(time).ok().map(Self)
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A time zone. It is passed to what needs one, so that the same input gives the same answer on every
/// machine. The composition root reads the person's own once, with [`Zone::system`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone(TimeZone);

impl Zone {
    /// Coordinated Universal Time.
    pub const UTC: Self = Self(TimeZone::UTC);

    /// The zone this machine is set to.
    pub fn system() -> Result<Self, Error> {
        match TimeZone::try_system() {
            Ok(zone) => Ok(Self(zone)),
            Err(error) => Err(Error::Invalid(format!(
                "this machine's time zone can't be read: {error}"
            ))),
        }
    }

    /// The zone with an IANA name, such as `Europe/Paris`.
    pub fn named(name: &str) -> Result<Self, Error> {
        match TimeZone::get(name) {
            Ok(zone) => Ok(Self(zone)),
            Err(_) => Err(Error::Invalid(format!("{name:?} isn't a time zone"))),
        }
    }
}

/// A date and time as a clock shows it, with no zone. It is read with a space or a `T` between them,
/// and shown with a space, and with seconds only when there are any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalTime(DateTime);

impl LocalTime {
    /// The moment a clock in `zone` shows this. Where a clock that was set back shows it twice, it is
    /// the first. Where one that was set forward never shows it, it is as much later as the clock was
    /// moved.
    pub fn in_zone(self, zone: &Zone) -> Result<Timestamp, Error> {
        match zone.0.to_ambiguous_timestamp(self.0).compatible() {
            Ok(moment) => Ok(Timestamp(moment)),
            Err(_) => Err(Error::Invalid(format!("{self} is out of range"))),
        }
    }

    /// The date and the time to the minute in words, as in "Dec 22, 2026, 11:12 AM". Here and in the others no line breaks before
    /// AM or PM: the space there holds the two together.
    pub fn in_words(self) -> String {
        self.0.strftime("%b %-d, %Y, %-I:%M\u{a0}%p").to_string()
    }

    /// The date alone in words, as in "Dec 22, 2026": what a row of a list has room for.
    pub fn date_in_words(self) -> String {
        self.0.strftime("%b %-d, %Y").to_string()
    }

    /// When it was, in as few words as say it `now`: the time alone on the same day, as in "11:12 AM", and else the date alone.
    pub fn shortly_in_words(self, now: Self) -> String {
        if self.0.date() == now.0.date() {
            self.0.strftime("%-I:%M\u{a0}%p").to_string()
        } else {
            self.date_in_words()
        }
    }

    /// The time of day to the second in words, as in "11:12:05 AM".
    pub fn clock_in_words(self) -> String {
        self.0.strftime("%-I:%M:%S\u{a0}%p").to_string()
    }

    /// The same to the second, as in "Dec 22, 2026, 11:12:05 AM".
    pub fn in_words_to_the_second(self) -> String {
        self.0.strftime("%b %-d, %Y, %-I:%M:%S\u{a0}%p").to_string()
    }
}

impl FromStr for LocalTime {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
            .iter()
            .find_map(|form| DateTime::strptime(form, text.trim().replace(' ', "T")).ok())
            .map(Self)
            .ok_or_else(|| {
                Error::Invalid(format!("{text:?} isn't a time such as 2026-01-31 09:30"))
            })
    }
}

impl fmt::Display for LocalTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let form = if self.0.second() == 0 {
            "%Y-%m-%d %H:%M"
        } else {
            "%Y-%m-%d %H:%M:%S"
        };
        self.0.strftime(form).fmt(f)
    }
}
