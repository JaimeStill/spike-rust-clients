//! How far an item's ingest is, stage by stage, as its events tell it.
//!
//! [`Events::of_item`](crate::events::Events::of_item) gives the events from the oldest on, and [`Stages`]
//! takes each. A retry starts every stage over but the upload. A stage that a later one passed is complete,
//! without a time when its own event is no longer kept. An event that comes after its end, or is of a job that
//! was given up, changes nothing.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::entry::Entry;
use crate::events::{Sent, read_event};
use crate::items::IngestState;
use crate::time::Timestamp;

/// The types of the events that stages are made of. The service has others of a running job, which say nothing
/// here and can be many thousands.
pub const STAGE_TYPES: [&str; 11] = [
    "mikoshi.item.created",
    "bunrei.job.queued",
    "bunrei.job.started",
    "bunrei.job.attempt.failed",
    "bunrei.job.completed",
    "bunrei.job.failed",
    "bunrei.job.cancelled",
    "mikoshi.content.batch.committed",
    "mikoshi.content.ingested",
    "mikoshi.content.ingest.ended",
    "mikoshi.content.ingest.retried",
];

/// One step of an item's ingest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// When.
    pub time: Option<Timestamp>,
    /// The job it is of, when it is of one.
    pub job: Option<String>,
    /// What.
    pub step: Step,
}

/// What a [`Progress`] says happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The item was made.
    Uploaded,
    /// Its job was put in the queue.
    Queued,
    /// An attempt at the job began.
    Started {
        /// Its number, counted from 1.
        attempt: Option<u32>,
        /// The machine that makes it.
        replica: Option<String>,
    },
    /// An attempt failed, and another follows.
    AttemptFailed(Option<String>),
    /// The job has done its part.
    Completed,
    /// The job failed for good.
    Failed(Option<String>),
    /// The job was stopped.
    Cancelled,
    /// A part of the text was made searchable, by its number.
    Committed(u64),
    /// All of it is searchable.
    Ingested,
    /// The ingest ended in another way.
    Ended {
        /// How.
        outcome: IngestState,
        /// Why, when the service says.
        reason: Option<String>,
    },
    /// Someone had it start again.
    Retried,
    /// Something this client has no name for.
    Unknown,
}

impl Progress {
    pub(crate) fn read(json: &str) -> (Option<String>, Entry<Self, String>) {
        read_event(json, |_, sent| step(&sent))
    }
}

fn step(sent: &Sent<'_>) -> serde_json::Result<Progress> {
    #[derive(Deserialize)]
    struct Attempt {
        attempt: Option<u32>,
        replica: Option<String>,
    }
    #[derive(Deserialize)]
    struct Reason {
        error: Option<String>,
    }
    #[derive(Deserialize)]
    struct Batch {
        sequence: u64,
    }
    #[derive(Deserialize)]
    struct End {
        outcome: IngestState,
        error: Option<String>,
    }
    #[derive(Deserialize)]
    struct OfJob {
        job: Option<String>,
    }
    fn of<T: DeserializeOwned>(sent: &Sent<'_>) -> serde_json::Result<T> {
        serde_json::from_str(sent.data)
    }
    let said = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
    let step = match sent.kind {
        "mikoshi.item.created" => Step::Uploaded,
        "bunrei.job.queued" => Step::Queued,
        "bunrei.job.started" => {
            let Attempt { attempt, replica } = of(sent)?;
            let replica = said(replica);
            Step::Started { attempt, replica }
        }
        "bunrei.job.attempt.failed" => Step::AttemptFailed(said(of::<Reason>(sent)?.error)),
        "bunrei.job.completed" => Step::Completed,
        "bunrei.job.failed" => Step::Failed(said(of::<Reason>(sent)?.error)),
        "bunrei.job.cancelled" => Step::Cancelled,
        "mikoshi.content.batch.committed" => Step::Committed(of::<Batch>(sent)?.sequence),
        "mikoshi.content.ingested" => Step::Ingested,
        "mikoshi.content.ingest.ended" => {
            let End { outcome, error } = of(sent)?;
            let reason = said(error);
            Step::Ended { outcome, reason }
        }
        "mikoshi.content.ingest.retried" => Step::Retried,
        _ => Step::Unknown,
    };
    // Bunrei's events name their job on the envelope. Mikoshi's own name it in their data, and a retry's
    // envelope names the request that asked for it instead.
    let job = if sent.kind.starts_with("bunrei.") {
        sent.correlation.map(str::to_owned)
    } else if sent.kind.starts_with("mikoshi.content.") {
        of::<OfJob>(sent)?.job
    } else {
        None
    };
    Ok(Progress {
        time: sent.time,
        job,
        step,
    })
}

