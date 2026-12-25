//! How far an item's ingest is, stage by stage, as its events tell it.
//!
//! [`Events::of_item`](crate::events::Events::of_item) gives the events from the oldest on, and [`Stages`]
//! takes each. A retry starts every stage over but the upload. A stage that a later one passed is complete,
//! without a time when its own event is no longer kept. An event that comes after its end, is of a job that was
//! given up, or names no job where the service always does, changes nothing.
//!
//! The service follows the same job on after a retry, when the job itself didn't fail, and says so in no event. Else
//! another job is queued. Its own events come in order after the retry, and each names its job. Bunrei's come by a
//! stream of their own, by another clock, so one of the old job can come after the retry and yet be of the run before.
//! What Bunrei says of that job is held back until an event of the service's own, or another job's `queued`, tells
//! which job goes on. Where no job was known before the retry, as after a submission that was refused, the first `queued`
//! tells.
//!
//! A `completed` of before the retry that comes late looks the same as one that came in its order. Where the same job goes
//! on, it counts, with the time that it bears: the job has done its part either way.
//!
//! The events are told from the oldest each time, and nothing says where those from before the item was read end. So they
//! tell what happened, and when, and the item as read tells how it stands now. A client reads it again at each retry and
//! end that the [feed](crate::events::Events::feed) tells of, which starts at the end, and where it doesn't
//! [agree](Stages::agree) with these events. What is left: where an ingest was
//! retried and waits, the events of its first run say for a moment that it runs.

use std::collections::BTreeSet;

use serde::de::Error;

use crate::entry::Entry;
use crate::events::{Sent, read_event};
use crate::ingest::{Reading, Said, read_ingest};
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

impl Step {
    /// Whether the ingest ended or began again with it, so that an item which was read before says otherwise.
    pub fn ends_or_retries(&self) -> bool {
        matches!(self, Self::Ingested | Self::Ended { .. } | Self::Retried)
    }
}

impl Progress {
    pub(crate) fn read(json: &str) -> (Option<String>, Entry<Self, String>) {
        read_event(json, |_, sent| step(&sent))
    }
}

fn step(sent: &Sent<'_>) -> serde_json::Result<Progress> {
    let reading = read_ingest(sent.kind, sent.correlation, None, sent.data);
    let Reading { job, said, .. } = reading;
    let lacks = |what| serde_json::Error::custom(format!("it has no {what} that can be read"));
    // Without its job it would be taken for the one that goes on, which may not be over.
    if reading.is_job_unread {
        return Err(lacks("job"));
    }
    let step = match said {
        Said::Made => Step::Uploaded,
        Said::Queued(_) => Step::Queued,
        Said::Started { attempt, replica } => Step::Started { attempt, replica },
        Said::AttemptFailed { reason, .. } => Step::AttemptFailed(reason),
        Said::Completed => Step::Completed,
        Said::Failed(reason) => Step::Failed(reason),
        Said::Cancelled => Step::Cancelled,
        Said::Committed(number) => Step::Committed(number.ok_or_else(|| lacks("sequence"))?),
        Said::Ingested => Step::Ingested,
        Said::Ended { outcome, reason } => Step::Ended {
            outcome: outcome.ok_or_else(|| lacks("outcome"))?,
            reason,
        },
        Said::Retried => Step::Retried,
        Said::Worked | Said::Inferred(_) | Said::Batch(_) | Said::Other => Step::Unknown,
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
    run: Run,
    /// What Bunrei said of the job since a retry, while nobody knows whether that job goes on.
    held: Option<Run>,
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
        match step {
            Step::Uploaded => self.uploaded = Some(time),
            Step::Retried => self.begin_again(),
            Step::Unknown => {}
            // It may end without a job: when it was refused, or its content went.
            Step::Ended { .. } if job.is_none() => self.run.take(time, step),
            _ => {
                let Some(job) = job else { return };
                if let Some(run) = self.run_of(job, &step) {
                    run.take(time, step);
                }
            }
        }
    }

    fn begin_again(&mut self) {
        self.run = Run::default();
        self.held = Some(Run::default());
    }

    /// Lets go of a run that is over, as the service answers that it was started again. The event of that may have come
    /// first, and then what came after it stays.
    pub fn start_over(&mut self) {
        if self.run.ended.is_some() || self.run.worked.is_some() {
            self.begin_again();
        }
    }

    /// Why the ingest ended as it did, where the service says that.
    pub fn reason(&self) -> Option<&str> {
        let (.., reason) = self.run.ended.as_ref()?;
        reason.as_deref()
    }

    /// The run that a step of `job` counts for, if any does.
    fn run_of(&mut self, job: String, step: &Step) -> Option<&mut Run> {
        let is_first = self.job.is_none() && *step == Step::Queued;
        let is_its = self.job.as_ref().is_none_or(|own| *own == job);
        let is_ours = matches!(
            step,
            Step::Committed(_) | Step::Ingested | Step::Ended { .. }
        );
        match &mut self.held {
            Some(_) if is_ours => {
                let held = self.held.take().filter(|_| is_its);
                self.run = held.unwrap_or_default();
            }
            Some(_) if is_its && !is_first => {
                self.job = Some(job);
                return self.held.as_mut();
            }
            // Another job takes the place of the one before.
            _ if is_first || !is_its && *step == Step::Queued => {
                self.held = None;
                self.run = Run::default();
            }
            _ if !is_its => return None,
            _ => {}
        }
        self.job = Some(job);
        Some(&mut self.run)
    }

    /// Whether the ingest is over, as far as the events tell.
    pub fn is_over(&self) -> bool {
        self.run.ended.is_some()
    }

    /// Whether an ingest that was read as `read` ended as the events tell, or goes on as they do.
    pub fn agree(&self, read: &IngestState) -> bool {
        match &self.run.ended {
            Some((_, outcome, _)) => outcome == read,
            None => !read.is_ended(),
        }
    }

    /// The state of an ingest that was read as `read`. The events add one thing that no read is asked for: that one which
    /// waited runs. Its end is the read's to say, since these events may be from before it.
    pub fn ingest(&self, read: &IngestState) -> IngestState {
        let run = &self.run;
        let is_running =
            run.ended.is_none() && (run.attempt.is_some() || !run.committed.is_empty());
        match read {
            IngestState::Pending if is_running => IngestState::Running,
            _ => read.clone(),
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
    fn take(&mut self, time: Moment, step: Step) {
        match step {
            Step::Queued => self.queued = self.queued.or(Some(time)),
            Step::Started { attempt, replica } => {
                self.first_start = self.first_start.or(Some(time));
                self.attempt = Some(Attempt {
                    started: time,
                    number: attempt,
                    replica,
                });
            }
            Step::AttemptFailed(reason) if self.worked.is_none() => {
                self.failed_before =
                    Some(reason.unwrap_or_else(|| "The attempt failed.".to_owned()));
            }
            Step::Completed => self.work_ends(time, Ok(())),
            Step::Failed(reason) => {
                let reason = reason.unwrap_or_else(|| "The job failed.".to_owned());
                self.work_ends(time, Err(reason));
            }
            Step::Cancelled => self.work_ends(time, Err("The job was cancelled.".to_owned())),
            Step::Committed(sequence) => _ = self.committed.insert(sequence),
            Step::Ingested => self.ends(time, IngestState::Completed, None),
            Step::Ended { outcome, reason } => self.ends(time, outcome, reason),
            Step::AttemptFailed(_) | Step::Uploaded | Step::Retried | Step::Unknown => {}
        }
    }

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
