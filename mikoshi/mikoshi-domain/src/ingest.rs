//! What an event of an ingest says: the one reading of it, which the stages of an item and the signal flow both take.
//!
//! It is as lenient as the events allow. A member that is missing, or that can't be read, is `None`, and the rest is
//! read all the same. What takes it decides what it can do without.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use crate::items::IngestState;

/// The members of a JSON object, each as it was sent.
pub(crate) type Members<'a> = BTreeMap<String, &'a RawValue>;

/// An event of an ingest.
pub(crate) struct Reading<'a> {
    /// The job it is of. Bunrei's events name theirs on the envelope. Mikoshi's events of a content name it in their
    /// data: the envelope of a retry names the request that asked for it.
    pub(crate) job: Option<String>,
    /// Whether it is an event of a content whose data can't be read, or has a job that is none: then nobody knows which job
    /// it is of. One that names no job is no such event.
    pub(crate) is_job_unread: bool,
    pub(crate) said: Said,
    /// The members of its data, where anything reads them.
    pub(crate) data: Members<'a>,
}

/// What it says happened.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Said {
    /// An item was made.
    Made,
    /// The job was put in the queue, under this file's name.
    Queued(Option<String>),
    /// An attempt began, on this machine.
    Started {
        attempt: Option<u32>,
        replica: Option<String>,
    },
    /// An attempt failed, for this reason, and another follows.
    AttemptFailed {
        attempt: Option<u32>,
        reason: Option<String>,
    },
    /// The job did some of its work.
    Worked,
    /// A model answered, after this long.
    Inferred(Option<Duration>),
    /// A batch was made, by its number.
    Batch(Option<u64>),
    /// The job has done its part.
    Completed,
    /// The job failed for good.
    Failed(Option<String>),
    /// The job was stopped.
    Cancelled,
    /// A batch was committed, by its number.
    Committed(Option<u64>),
    /// The ingest is complete.
    Ingested,
    /// The ingest ended in another way.
    Ended {
        outcome: Option<IngestState>,
        reason: Option<String>,
    },
    /// Someone had the ingest start again.
    Retried,
    /// Nothing of an ingest that has a name here.
    Other,
}

/// Reads an event by its type, its `correlationid`, its `jobsequence`, and its data.
pub(crate) fn read_ingest<'a>(
    kind: &str,
    correlation: Option<&str>,
    sequence: Option<&RawValue>,
    data: &'a str,
) -> Reading<'a> {
    let data: Option<Members<'_>> = if is_read(kind) {
        serde_json::from_str(data).ok()
    } else {
        Some(Members::new())
    };
    let is_unread = data.is_none();
    let data = data.unwrap_or_default();
    let member = |name: &str| data.get(name).copied();
    let text_in = |name: &str| member(name).and_then(text);
    let number_in = |name: &str| member(name).and_then(number);
    let attempt = || number_in("attempt").and_then(|it| it.try_into().ok());
    let said = match kind {
        "mikoshi.item.created" => Said::Made,
        "bunrei.job.queued" => Said::Queued(text_in("name")),
        "bunrei.job.started" => Said::Started {
            attempt: attempt(),
            replica: text_in("replica"),
        },
        "bunrei.job.attempt.failed" => Said::AttemptFailed {
            attempt: attempt(),
            reason: text_in("error"),
        },
        "bunrei.job.part" | "bunrei.job.output" => Said::Worked,
        "bunrei.job.inference" => {
            let took = member("took_ms").and_then(read::<f64>);
            Said::Inferred(took.and_then(|ms| Duration::try_from_secs_f64(ms / 1000.0).ok()))
        }
        "bunrei.job.batch" => Said::Batch(sequence.and_then(number)),
        "bunrei.job.completed" => Said::Completed,
        "bunrei.job.failed" => Said::Failed(text_in("error")),
        "bunrei.job.cancelled" => Said::Cancelled,
        "mikoshi.content.batch.committed" => Said::Committed(number_in("sequence")),
        "mikoshi.content.ingested" => Said::Ingested,
        "mikoshi.content.ingest.ended" => Said::Ended {
            outcome: member("outcome").and_then(read),
            reason: text_in("error"),
        },
        "mikoshi.content.ingest.retried" => Said::Retried,
        _ => Said::Other,
    };
    let is_of_content = kind.starts_with("mikoshi.content.");
    let job = if kind.starts_with("bunrei.job.") {
        correlation.map(str::to_owned)
    } else {
        text_in("job").filter(|_| is_of_content)
    };
    let names_one = member("job").is_some_and(|it| it.get() != "null");
    Reading {
        is_job_unread: is_of_content && (is_unread || (names_one && job.is_none())),
        job,
        said,
        data,
    }
}

/// Whether anything reads the data of an event of this type. That of a batch is most of all that is sent, and nothing
/// does.
fn is_read(kind: &str) -> bool {
    let is_mikoshi = ["mikoshi.content.", "mikoshi.item.", "mikoshi.context.item."];
    is_mikoshi.iter().any(|it| kind.starts_with(it))
        || matches!(
            kind,
            "bunrei.job.queued"
                | "bunrei.job.started"
                | "bunrei.job.attempt.failed"
                | "bunrei.job.inference"
                | "bunrei.job.failed"
        )
}

pub(crate) fn read<T: DeserializeOwned>(raw: &RawValue) -> Option<T> {
    serde_json::from_str(raw.get()).ok()
}

/// A text that says something.
pub(crate) fn text(raw: &RawValue) -> Option<String> {
    read(raw).filter(|text: &String| !text.trim().is_empty())
}

/// A number, or a text that is one, as an extension has it.
fn number(raw: &RawValue) -> Option<u64> {
    read(raw).or_else(|| text(raw)?.parse().ok())
}