/// The stages, as far as their events have come.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stages {
    uploaded: Option<Moment>,
    job: Option<String>,
    was_retried: bool,
    run: Run,
}

/// What happened, though not always when.
type Moment = Option<Timestamp>;

/// What became of the ingest since it was last started.
#[derive(Debug, Clone, Default, PartialEq)]
struct Run {
    queued: Option<Moment>,
    first_start: Option<Moment>,
    attempt: Option<Attempt>,
    /// Why the attempt before failed.
    failed_before: Option<String>,
    worked: Option<(Moment, Result<(), String>)>,
    committed: BTreeSet<u64>,
    ended: Option<(Moment, IngestState, Option<String>)>,
}

#[derive(Debug, Clone, PartialEq)]
struct Attempt {
    started: Moment,
    number: Option<u32>,
    replica: Option<String>,
}

/// One stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    /// What it is called.
    pub name: &'static str,
    /// How it stands.
    pub standing: Standing,
    /// When it began, for a stage that takes time.
    pub began: Option<Timestamp>,
    /// When it ended.
    pub ended: Option<Timestamp>,
    /// More about it, such as how many batches there are.
    pub note: Option<String>,
    /// The number of the attempt, for the processing.
    pub attempt: Option<u32>,
    /// Why it failed, or why the attempt before did.
    pub reason: Option<String>,
}

/// How a [`Stage`] stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It hasn't begun.
    Pending,
    /// It is under way.
    Active,
    /// It is done.
    Complete,
    /// It ended in a failure.
    Failed,
}

impl Stages {
    /// Takes the next event.
    pub fn take(&mut self, progress: Progress) {
        let Progress { time, job, step } = progress;
        match &step {
            Step::Uploaded => {
                self.uploaded = Some(time);
                return;
            }
            Step::Retried => {
                self.was_retried = true;
                self.run = Run::default();
                return;
            }
            Step::Queued if job != self.job => {
                // Another job takes the place of the one before.
                self.job = job;
                self.run = Run::default();
            }
            _ if self.job.is_none() => self.job = job,
            _ if job.is_some() && job != self.job => return,
            _ => {}
        }
        let run = &mut self.run;
        match step {
            Step::Queued => run.queued = run.queued.or(Some(time)),
            Step::Started { attempt, replica } => {
                run.first_start = run.first_start.or(Some(time));
                run.attempt = Some(Attempt {
                    started: time,
                    number: attempt,
                    replica,
                });
            }
            Step::AttemptFailed(reason) if run.worked.is_none() => {
                run.failed_before =
                    Some(reason.unwrap_or_else(|| "The attempt failed.".to_owned()));
            }
            Step::Completed => run.work_ends(time, Ok(())),
            Step::Failed(reason) => {
                let reason = reason.unwrap_or_else(|| "The job failed.".to_owned());
                run.work_ends(time, Err(reason));
            }
            Step::Cancelled => run.work_ends(time, Err("The job was cancelled.".to_owned())),
            Step::Committed(sequence) => _ = run.committed.insert(sequence),
            Step::Ingested => run.ends(time, IngestState::Completed, None),
            Step::Ended { outcome, reason } => run.ends(time, outcome, reason),
            Step::AttemptFailed(_) | Step::Uploaded | Step::Retried | Step::Unknown => {}
        }
    }

