//! What presses on the jobs: those that wait, and what had to be tried again.

use std::fmt;
use std::time::Duration;

use super::job::Job;
use super::waterfall::duration_text;
use crate::time::Timestamp;

/// How many retries are given by name.
pub(super) const LISTED: usize = 20;

/// The pressure at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Pressure<'a> {
    /// How many jobs were queued and have neither started nor ended.
    pub waiting: usize,
    /// The one of them that waits longest.
    pub oldest: Option<Waiting<'a>>,
    /// How many retries there were since the reading began, with those of jobs that were let go of.
    pub retries: u64,
    /// The latest twenty of them that are kept, the latest first.
    pub latest: Vec<Retry<'a>>,
}

/// A job that waits in the queue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waiting<'a> {
    /// The job.
    pub job: Job<'a>,
    /// Since when.
    pub since: Timestamp,
    /// How long that is.
    pub wait: Duration,
}

/// An attempt after the first that began, or one that failed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retry<'a> {
    /// The job.
    pub job: Job<'a>,
    /// The attempt's number.
    pub attempt: u32,
    /// Whether it failed. Otherwise it began.
    pub has_failed: bool,
    /// What it ran on, where that was heard.
    pub replica: Option<&'a str>,
    /// When it began or failed.
    pub at: Timestamp,
}

impl fmt::Display for Retry<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "attempt {} of {}", self.attempt, self.job.name())?;
        if self.has_failed {
            f.write_str(" failed")?;
        }
        self.replica.map_or(Ok(()), |on| write!(f, " on {on}"))
    }
}

impl Pressure<'_> {
    /// What the queue's line says.
    pub fn queue_text(&self) -> String {
        let Some(oldest) = &self.oldest else {
            return "Queue: no job waiting".to_owned();
        };
        let jobs = if self.waiting == 1 { "job" } else { "jobs" };
        // To the second, so that it changes once in one.
        let wait = duration_text(Duration::from_secs(oldest.wait.as_secs()));
        let (waiting, name) = (self.waiting, oldest.job.name());
        format!("Queue: {waiting} {jobs} waiting, oldest {name} for {wait}")
    }

    /// What the retries' line says.
    pub fn retries_text(&self) -> String {
        if self.retries == 0 {
            return "Retries: none".to_owned();
        }
        let each: Vec<String> = self.latest.iter().map(Retry::to_string).collect();
        let listed = u64::try_from(each.len()).unwrap_or(u64::MAX);
        let more = match self.retries.saturating_sub(listed) {
            0 => String::new(),
            more if each.is_empty() => return format!("Retries: {more}, no longer kept"),
            more => format!(", and {more} earlier"),
        };
        format!("Retries: {}: {}{more}", self.retries, each.join(", "))
    }
}
