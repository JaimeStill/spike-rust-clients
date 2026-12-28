//! The events of an item's ingest, as the relay sends them: Bunrei's, whose job is their `correlationid`, as
//! `client/events.go` v0.4.1 and `docs/events.md` say, and Mikoshi's own, whose job is in their data, as
//! `domain/ingest/entities.go` writes it.

use serde_json::json;

use crate::answers::DIGEST;
use crate::chat::TIME;

/// A job.
pub const J1: &str = "01a28f0c-0000-7000-8000-000000000001";
/// Another.
pub const J2: &str = "01a28f0c-0000-7000-8000-000000000002";

/// One event.
#[derive(Debug, Clone, Copy)]
pub enum Told {
    /// The item was made.
    Created,
    /// A job was queued.
    Queued(&'static str),
    /// An attempt at one began, on the replica of the same number.
    Started(&'static str, u32),
    /// An attempt failed with another to come.
    AttemptFailed(&'static str, u32, &'static str),
    /// The job is done.
    Completed(&'static str),
    /// The job failed.
    Failed(&'static str, &'static str),
    /// A batch was committed, by its number.
    Batch(&'static str, u32),
    /// The ingest is complete.
    Ingested(&'static str),
    /// It ended otherwise: of which job, how, and why.
    Ended(Option<&'static str>, &'static str, Option<&'static str>),
    /// Someone had it start again.
    Retried,
}

/// The JSON of each of `events`, a second apart, of the item `item` whose content is [`DIGEST`].
pub fn told(item: &str, events: &[Told]) -> Vec<String> {
    let each = events.iter().enumerate();
    each.map(|(index, told)| event(item, index, told)).collect()
}

fn event(item: &str, index: usize, told: &Told) -> String {
    let content = |job: &str, rest: &str| {
        format!(r#"{{"sha256":"{DIGEST}","profile":"standard@v1","job":"{job}"{rest}}}"#)
    };
    let text = |text: &str| serde_json::to_string(text).unwrap();
    let request = "01a28f0d-0000-7000-8000-000000000009";
    let (kind, correlation, data) = match *told {
        Told::Created => {
            let json = crate::answers::item(item, "a.pdf");
            ("mikoshi.item.created", request, json)
        }
        Told::Queued(job) => {
            let data = format!(
                r#"{{"profile":"standard@v1","name":"a.pdf","media_type":"application/pdf","size":745752,"sha256":"{DIGEST}"}}"#
            );
            ("bunrei.job.queued", job, data)
        }
        Told::Started(job, attempt) => {
            let data =
                format!(r#"{{"attempt":{attempt},"replica":"replica-{attempt}","profile":{{}}}}"#);
            ("bunrei.job.started", job, data)
        }
        Told::AttemptFailed(job, attempt, error) => {
            let data = format!(r#"{{"attempt":{attempt},"error":{}}}"#, text(error));
            ("bunrei.job.attempt.failed", job, data)
        }
        Told::Completed(job) => ("bunrei.job.completed", job, "{}".to_owned()),
        Told::Failed(job, error) => {
            let data = format!(r#"{{"attempt":1,"error":{}}}"#, text(error));
            ("bunrei.job.failed", job, data)
        }
        Told::Batch(job, sequence) => {
            let rest = format!(r#","sequence":{sequence},"digest":"{DIGEST}","chunks":3"#);
            ("mikoshi.content.batch.committed", job, content(job, &rest))
        }
        Told::Ingested(job) => ("mikoshi.content.ingested", job, content(job, "")),
        Told::Ended(job, outcome, error) => {
            let job_member = job
                .map(|job| format!(r#""job":"{job}","#))
                .unwrap_or_default();
            let error = error
                .map(|it| format!(r#","error":{}"#, text(it)))
                .unwrap_or_default();
            let data = format!(
                r#"{{"sha256":"{DIGEST}","profile":"standard@v1",{job_member}"outcome":"{outcome}"{error}}}"#
            );
            ("mikoshi.content.ingest.ended", job.unwrap_or(request), data)
        }
        Told::Retried => {
            let data = format!(
                r#"{{"sha256":"{DIGEST}","profile":"standard@v1","state":"pending","retries":1}}"#
            );
            ("mikoshi.content.ingest.retried", request, data)
        }
    };
    let subject = if kind.starts_with("mikoshi.item") {
        item
    } else if kind.starts_with("mikoshi") {
        DIGEST
    } else {
        correlation
    };
    let (number, second) = (index + 1, index % 60);
    format!(
        r#"{{"specversion":"1.0","id":"01a28f0e-0000-7000-8000-{number:012}","source":"mikoshi","type":"{kind}","subject":"{subject}","time":"2026-12-19T16:03:{second:02}Z","datacontenttype":"application/json","correlationid":"{correlation}","data":{data}}}"#
    )
}

/// One run of a content's ingest, as `GET /api/items/{id}/ingest` has it since `0f778cb`.
#[derive(Debug, Clone, Copy)]
pub struct Run<'a> {
    /// Which retry it is, or 0 for the first submission's.
    pub retry: u32,
    /// When it was submitted.
    pub queued: Option<&'a str>,
    /// When the job began.
    pub started: Option<&'a str>,
    /// When the job ended.
    pub processed: Option<&'a str>,
    /// When the ingest ended.
    pub ended: Option<&'a str>,
    /// How.
    pub outcome: Option<&'a str>,
    /// Why, where it isn't complete.
    pub error: Option<&'a str>,
}

impl Run<'_> {
    /// One that waits for its turn.
    pub fn queued(retry: u32) -> Self {
        Self {
            retry,
            queued: Some(TIME),
            started: None,
            processed: None,
            ended: None,
            outcome: None,
            error: None,
        }
    }

    /// As the service writes it.
    pub fn json(&self) -> String {
        json!({
            "retry": self.retry,
            "job_id": J1,
            "queued_at": self.queued,
            "started_at": self.started,
            "attempt": self.started.map(|_| 1),
            "processed_at": self.processed,
            "ended_at": self.ended,
            "outcome": self.outcome,
            "error": self.error,
            "batches": 0,
            "chunks": 0,
        })
        .to_string()
    }
}

/// What happened to the content of an item, with the [runs](Run::json) of its ingest.
pub fn story(sha256: &str, state: Option<&str>, runs: &[String]) -> String {
    let (state, runs, retries) = (json!(state), runs.join(","), runs.len().max(1) - 1);
    format!(
        r#"{{"sha256":"{sha256}","profile":"standard@v1","added_at":"{TIME}","state":{state},"retries":{retries},"runs":[{runs}]}}"#
    )
}