    /// Whether the ingest is over, as far as the events tell.
    pub fn is_over(&self) -> bool {
        self.run.ended.is_some()
    }

    /// The ingest's state, which the events may tell sooner than `read`, the one the item was read with.
    pub fn ingest(&self, read: &IngestState) -> IngestState {
        match &self.run.ended {
            Some((_, outcome, _)) => outcome.clone(),
            None if self.run.attempt.is_some() || !self.run.committed.is_empty() => {
                IngestState::Running
            }
            None if self.was_retried => IngestState::Pending,
            None => read.clone(),
        }
    }

    /// The five stages in their order.
    pub fn each(&self) -> [Stage; 5] {
        let run = &self.run;
        let has_begun = run.attempt.is_some() || run.worked.is_some() || run.ended.is_some();
        let passed = |at: Option<Moment>, is_passed: bool| {
            if at.is_some() || is_passed {
                Standing::Complete
            } else {
                Standing::Pending
            }
        };
        let plain = |name, standing, ended: Option<Moment>| Stage {
            name,
            standing,
            began: None,
            ended: ended.flatten(),
            note: None,
            attempt: None,
            reason: None,
        };
        let is_queued = run.queued.is_some() || has_begun;
        let over = run.ended.as_ref();
        let (end, reason) = match over {
            Some((at, IngestState::Completed, _)) => (Some((*at, Standing::Complete)), None),
            Some((at, outcome, reason)) => {
                let plain = || format!("The ingest ended {}.", outcome.as_str());
                let reason = reason.clone().unwrap_or_else(plain);
                (Some((*at, Standing::Failed)), Some(reason))
            }
            None => (None, None),
        };
        let batches = match run.committed.len() {
            0 => "No batches committed".to_owned(),
            1 => "1 batch committed".to_owned(),
            count => format!("{count} batches committed"),
        };
        let committing = match (over, run.first_start) {
            (Some(_), _) => Standing::Complete,
            (None, Some(_)) => Standing::Active,
            (None, None) => Standing::Pending,
        };
        [
            plain("Uploaded", passed(self.uploaded, is_queued), self.uploaded),
            plain("Queued", passed(run.queued, has_begun), run.queued),
            run.processing(end, reason.as_ref()),
            Stage {
                note: Some(batches),
                began: run.first_start.flatten(),
                ..plain("Batches committed", committing, over.map(|(at, ..)| *at))
            },
            Stage {
                reason,
                ..plain(
                    "Ingested",
                    end.map_or(Standing::Pending, |(_, standing)| standing),
                    end.map(|(at, _)| at),
                )
            },
        ]
    }
}

impl Run {
    fn work_ends(&mut self, time: Moment, how: Result<(), String>) {
        self.worked.get_or_insert((time, how));
    }

    fn ends(&mut self, time: Moment, outcome: IngestState, reason: Option<String>) {
        self.ended.get_or_insert((time, outcome, reason));
    }

    /// The job's work, whose own end comes before the ingest's, unless that isn't kept any more.
    fn processing(&self, end: Option<(Moment, Standing)>, reason: Option<&String>) -> Stage {
        let (standing, ended, reason) = match (&self.worked, end) {
            (Some((at, Ok(()))), _) => (Standing::Complete, *at, None),
            (Some((at, Err(reason))), _) => (Standing::Failed, *at, Some(reason.clone())),
            (None, Some((_, Standing::Complete))) => (Standing::Complete, None, None),
            (None, Some((at, standing))) => (standing, at, reason.cloned()),
            (None, None) if self.attempt.is_some() => {
                (Standing::Active, None, self.failed_before.clone())
            }
            (None, None) => (Standing::Pending, None, None),
        };
        let attempt = self.attempt.as_ref();
        let replica = attempt.and_then(|attempt| attempt.replica.clone());
        Stage {
            name: "Processing",
            standing,
            began: attempt.and_then(|attempt| attempt.started),
            ended,
            note: Some(replica.unwrap_or_else(|| "No replica yet".to_owned())),
            attempt: attempt.and_then(|attempt| attempt.number),
            reason,
        }
    }
}
