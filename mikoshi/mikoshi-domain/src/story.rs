//! What happened to an item's content: each run of its ingest, for as long as the service has the item.
//!
//! The [stages](crate::stages) are of what is happening, by events that the service keeps for a week. This is the record.

use serde::Deserialize;

use crate::digest::Sha256;
use crate::entry::{Entry, Listed, rows};
use crate::items::IngestState;
use crate::time::Timestamp;

/// What happened to the content of one item. Items with the same content share it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Story {
    /// The content's SHA-256.
    pub sha256: Sha256,
    /// The processing profile it is read under.
    pub profile: String,
    /// When the item itself was made.
    #[serde(rename = "added_at")]
    pub added: Timestamp,
    /// How far its ingest is, or `None` where the content was never submitted.
    pub state: Option<IngestState>,
    /// How often it was retried.
    pub retries: u32,
    /// Each run, the first submission's first.
    #[serde(deserialize_with = "rows")]
    pub runs: Vec<Entry<Run, u32>>,
}

impl Story {
    /// Whether all of it had happened before the item was made, over content that another item had brought.
    pub fn is_older_than_item(&self) -> bool {
        let last = self.runs.last().and_then(|run| run.as_ref().ok());
        let ended = last.and_then(|run| run.ended);
        ended.is_some_and(|ended| ended < self.added)
    }
}

/// One run of an ingest. A moment is `None` where it hasn't come, or wasn't recorded, as of a run that is older than the
/// record.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Run {
    /// Which retry it is, or 0 for the first submission.
    pub retry: u32,
    /// The job, once there is one.
    #[serde(rename = "job_id")]
    pub job: Option<String>,
    /// When it was submitted.
    #[serde(rename = "queued_at")]
    pub queued: Option<Timestamp>,
    /// When the job first began.
    #[serde(rename = "started_at")]
    pub started: Option<Timestamp>,
    /// The job's latest attempt.
    pub attempt: Option<u32>,
    /// When the job ended.
    #[serde(rename = "processed_at")]
    pub processed: Option<Timestamp>,
    /// When the ingest ended, with every part of it searchable where it is complete.
    #[serde(rename = "ended_at")]
    pub ended: Option<Timestamp>,
    /// How it ended.
    pub outcome: Option<IngestState>,
    /// Why, where it isn't complete.
    pub error: Option<String>,
    /// How many batches have come.
    pub batches: u64,
    /// How many passages these have.
    pub chunks: u64,
}

impl Listed for Run {
    type Id = u32;
    const ID: &'static str = "retry";
}
